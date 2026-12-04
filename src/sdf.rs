//! Signed-distance sculpting: shapes combined with (smooth) add / subtract / intersect,
//! meshed with surface nets and refined by projecting vertices onto the surface.

use crate::mesh::Mesh;
use crate::scene::{NoiseDesc, SdfDesc};
use anyhow::{Result, bail};
use glam::{Quat, Vec2, Vec3};
use rayon::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Inter,
    /// does not change the shape; colours the surface inside its volume
    Paint,
    /// displaces everything listed before it (S.noise step)
    Displace,
}

#[derive(Clone, Debug)]
enum Shape {
    Sphere(f32),
    Ellipsoid(Vec3),
    Box(Vec3, f32),
    Capsule(Vec3, Vec3, f32),
    RoundCone(Vec3, Vec3, f32, f32),
    Torus(f32, f32),
    Cyl(Vec3, Vec3, f32, f32),
}

// ------------------------------------------------------------ noise

#[inline]
fn hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^ (h >> 15)
}

#[inline]
fn gdot(h: u32, x: f32, y: f32, z: f32) -> f32 {
    match h % 12 {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        3 => -x - y,
        4 => x + z,
        5 => -x + z,
        6 => x - z,
        7 => -x - z,
        8 => y + z,
        9 => -y + z,
        10 => y - z,
        _ => -y - z,
    }
}

/// Gradient (Perlin) noise, roughly in [-1, 1], one unit = one feature.
pub fn perlin(p: Vec3, seed: u32) -> f32 {
    let i = p.floor();
    let f = p - i;
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let u = f * f * f * (f * (f * 6.0 - Vec3::splat(15.0)) + Vec3::splat(10.0));
    let c = |dx: i32, dy: i32, dz: i32| gdot(hash3(x + dx, y + dy, z + dz, seed), f.x - dx as f32, f.y - dy as f32, f.z - dz as f32);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = lerp(c(0, 0, 0), c(1, 0, 0), u.x);
    let x10 = lerp(c(0, 1, 0), c(1, 1, 0), u.x);
    let x01 = lerp(c(0, 0, 1), c(1, 0, 1), u.x);
    let x11 = lerp(c(0, 1, 1), c(1, 1, 1), u.x);
    lerp(lerp(x00, x10, u.y), lerp(x01, x11, u.y), u.z)
}

/// Cellular noise: distance from `p` to the nearest jittered feature point (one per unit cell).
fn worley(p: Vec3, seed: u32) -> f32 {
    let c = p.floor();
    let (x, y, z) = (c.x as i32, c.y as i32, c.z as i32);
    let mut best = f32::MAX;
    for dz in -1..=1 {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let h = hash3(x + dx, y + dy, z + dz, seed);
                let j = Vec3::new(
                    (h & 0x3ff) as f32 / 1023.0,
                    ((h >> 10) & 0x3ff) as f32 / 1023.0,
                    ((h >> 20) & 0x3ff) as f32 / 1023.0,
                );
                let q = Vec3::new((x + dx) as f32, (y + dy) as f32, (z + dz) as f32) + Vec3::splat(0.1) + j * 0.8;
                best = best.min(q.distance_squared(p));
            }
        }
    }
    best.sqrt()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum NoiseKind {
    Bumps,
    Ridged,
    Strands,
}

#[derive(Clone, Debug)]
pub struct Noise {
    amp: f32,
    inv_size: f32,
    kind: NoiseKind,
    octaves: u32,
    seed: u32,
    /// strands: bounding radius of the part (tufts are `size` wide at that radius)
    radius: f32,
}

impl Noise {
    fn from_desc(d: &NoiseDesc, radius: f32, what: &str) -> Result<Noise> {
        let kind = match d.kind.as_str() {
            "bumps" => NoiseKind::Bumps,
            "ridged" => NoiseKind::Ridged,
            "strands" => NoiseKind::Strands,
            o => bail!("{what}: noise kind must be bumps, ridged or strands (got '{o}')"),
        };
        if !(d.amp >= 0.0 && d.size > 0.0) {
            bail!("{what}: noise needs amp >= 0 and size > 0");
        }
        Ok(Noise {
            amp: d.amp,
            inv_size: 1.0 / d.size,
            kind,
            octaves: (d.octaves.round() as u32).clamp(1, 8),
            seed: d.seed.round() as i64 as u32,
            radius: radius.max(1e-4),
        })
    }

    fn fbm(&self, q: Vec3) -> f32 {
        let (mut sum, mut norm, mut a, mut f) = (0.0, 0.0, 1.0, 1.0);
        for o in 0..self.octaves {
            sum += a * perlin(q * f, self.seed.wrapping_add(o * 7919));
            norm += a;
            a *= 0.5;
            f *= 2.03;
        }
        sum / norm
    }

    fn ridged(&self, q: Vec3) -> f32 {
        let (mut sum, mut norm, mut a, mut f) = (0.0, 0.0, 1.0, 1.0);
        for o in 0..self.octaves {
            // soft |x| keeps the crests rounded (a knife-edge crest thinner than a voxel
            // makes surface nets produce non-manifold edges)
            let x = perlin(q * f, self.seed.wrapping_add(o * 7919));
            let n = 1.0 - ((x * x + 0.04).sqrt() - 0.2) / 0.82;
            sum += a * n * n;
            norm += a;
            a *= 0.5;
            f *= 2.03;
        }
        sum / norm
    }

    /// Add the displacement to distance `d` at point `p`. Far from the surface the noise fades out
    /// smoothly (it cannot move the surface there, and skipping it keeps meshing fast).
    #[inline]
    fn apply(&self, d: f32, p: Vec3) -> f32 {
        let near = self.amp * 2.0 + 1.0 / self.inv_size;
        let a = d.abs();
        if a >= near * 2.0 {
            return d;
        }
        let w = if a <= near { 1.0 } else { 2.0 - a / near };
        d + self.offset(p) * w
    }

    /// Signed-distance offset at local point `p` (positive = surface moves inward).
    #[inline]
    fn offset(&self, p: Vec3) -> f32 {
        match self.kind {
            NoiseKind::Bumps => self.amp * self.fbm(p * self.inv_size),
            NoiseKind::Ridged => -self.amp * (self.ridged(p * self.inv_size) - 0.5) * 2.0,
            NoiseKind::Strands => {
                let l = p.length();
                if l < 1e-6 {
                    return 0.0;
                }
                // constant along rays from the centre, peaked at cell points: pointed tufts
                // that grow outward; later octaves add smaller tufts between them
                let q = p / l * (self.radius * self.inv_size);
                let (mut sum, mut norm, mut a, mut f) = (0.0, 0.0, 1.0, 1.0);
                for o in 0..self.octaves {
                    let d = worley(q * f, self.seed.wrapping_add(o * 7919));
                    let t = (1.0 - d / 0.85).max(0.0);
                    sum += a * t * t * (3.0 - 2.0 * t).max(0.0).sqrt();
                    norm += a;
                    a *= 0.45;
                    f *= 1.9;
                }
                -self.amp * sum / norm
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct Part {
    shape: Shape,
    noise: Option<Noise>,
    pos: Vec3,
    inv_rot: Quat,
    pub op: Op,
    pub k: f32,
    pub mat: Option<usize>,
    mirror: Option<usize>,
    pub bmin: Vec3,
    pub bmax: Vec3,
    /// bounds of the unmirrored part (noise included), for skipping far parts in `eval`
    obmin: Vec3,
    obmax: Vec3,
    /// skin bone of this part and of its mirror image
    pub bone: Option<String>,
    pub bone_mirror: Option<String>,
}

/// `leg_L` <-> `leg_R` (same rule as the Luau `mirror`), else None.
pub fn side_swap(name: &str) -> Option<String> {
    let m = mirror_name(name);
    (!m.ends_with("_mirror")).then_some(m)
}

/// `leg_L` <-> `leg_R` (same rule as the Luau `mirror`), else `name_mirror`.
pub fn mirror_name(name: &str) -> String {
    let b = name.as_bytes();
    if b.len() >= 3 && b[b.len() - 2] == b'_' {
        let swap = match b[b.len() - 1] {
            b'L' => Some('R'),
            b'R' => Some('L'),
            b'l' => Some('r'),
            b'r' => Some('l'),
            _ => None,
        };
        if let Some(c) = swap {
            return format!("{}{}", &name[..name.len() - 1], c);
        }
    }
    format!("{name}_mirror")
}

fn gsign(x: f32) -> f32 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

fn dot2(v: Vec3) -> f32 {
    v.dot(v)
}

impl Shape {
    fn dist(&self, p: Vec3) -> f32 {
        match *self {
            Shape::Sphere(r) => p.length() - r,
            Shape::Ellipsoid(r) => {
                let r = r.max(Vec3::splat(1e-5));
                let k0 = (p / r).length();
                let k1 = (p / (r * r)).length();
                if k1 < 1e-12 { -r.min_element() } else { k0 * (k0 - 1.0) / k1 }
            }
            Shape::Box(h, round) => {
                let q = p.abs() - h + Vec3::splat(round);
                q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - round
            }
            Shape::Capsule(a, b, r) => {
                let (pa, ba) = (p - a, b - a);
                let h = (pa.dot(ba) / ba.dot(ba).max(1e-12)).clamp(0.0, 1.0);
                (pa - ba * h).length() - r
            }
            Shape::RoundCone(a, b, r1, r2) => {
                let ba = b - a;
                let l2 = ba.dot(ba);
                if l2 < 1e-12 {
                    return (p - a).length() - r1.max(r2);
                }
                let rr = r1 - r2;
                let a2 = l2 - rr * rr;
                let il2 = 1.0 / l2;
                let pa = p - a;
                let y = pa.dot(ba);
                let z = y - l2;
                let x2 = dot2(pa * l2 - ba * y);
                let y2 = y * y * l2;
                let z2 = z * z * l2;
                let k = gsign(rr) * rr * rr * x2;
                if gsign(z) * a2 * z2 > k {
                    return (x2 + z2).sqrt() * il2 - r2;
                }
                if gsign(y) * a2 * y2 < k {
                    return (x2 + y2).sqrt() * il2 - r1;
                }
                ((x2 * a2 * il2).max(0.0).sqrt() + y * rr) * il2 - r1
            }
            Shape::Torus(major, minor) => {
                let q = Vec2::new(Vec2::new(p.x, p.z).length() - major, p.y);
                q.length() - minor
            }
            Shape::Cyl(a, b, r, round) => {
                let r = (r - round).max(1e-5);
                let ba = b - a;
                let pa = p - a;
                let baba = ba.dot(ba).max(1e-12);
                let paba = pa.dot(ba);
                let x = (pa * baba - ba * paba).length() - r * baba;
                let y = (paba - baba * 0.5).abs() - baba * 0.5;
                let x2 = x * x;
                let y2 = y * y * baba;
                let d = if x.max(y) < 0.0 {
                    -x2.min(y2)
                } else {
                    (if x > 0.0 { x2 } else { 0.0 }) + (if y > 0.0 { y2 } else { 0.0 })
                };
                gsign(d) * d.abs().sqrt() / baba - round
            }
        }
    }

    fn local_bounds(&self) -> (Vec3, Vec3) {
        match *self {
            Shape::Sphere(r) => (Vec3::splat(-r), Vec3::splat(r)),
            Shape::Ellipsoid(r) => (-r, r),
            Shape::Box(h, _) => (-h, h),
            Shape::Capsule(a, b, r) | Shape::Cyl(a, b, r, _) => (a.min(b) - Vec3::splat(r), a.max(b) + Vec3::splat(r)),
            Shape::RoundCone(a, b, r1, r2) => (
                (a - Vec3::splat(r1)).min(b - Vec3::splat(r2)),
                (a + Vec3::splat(r1)).max(b + Vec3::splat(r2)),
            ),
            Shape::Torus(ma, mi) => (Vec3::new(-ma - mi, -mi, -ma - mi), Vec3::new(ma + mi, mi, ma + mi)),
        }
    }
}

impl Part {
    /// Distance from `p` to the part's bounding box: a lower bound of `dist` outside the box. Inside it the
    /// part's distance can be negative, so there is no bound (-inf: never skipped).
    #[inline]
    fn lower_bound(&self, p: Vec3) -> f32 {
        let one = |q: Vec3| {
            let o = (self.obmin - q).max(q - self.obmax);
            if o.max_element() <= 0.0 { f32::NEG_INFINITY } else { o.max(Vec3::ZERO).length() }
        };
        match self.mirror {
            Some(ax) => {
                let mut m = p;
                m[ax] = -m[ax];
                one(p).min(one(m))
            }
            None => one(p),
        }
    }

    #[inline]
    pub fn dist_one(&self, p: Vec3) -> f32 {
        let l = self.inv_rot * (p - self.pos);
        let d = self.shape.dist(l);
        match &self.noise {
            Some(n) => n.apply(d, l),
            None => d,
        }
    }

    #[inline]
    pub fn dist(&self, p: Vec3) -> f32 {
        let d = self.dist_one(p);
        match self.mirror {
            Some(ax) => {
                let mut m = p;
                m[ax] = -m[ax];
                d.min(self.dist_one(m))
            }
            None => d,
        }
    }
}

#[inline]
fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

#[inline]
fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

pub struct Field {
    pub parts: Vec<Part>,
    /// displacement of the whole sculpt (world space)
    pub noise: Option<Noise>,
}

fn v3(a: [f32; 3]) -> Vec3 {
    Vec3::from_array(a)
}

pub fn euler_deg(r: [f32; 3]) -> Quat {
    Quat::from_rotation_z(r[2].to_radians()) * Quat::from_rotation_y(r[1].to_radians()) * Quat::from_rotation_x(r[0].to_radians())
}

impl Field {
    pub fn from_desc(descs: &[SdfDesc], global: Option<&NoiseDesc>) -> Result<Field> {
        let mut parts = Vec::new();
        for (i, d) in descs.iter().enumerate() {
            let shape = match d.shape.as_str() {
                "noise" => Shape::Sphere(0.0),
                "sphere" => Shape::Sphere(d.r),
                "ellipsoid" => Shape::Ellipsoid(v3(d.size)),
                "box" => Shape::Box(v3(d.size) * 0.5, d.round.min(v3(d.size).min_element() * 0.5)),
                "capsule" => Shape::Capsule(v3(d.a), v3(d.b), d.r),
                "cone" => Shape::RoundCone(v3(d.a), v3(d.b), d.r, d.r2),
                "torus" => Shape::Torus(d.r, d.r2),
                "cyl" => Shape::Cyl(v3(d.a), v3(d.b), d.r, d.round),
                other => bail!("sculpt part #{}: unknown shape '{}'", i + 1, other),
            };
            let op = match d.op.as_str() {
                "add" => Op::Add,
                "sub" => Op::Sub,
                "inter" => Op::Inter,
                "noise" => {
                    if d.noise.is_none() {
                        bail!("sculpt part #{}: S.noise needs amp/size", i + 1);
                    }
                    Op::Displace
                }
                "paint" => {
                    if d.mat.is_none() {
                        bail!("sculpt part #{}: op = 'paint' needs a mat", i + 1);
                    }
                    Op::Paint
                }
                other => bail!("sculpt part #{}: unknown op '{}' (add|sub|inter|paint)", i + 1, other),
            };
            let mirror = match d.mirror.as_deref() {
                None => None,
                Some("x") => Some(0),
                Some("y") => Some(1),
                Some("z") => Some(2),
                Some(o) => bail!("sculpt part #{}: mirror must be x, y or z (got '{}')", i + 1, o),
            };
            let rot = euler_deg(d.rot);
            let pos = v3(d.pos);
            let (lmin, lmax) = shape.local_bounds();
            let (mut bmin, mut bmax) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for c in 0..8 {
                let corner = Vec3::new(
                    if c & 1 == 0 { lmin.x } else { lmax.x },
                    if c & 2 == 0 { lmin.y } else { lmax.y },
                    if c & 4 == 0 { lmin.z } else { lmax.z },
                );
                let w = rot * corner + pos;
                bmin = bmin.min(w);
                bmax = bmax.max(w);
            }
            let radius = lmin.abs().max(lmax.abs()).max_element();
            let noise = match &d.noise {
                Some(nd) => Some(Noise::from_desc(nd, radius, &format!("sculpt part #{}", i + 1))?),
                None => None,
            };
            if let Some(n) = &noise {
                bmin -= Vec3::splat(n.amp);
                bmax += Vec3::splat(n.amp);
            }
            let (obmin, obmax) = (bmin, bmax);
            if let Some(ax) = mirror {
                let (mut mn, mut mx) = (bmin, bmax);
                mn[ax] = -bmax[ax];
                mx[ax] = -bmin[ax];
                bmin = bmin.min(mn);
                bmax = bmax.max(mx);
            }
            parts.push(Part {
                shape,
                noise,
                pos,
                inv_rot: rot.inverse(),
                op,
                k: d.blend.max(0.0),
                mat: d.mat.map(|m| m as usize),
                mirror,
                bmin,
                bmax,
                obmin,
                obmax,
                bone: d.bone.clone(),
                // the mirror image of `leg_L` is `leg_R`; names without a side keep the same bone
                bone_mirror: match (mirror, d.bone.as_deref()) {
                    (Some(_), Some(bn)) => Some(side_swap(bn).unwrap_or_else(|| bn.to_string())),
                    _ => d.bone.clone(),
                },
            });
        }
        if !parts.iter().any(|p| p.op == Op::Add) {
            bail!("sculpt needs at least one part with op = 'add'");
        }
        if parts.first().map(|p| p.op) == Some(Op::Displace) {
            bail!("S.noise displaces the parts listed before it, so it cannot come first");
        }
        let noise = match global {
            Some(nd) => {
                if nd.kind == "strands" {
                    bail!("sculpt noise: 'strands' only works on a part (tufts grow from the part's centre)");
                }
                Some(Noise::from_desc(nd, 1.0, "sculpt")?)
            }
            None => None,
        };
        Ok(Field { parts, noise })
    }

    /// Field value: parts in order; `S.noise` steps displace what came before them; the
    /// sculpt-wide noise displaces the final shape.
    #[inline]
    pub fn eval(&self, p: Vec3) -> f32 {
        let mut d = 1e9f32;
        for part in &self.parts {
            d = match part.op {
                // a part whose bounding box is farther than the blend cannot change the value
                Op::Add if part.lower_bound(p) > d + part.k + 1e-4 => d,
                Op::Sub if part.lower_bound(p) > part.k - d + 1e-4 => d,
                Op::Add => smin(d, part.dist(p), part.k),
                Op::Sub => smax(d, -part.dist(p), part.k),
                Op::Inter => smax(d, part.dist(p), part.k),
                Op::Paint => d,
                Op::Displace => part.noise.as_ref().map_or(d, |n| n.apply(d, part.inv_rot * (p - part.pos))),
            };
        }
        match &self.noise {
            Some(n) => n.apply(d, p),
            None => d,
        }
    }

    /// Ambient occlusion at a surface point with normal `n` (1 = open, 0 = fully enclosed), from
    /// the field itself: samples along the normal that are closer to other surfaces than to `p`
    /// darken it (the classic SDF occlusion estimate). `reach` is the farthest sample in metres.
    pub fn occlusion(&self, p: Vec3, n: Vec3, reach: f32) -> f32 {
        const STEPS: usize = 6;
        let mut occ = 0.0f32;
        let mut wsum = 0.0f32;
        let mut w = 1.0f32;
        for i in 1..=STEPS {
            let h = reach * i as f32 / STEPS as f32;
            let d = self.eval(p + n * h).max(0.0);
            occ += w * ((h - d) / h).clamp(0.0, 1.0);
            wsum += w;
            w *= 0.75;
        }
        (1.0 - occ / wsum).clamp(0.0, 1.0)
    }

    pub fn grad(&self, p: Vec3, h: f32) -> Vec3 {
        let dx = self.eval(p + Vec3::X * h) - self.eval(p - Vec3::X * h);
        let dy = self.eval(p + Vec3::Y * h) - self.eval(p - Vec3::Y * h);
        let dz = self.eval(p + Vec3::Z * h) - self.eval(p - Vec3::Z * h);
        Vec3::new(dx, dy, dz) / (2.0 * h)
    }

    /// Material at a surface point: a `paint` part colours what lies inside it; a carving part with
    /// its own material paints its cut surface;
    /// otherwise the additive part that is most "inside" at p (smallest signed distance) wins.
    /// `None` means the sculpt's own material.
    pub fn mat_at(&self, p: Vec3, tol: f32) -> Option<usize> {
        // hard paint volumes win (the last one listed on top); soft ones (blend > 0) only tint
        // vertex colours, see `color_at`
        if let Some(m) = self.hard_paint_at(p) {
            return Some(m);
        }
        self.base_mat_at(p, tol)
    }

    /// The material of the last hard paint part (no blend) that covers `p`.
    pub fn hard_paint_at(&self, p: Vec3) -> Option<usize> {
        self.parts.iter().rev().find(|part| part.op == Op::Paint && part.k <= 0.0 && part.dist(p) < 0.0).and_then(|part| part.mat)
    }

    pub fn has_soft_paint(&self) -> bool {
        self.parts.iter().any(|p| p.op == Op::Paint && p.k > 0.0)
    }

    /// Vertex colour (linear RGB): the surface material under all paint, then every soft paint
    /// in list order, fading over ±blend around its edge.
    pub fn color_at(&self, p: Vec3, tol: f32, colors: &[Vec3], default: Vec3) -> Vec3 {
        let mut c = self.base_color_at(p, tol, colors, default);
        for part in &self.parts {
            if part.op == Op::Paint && part.k > 0.0 {
                let d = part.dist(p);
                if d < part.k {
                    let x = ((part.k - d) / (2.0 * part.k)).clamp(0.0, 1.0);
                    let a = x * x * (3.0 - 2.0 * x);
                    if let Some(m) = part.mat {
                        c = c.lerp(colors[m], a);
                    }
                }
            }
        }
        c
    }

    /// Colour from shape parts, blended like the shape: next to the nearest add part, other add
    /// parts fade in over the smaller of the two blend radii. Cuts with a material win.
    fn base_color_at(&self, p: Vec3, tol: f32, colors: &[Vec3], default: Vec3) -> Vec3 {
        for part in self.parts.iter().rev() {
            if part.op == Op::Sub || part.op == Op::Inter {
                if let Some(m) = part.mat {
                    if part.dist(p).abs() < tol {
                        return colors[m];
                    }
                }
            }
        }
        let adds: Vec<(f32, f32, Vec3)> = self
            .parts
            .iter()
            .filter(|q| q.op == Op::Add)
            .map(|q| (q.dist(p), q.k, q.mat.map_or(default, |m| colors[m])))
            .collect();
        let Some(&(dmin, kmin, cmin)) = adds.iter().min_by(|a, b| a.0.total_cmp(&b.0)) else { return default };
        let (mut sum, mut wsum) = (cmin, 1.0f32);
        for &(d, k, c) in &adds {
            let ke = k.min(kmin);
            if ke > 0.0 && d > dmin && d - dmin < ke {
                let w = (1.0 - (d - dmin) / ke).powi(2);
                sum += c * w;
                wsum += w;
            }
        }
        sum / wsum
    }

    /// Skin influence of the shape parts at `p`: (part index, mirror side, weight), blended like
    /// the colour (nearest add part, others fading over the smaller blend radius, at least `floor`).
    pub fn part_weights(&self, p: Vec3, floor: f32) -> Vec<(usize, bool, f32)> {
        let mut ds: Vec<(usize, bool, f32, f32)> = Vec::new();
        for (i, q) in self.parts.iter().enumerate() {
            if q.op != Op::Add {
                continue;
            }
            ds.push((i, false, q.dist_one(p), q.k));
            if let Some(ax) = q.mirror {
                let mut m = p;
                m[ax] = -m[ax];
                ds.push((i, true, q.dist_one(m), q.k));
            }
        }
        let Some(&(_, _, dmin, kmin)) = ds.iter().min_by(|a, b| a.2.total_cmp(&b.2)) else { return Vec::new() };
        let mut out = Vec::new();
        for &(i, side, d, k) in &ds {
            let ke = k.min(kmin).max(floor);
            if d - dmin < ke {
                out.push((i, side, (1.0 - (d - dmin) / ke).powi(2)));
            }
        }
        out
    }

    /// The material from shape parts only (cuts with a material, else the nearest add part).
    pub fn base_mat_at(&self, p: Vec3, tol: f32) -> Option<usize> {
        for part in self.parts.iter().rev() {
            if part.op == Op::Sub || part.op == Op::Inter {
                if let Some(m) = part.mat {
                    if part.dist(p).abs() < tol {
                        return Some(m);
                    }
                }
            }
        }
        let mut best: Option<(f32, Option<usize>)> = None;
        for part in &self.parts {
            if part.op == Op::Add {
                let d = part.dist(p);
                if best.map_or(true, |(s, _)| d < s) {
                    best = Some((d, part.mat));
                }
            }
        }
        best.and_then(|b| b.1)
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut bmin = Vec3::splat(f32::MAX);
        let mut bmax = Vec3::splat(f32::MIN);
        let mut kmax = 0.0f32;
        let mut disp = 0.0f32;
        for p in &self.parts {
            kmax = kmax.max(p.k);
            if p.op == Op::Displace {
                disp += p.noise.as_ref().map_or(0.0, |n| n.amp);
            }
            if p.op == Op::Add {
                bmin = bmin.min(p.bmin);
                bmax = bmax.max(p.bmax);
            }
        }
        let g = self.noise.as_ref().map_or(0.0, |n| n.amp) + disp;
        (bmin - Vec3::splat(kmax + g), bmax + Vec3::splat(kmax + g))
    }
}

#[allow(dead_code)]
pub struct SculptInfo {
    pub voxel: f32,
    pub dims: [usize; 3],
    pub note: Option<String>,
}

const MAX_SAMPLES: usize = 24_000_000;

/// Mesh the field. Returns (mesh, per-triangle material) plus info.
pub fn mesh_field(field: &Field, voxel: f32, refine: usize, target_tris: usize) -> Result<(Mesh, Vec<Option<usize>>, SculptInfo)> {
    if !(voxel > 0.0) {
        bail!("sculpt: voxel must be > 0");
    }
    let (lo, hi) = field.bounds();
    let mut vox = voxel;
    let mut note = None;
    let dims_for = |v: f32| {
        let pad = 2.0 * v;
        let ext = (hi - lo) + Vec3::splat(2.0 * pad);
        let n = (ext / v).ceil() + Vec3::ONE;
        [n.x as usize + 1, n.y as usize + 1, n.z as usize + 1]
    };
    let mut dims = dims_for(vox);
    let total = dims[0] * dims[1] * dims[2];
    if total > MAX_SAMPLES {
        vox *= (total as f32 / MAX_SAMPLES as f32).cbrt() * 1.02;
        dims = dims_for(vox);
        note = Some(format!("voxel {voxel} too fine for this size; used {vox:.4}"));
    }
    let [nx, ny, nz] = dims;
    let origin = lo - Vec3::splat(2.0 * vox);
    let gp = |i: usize, j: usize, k: usize| origin + Vec3::new(i as f32, j as f32, k as f32) * vox;
    let vals: Vec<f32> = (0..nx * ny * nz)
        .into_par_iter()
        .map(|idx| {
            let i = idx % nx;
            let j = (idx / nx) % ny;
            let k = idx / (nx * ny);
            field.eval(gp(i, j, k))
        })
        .collect();
    let vi = |i: usize, j: usize, k: usize| i + j * nx + k * nx * ny;
    let (cx, cy, cz) = (nx - 1, ny - 1, nz - 1);
    let ci = |i: usize, j: usize, k: usize| i + j * cx + k * cx * cy;

    // One vertex per surface *patch* in each cell (not per cell): crossing edges are grouped the way
    // marching cubes would connect them, so two sheets passing through one cell get two vertices
    // and the mesh stays manifold. Ambiguous faces are decided by the sign of the face centre,
    // which both neighbouring cells see identically.
    const EDGES: [(usize, usize); 12] = [
        (0, 1), (2, 3), (4, 5), (6, 7), // x edges
        (0, 2), (1, 3), (4, 6), (5, 7), // y edges
        (0, 4), (1, 5), (2, 6), (3, 7), // z edges
    ];
    // cube faces as corner cycles
    const FACES: [[usize; 4]; 6] = [[0, 2, 6, 4], [1, 3, 7, 5], [0, 1, 5, 4], [2, 3, 7, 6], [0, 1, 3, 2], [4, 5, 7, 6]];
    fn edge_of(a: usize, b: usize) -> usize {
        let (a, b) = (a.min(b), a.max(b));
        EDGES.iter().position(|&e| e == (a, b)).unwrap()
    }
    struct CellPatches {
        verts: Vec<Vec3>,
        /// edge index -> patch (u8::MAX = no crossing)
        edge_patch: [u8; 12],
    }
    let cells: Vec<Option<CellPatches>> = (0..cx * cy * cz)
        .into_par_iter()
        .map(|c| {
            let i = c % cx;
            let j = (c / cx) % cy;
            let k = c / (cx * cy);
            let mut v = [0.0f32; 8];
            let mut inside = 0;
            for corner in 0..8 {
                let (di, dj, dk) = (corner & 1, (corner >> 1) & 1, (corner >> 2) & 1);
                v[corner] = vals[vi(i + di, j + dj, k + dk)];
                if v[corner] < 0.0 {
                    inside += 1;
                }
            }
            if inside == 0 || inside == 8 {
                return None;
            }
            let ins = |c: usize| v[c] < 0.0;
            let mut parent: [usize; 12] = std::array::from_fn(|x| x);
            fn find(p: &mut [usize; 12], x: usize) -> usize {
                let mut r = x;
                while p[r] != r {
                    r = p[r];
                }
                p[x] = r;
                r
            }
            let mut join = |a: usize, b: usize| {
                let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
                if ra != rb {
                    parent[ra] = rb;
                }
            };
            for f in FACES {
                let e: [usize; 4] = std::array::from_fn(|q| edge_of(f[q], f[(q + 1) % 4]));
                let cross: Vec<usize> = (0..4).filter(|&q| ins(f[q]) != ins(f[(q + 1) % 4])).collect();
                match cross.len() {
                    2 => join(e[cross[0]], e[cross[1]]),
                    4 => {
                        let centre_inside = (v[f[0]] + v[f[1]] + v[f[2]] + v[f[3]]) < 0.0;
                        // each corner of the minority side (the one that does not connect through
                        // the centre) is cut off by its own curve: join the two edges around it
                        for q in 0..4 {
                            if ins(f[q]) != centre_inside {
                                join(e[(q + 3) % 4], e[q]);
                            }
                        }
                    }
                    _ => {}
                }
            }
            let base = gp(i, j, k);
            let mut edge_patch = [u8::MAX; 12];
            let mut roots: Vec<usize> = Vec::new();
            let mut sums: Vec<(Vec3, f32)> = Vec::new();
            for (ei, &(a, b)) in EDGES.iter().enumerate() {
                if ins(a) == ins(b) {
                    continue;
                }
                let r = find(&mut parent, ei);
                let slot = match roots.iter().position(|&x| x == r) {
                    Some(s) => s,
                    None => {
                        roots.push(r);
                        sums.push((Vec3::ZERO, 0.0));
                        roots.len() - 1
                    }
                };
                let t = v[a] / (v[a] - v[b]);
                let pa = Vec3::new((a & 1) as f32, ((a >> 1) & 1) as f32, ((a >> 2) & 1) as f32);
                let pb = Vec3::new((b & 1) as f32, ((b >> 1) & 1) as f32, ((b >> 2) & 1) as f32);
                sums[slot].0 += pa + (pb - pa) * t;
                sums[slot].1 += 1.0;
                edge_patch[ei] = slot as u8;
            }
            Some(CellPatches { verts: sums.iter().map(|(s, n)| base + *s / *n * vox).collect(), edge_patch })
        })
        .collect();
    let mut cell_base = vec![u32::MAX; cells.len()];
    let mut pos = Vec::new();
    for (c, v) in cells.iter().enumerate() {
        if let Some(cp) = v {
            cell_base[c] = pos.len() as u32;
            pos.extend_from_slice(&cp.verts);
        }
    }
    // vertex of cell `c` for the grid edge that is edge `e` of that cell
    let vert = |c: usize, e: usize| -> u32 {
        match &cells[c] {
            Some(cp) if cp.edge_patch[e] != u8::MAX => cell_base[c] + cp.edge_patch[e] as u32,
            _ => u32::MAX,
        }
    };
    // cell-local edge ids for a grid edge seen from the four cells around it
    // (corner of the grid point inside each cell -> edge along the axis)
    let ex = [edge_of(6, 7), edge_of(4, 5), edge_of(0, 1), edge_of(2, 3)];
    let ey = [edge_of(5, 7), edge_of(1, 3), edge_of(0, 2), edge_of(4, 6)];
    let ez = [edge_of(3, 7), edge_of(2, 6), edge_of(0, 4), edge_of(1, 5)];
    // quads across sign-changing grid edges
    let mut quads: Vec<[u32; 4]> = Vec::new();
    let mut emit = |c: [u32; 4], inside_low: bool| {
        if c.iter().any(|&x| x == u32::MAX) {
            return;
        }
        if inside_low { quads.push(c) } else { quads.push([c[3], c[2], c[1], c[0]]) }
    };
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                let v0 = vals[vi(i, j, k)];
                // x edge
                if i + 1 < nx && j >= 1 && k >= 1 && j < cy && k < cz {
                    let v1 = vals[vi(i + 1, j, k)];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        emit(
                            [vert(ci(i, j - 1, k - 1), ex[0]), vert(ci(i, j, k - 1), ex[1]), vert(ci(i, j, k), ex[2]), vert(ci(i, j - 1, k), ex[3])],
                            v0 < 0.0,
                        );
                    }
                }
                // y edge
                if j + 1 < ny && i >= 1 && k >= 1 && i < cx && k < cz {
                    let v1 = vals[vi(i, j + 1, k)];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        emit(
                            [vert(ci(i - 1, j, k - 1), ey[0]), vert(ci(i - 1, j, k), ey[1]), vert(ci(i, j, k), ey[2]), vert(ci(i, j, k - 1), ey[3])],
                            v0 < 0.0,
                        );
                    }
                }
                // z edge
                if k + 1 < nz && i >= 1 && j >= 1 && i < cx && j < cy {
                    let v1 = vals[vi(i, j, k + 1)];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        emit(
                            [vert(ci(i - 1, j - 1, k), ez[0]), vert(ci(i, j - 1, k), ez[1]), vert(ci(i, j, k), ez[2]), vert(ci(i - 1, j, k), ez[3])],
                            v0 < 0.0,
                        );
                    }
                }
            }
        }
    }
    // refine: project onto the surface
    let h = vox * 0.5;
    let project = |pos: &mut Vec<Vec3>, steps: usize, limit: f32| {
        pos.par_iter_mut().for_each(|p| {
            let start = *p;
            for _ in 0..steps {
                let d = field.eval(*p);
                let g = field.grad(*p, h);
                let gl2 = g.length_squared();
                if gl2 < 1e-12 {
                    break;
                }
                *p -= g * (d / gl2);
            }
            if p.distance(start) > limit || !p.is_finite() {
                *p = start;
            }
        });
    };
    project(&mut pos, refine, vox * 1.5);
    let mut m = Mesh { pos, idx: Vec::with_capacity(quads.len() * 6), ..Default::default() };
    for q in quads {
        let [a, b, c, d] = q;
        let (pa, pb, pc, pd) = (m.pos[a as usize], m.pos[b as usize], m.pos[c as usize], m.pos[d as usize]);
        if pa.distance_squared(pc) <= pb.distance_squared(pd) {
            m.tri(a, b, c);
            m.tri(a, c, d);
        } else {
            m.tri(a, b, d);
            m.tri(b, c, d);
        }
    }
    m.weld(vox * 0.02);
    let dropped = drop_islands(&mut m, 0.01);
    if dropped > 0 {
        let msg = format!("removed {dropped} tiny loose piece(s) (noise crumbs, < 1% of the surface)");
        note = Some(match note {
            Some(n) => format!("{n}; {msg}"),
            None => msg,
        });
    }
    let mut mats: Vec<Option<usize>> = m.pos.par_iter().map(|p| field.mat_at(*p, vox)).collect();
    // a lower level of detail (`forge pack`): a fraction of what this sculpt has at full detail
    let target_tris = match crate::build::tris_scale() {
        Some(s) => {
            let full = if target_tris > 0 { target_tris.min(m.tri_count()) } else { m.tri_count() };
            ((full as f32 * s).round() as usize).max(32)
        }
        None => target_tris,
    };
    if target_tris > 0 && m.tri_count() > target_tris {
        let debug = std::env::var("FORGE_DEBUG").is_ok();
        if debug {
            eprintln!("pre-decimate: {}", crate::decimate::edge_stats(&m.idx));
            let mut edges = std::collections::HashMap::new();
            for t in m.idx.chunks_exact(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *edges.entry((a.min(b), a.max(b))).or_insert(0u32) += 1;
                }
            }
            for ((a, _), c) in edges.iter().filter(|(_, c)| **c > 2).take(8) {
                let p = m.pos[*a as usize];
                eprintln!("  nonmanifold x{c} at {:.3} {:.3} {:.3} field {:.4}", p.x, p.y, p.z, field.eval(p));
            }
        }
        let (p2, i2, kept) = crate::decimate::decimate(&m.pos, &m.idx, Some(&mats), target_tris);
        if debug {
            eprintln!("post-decimate: {}", crate::decimate::edge_stats(&i2));
        }
        // collapses never cross materials, so each kept vertex keeps its original material
        mats = kept.iter().map(|&k| mats[k as usize]).collect();
        m.pos = p2;
        m.idx = i2;
        project(&mut m.pos, 2, vox * 4.0);
    }
    let tmats = split_material_boundaries(&mut m, &mats, |p| {
        let mut p = p;
        for _ in 0..2 {
            let d = field.eval(p);
            let g = field.grad(p, h);
            let gl2 = g.length_squared();
            if gl2 < 1e-12 {
                break;
            }
            p -= g * (d / gl2);
        }
        p
    });
    m.nrm = m.pos.par_iter().map(|p| field.grad(*p, h).normalize_or(Vec3::Y)).collect();
    Ok((m, tmats, SculptInfo { voxel: vox, dims, note }))
}

/// Remove connected pieces with fewer than `frac` of all triangles (only when there is more than
/// one piece). Returns how many pieces were removed.
fn drop_islands(m: &mut Mesh, frac: f32) -> usize {
    let n = m.pos.len();
    let mut parent: Vec<u32> = (0..n as u32).collect();
    fn find(p: &mut [u32], mut x: u32) -> u32 {
        while p[x as usize] != x {
            p[x as usize] = p[p[x as usize] as usize];
            x = p[x as usize];
        }
        x
    }
    for t in m.idx.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2])] {
            let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
            if ra != rb {
                parent[ra as usize] = rb;
            }
        }
    }
    let mut count: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    let roots: Vec<u32> = m.idx.chunks_exact(3).map(|t| find(&mut parent, t[0])).collect();
    for r in &roots {
        *count.entry(*r).or_insert(0) += 1;
    }
    if count.len() < 2 {
        return 0;
    }
    let total = roots.len() as f32;
    let small: std::collections::HashSet<u32> = count.iter().filter(|(_, c)| (**c as f32) < total * frac).map(|(r, _)| *r).collect();
    if small.is_empty() || small.len() == count.len() {
        return 0;
    }
    let mut idx = Vec::with_capacity(m.idx.len());
    for (t, r) in m.idx.chunks_exact(3).zip(&roots) {
        if !small.contains(r) {
            idx.extend_from_slice(t);
        }
    }
    m.idx = idx;
    m.weld(0.0); // compact unreferenced vertices (eps 0 only merges identical positions)
    small.len()
}

/// Triangles whose corners have different materials are cut at edge midpoints so colour
/// boundaries follow half-edges instead of whole triangles. Returns one material per triangle.
fn split_material_boundaries(m: &mut Mesh, vmat: &[Option<usize>], project: impl Fn(Vec3) -> Vec3) -> Vec<Option<usize>> {
    use std::collections::HashMap;
    let mut mids: HashMap<(u32, u32), u32> = HashMap::new();
    let mut idx = Vec::with_capacity(m.idx.len());
    let mut tm = Vec::with_capacity(m.idx.len() / 3);
    let old = std::mem::take(&mut m.idx);
    let mut mid = |a: u32, b: u32, m: &mut Mesh| -> u32 {
        *mids.entry((a.min(b), a.max(b))).or_insert_with(|| {
            let p = project((m.pos[a as usize] + m.pos[b as usize]) * 0.5);
            m.pos.push(p);
            (m.pos.len() - 1) as u32
        })
    };
    for t in old.chunks_exact(3) {
        let (a, b, c) = (t[0], t[1], t[2]);
        let (ma, mb, mc) = (vmat[a as usize], vmat[b as usize], vmat[c as usize]);
        if ma == mb && mb == mc {
            idx.extend_from_slice(&[a, b, c]);
            tm.push(ma);
            continue;
        }
        if ma != mb && mb != mc && ma != mc {
            // three materials: split every edge so neighbours stay crack-free
            let (mab, mbc, mca) = (mid(a, b, m), mid(b, c, m), mid(c, a, m));
            idx.extend_from_slice(&[a, mab, mca, mab, b, mbc, mca, mbc, c, mab, mbc, mca]);
            tm.extend_from_slice(&[ma, mb, mc, ma]);
            continue;
        }
        // rotate so the odd corner comes first, keeping the winding
        let (o, p, q) = if mb == mc { (a, b, c) } else if ma == mc { (b, c, a) } else { (c, a, b) };
        let m1 = mid(o, p, m);
        let m2 = mid(o, q, m);
        let (mo, mp) = (vmat[o as usize], vmat[p as usize]);
        idx.extend_from_slice(&[o, m1, m2]);
        tm.push(mo);
        idx.extend_from_slice(&[m1, p, q]);
        tm.push(mp);
        idx.extend_from_slice(&[m1, q, m2]);
        tm.push(mp);
    }
    m.idx = idx;
    tm
}

/// Split a mesh with per-triangle materials into one mesh per material.
pub fn split_by_material(m: &Mesh, tmat: &[Option<usize>], default: usize) -> Vec<(Mesh, usize)> {
    split_by_key(m, tmat, None, default).into_iter().map(|(m, k, _)| (m, k)).collect()
}

/// One mesh per (material, flag) pair; vertex colours are carried along.
pub fn split_by_key(m: &Mesh, tmat: &[Option<usize>], flag: Option<&[bool]>, default: usize) -> Vec<(Mesh, usize, bool)> {
    use std::collections::HashMap;
    let mut out: Vec<(Mesh, usize, bool)> = Vec::new();
    let mut slot: HashMap<(usize, bool), usize> = HashMap::new();
    let mut remap: Vec<HashMap<u32, u32>> = Vec::new();
    let hc = m.has_col();
    for (ti, t) in m.idx.chunks_exact(3).enumerate() {
        let key = (tmat[ti].unwrap_or(default), flag.is_some_and(|f| f[ti]));
        let s = *slot.entry(key).or_insert_with(|| {
            out.push((Mesh::default(), key.0, key.1));
            remap.push(HashMap::new());
            out.len() - 1
        });
        let mut tri = [0u32; 3];
        for (k, &i) in t.iter().enumerate() {
            let (mesh, map) = (&mut out[s].0, &mut remap[s]);
            tri[k] = *map.entry(i).or_insert_with(|| {
                mesh.pos.push(m.pos[i as usize]);
                mesh.nrm.push(m.nrm[i as usize]);
                if hc {
                    mesh.col.push(m.col[i as usize]);
                }
                (mesh.pos.len() - 1) as u32
            });
        }
        out[s].0.tri(tri[0], tri[1], tri[2]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desc(shape: &str) -> SdfDesc {
        SdfDesc {
            shape: shape.into(),
            pos: [0.0; 3],
            rot: [0.0; 3],
            r: 0.5,
            r2: 0.2,
            size: [1.0, 1.0, 1.0],
            a: [0.0, -0.5, 0.0],
            b: [0.0, 0.5, 0.0],
            round: 0.0,
            op: "add".into(),
            blend: 0.0,
            mat: None,
            mirror: None,
            noise: None,
            bone: None,
        }
    }

    fn edge_use(m: &Mesh) -> (usize, usize) {
        let mut edges = std::collections::HashMap::new();
        for t in m.idx.chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_insert(0u32) += 1;
            }
        }
        (edges.values().filter(|&&c| c == 1).count(), edges.values().filter(|&&c| c > 2).count())
    }

    #[test]
    fn soft_paint_fades_over_its_blend() {
        let mut body = desc("sphere");
        body.r = 1.0;
        body.mat = Some(0.0);
        let mut patch = desc("sphere");
        patch.op = "paint".into();
        patch.pos = [1.0, 0.0, 0.0];
        patch.r = 0.5;
        patch.blend = 0.1;
        patch.mat = Some(1.0);
        let f = Field::from_desc(&[body, patch], None).unwrap();
        let cols = [Vec3::ZERO, Vec3::ONE];
        assert!(f.has_soft_paint());
        // inside the patch by more than blend, outside by more than blend, and on its edge
        assert!((f.color_at(Vec3::new(0.95, 0.0, 0.0), 0.01, &cols, Vec3::ZERO).x - 1.0).abs() < 1e-4);
        assert!(f.color_at(Vec3::new(0.0, 1.0, 0.0), 0.01, &cols, Vec3::ZERO).x < 1e-4);
        let edge = f.color_at(Vec3::new(0.5, 0.0, 0.0), 0.01, &cols, Vec3::ZERO).x;
        assert!((edge - 0.5).abs() < 0.05, "{edge}");
        // soft paint does not claim triangles
        assert_eq!(f.mat_at(Vec3::new(0.95, 0.0, 0.0), 0.01), Some(0));
    }

    #[test]
    fn thin_gaps_and_steep_noise_stay_manifold() {
        // two spheres 0.3 voxel apart (one cell holds both sheets) and a steep ridged noise ball
        let mut a = desc("sphere");
        a.pos = [-0.503, 0.0, 0.0];
        let mut b = desc("sphere");
        b.pos = [0.503, 0.0, 0.0];
        let mut n = desc("sphere");
        n.pos = [0.0, 1.5, 0.0];
        n.noise = Some(NoiseDesc { amp: 0.06, size: 0.25, kind: "ridged".into(), octaves: 4.0, seed: 1.0 });
        let f = Field::from_desc(&[a, b, n], None).unwrap();
        let (m, _, _) = mesh_field(&f, 0.02, 3, 0).unwrap();
        let (open, nm) = edge_use(&m);
        assert_eq!((open, nm), (0, 0), "open / non-manifold edges");
    }

    #[test]
    fn sphere_mesh_is_closed_and_outward() {
        let f = Field::from_desc(&[desc("sphere")], None).unwrap();
        let (m, _, _) = mesh_field(&f, 0.02, 3, 0).unwrap();
        let vol: f32 = m
            .idx
            .chunks_exact(3)
            .map(|t| {
                let (a, b, c) = (m.pos[t[0] as usize], m.pos[t[1] as usize], m.pos[t[2] as usize]);
                a.dot(b.cross(c)) / 6.0
            })
            .sum();
        let exact = 4.0 / 3.0 * std::f32::consts::PI * 0.125;
        assert!((vol - exact).abs() / exact < 0.02, "{vol} vs {exact}");
    }

    #[test]
    fn distances_are_sane() {
        for s in ["sphere", "ellipsoid", "box", "capsule", "cone", "torus", "cyl"] {
            let f = Field::from_desc(&[desc(s)], None).unwrap();
            assert!(f.eval(Vec3::new(5.0, 5.0, 5.0)) > 1.0, "{s}");
        }
        let f = Field::from_desc(&[desc("box")], None).unwrap();
        assert!((f.eval(Vec3::new(1.0, 0.0, 0.0)) - 0.5).abs() < 1e-5);
    }

    /// Skipping parts whose bounding box is out of reach must not change the field: exactly for shapes with
    /// exact distances, and near the surface for all (the ellipsoid distance is an estimate that can dip below
    /// its box distance far away, which never moves the surface).
    #[test]
    fn far_part_skipping_matches_full_evaluation() {
        far_part_check(&["sphere", "box", "capsule", "cone"], 1e9);
        far_part_check(&["sphere", "ellipsoid", "box", "capsule", "cone"], 0.08);
    }

    fn far_part_check(shapes: &[&str], near: f32) {
        let mut parts = Vec::new();
        let mut seed = 7u32;
        let mut rnd = || {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            (seed >> 8) as f32 / (1u32 << 24) as f32
        };
        for i in 0..40 {
            let shape = shapes[i % shapes.len()];
            let mut d = desc(shape);
            d.pos = [rnd() * 2.0 - 1.0, rnd() * 2.0 - 1.0, rnd() * 2.0 - 1.0];
            d.rot = [rnd() * 90.0, rnd() * 90.0, 0.0];
            d.r = 0.05 + rnd() * 0.2;
            d.r2 = 0.03 + rnd() * 0.1;
            d.size = [0.1 + rnd() * 0.3, 0.1 + rnd() * 0.3, 0.1 + rnd() * 0.3];
            d.blend = rnd() * 0.15;
            if i % 7 == 3 {
                d.op = "sub".into();
            }
            if i % 4 == 1 {
                d.mirror = Some("x".into());
            }
            parts.push(d);
        }
        let f = Field::from_desc(&parts, None).unwrap();
        let full = |p: Vec3| {
            let mut d = 1e9f32;
            for part in &f.parts {
                d = match part.op {
                    Op::Add => smin(d, part.dist(p), part.k),
                    Op::Sub => smax(d, -part.dist(p), part.k),
                    _ => d,
                };
            }
            d
        };
        for _ in 0..20000 {
            let p = Vec3::new(rnd() * 3.0 - 1.5, rnd() * 3.0 - 1.5, rnd() * 3.0 - 1.5);
            let (a, b) = (f.eval(p), full(p));
            if b.abs() < near {
                assert!((a - b).abs() < 1e-4, "at {p}: skipped {a} vs full {b}");
            } else {
                assert_eq!(a < 0.0, b < 0.0, "at {p}: skipped {a} vs full {b}");
            }
        }
    }

    #[test]
    fn occlusion_is_dark_in_a_crease_and_open_on_a_ball() {
        let mut a = desc("sphere");
        a.pos = [-0.45, 0.0, 0.0];
        let mut b = desc("sphere");
        b.pos = [0.45, 0.0, 0.0];
        let f = Field::from_desc(&[a, b], None).unwrap();
        let open = f.occlusion(Vec3::new(-0.95, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), 0.2);
        // in the crease where the two balls meet, looking up
        let y = (0.5f32 * 0.5 - 0.45 * 0.45).sqrt();
        let crease = f.occlusion(Vec3::new(0.0, y, 0.0), Vec3::new(0.0, 1.0, 0.0), 0.2);
        assert!(open > 0.95, "open {open}");
        assert!(crease < open - 0.05, "crease {crease} open {open}");
    }
}

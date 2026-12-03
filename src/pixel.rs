//! Pixel-art sprites from high-resolution renders: each output pixel is a block of the render that is
//! either the model (coverage ≥ 50%, the block's mean colour), a flat shadow pixel or empty: no partial
//! alpha, no anti-aliasing. An optional one-pixel outline (a darker shade of the colour it borders) and
//! one palette shared by every frame (k-means in Oklab), so colours do not flicker between frames.

use image::{Rgba, RgbaImage};

/// One reduced frame: sRGB colour (0..1) per model pixel, `shadow` marks flat shadow pixels.
pub struct PixFrame {
    pub w: u32,
    pub h: u32,
    pub col: Vec<Option<[f32; 3]>>,
    pub shadow: Vec<bool>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outline {
    None,
    /// a darker shade of the neighbouring colour ("selective outline")
    Shade,
    /// near-black
    Dark,
}

impl Outline {
    pub fn parse(s: &str) -> Option<Outline> {
        Some(match s {
            "none" | "off" => Outline::None,
            "shade" | "selout" | "on" => Outline::Shade,
            "dark" | "black" => Outline::Dark,
            _ => return None,
        })
    }
}

/// Reduce `k`×`k` blocks. `model`: render without shadow; `shadowed`: the same render with the shadow
/// (None = no shadow). Colours are averaged in linear light over the covered sub-pixels.
pub fn reduce(model: &RgbaImage, shadowed: Option<&RgbaImage>, k: u32) -> PixFrame {
    let (w, h) = (model.width() / k, model.height() / k);
    let mut col = vec![None; (w * h) as usize];
    let mut shadow = vec![false; (w * h) as usize];
    let lin = |c: u8| to_lin(c as f32 / 255.0);
    for y in 0..h {
        for x in 0..w {
            let (mut cover, mut acc, mut sh) = (0.0f32, [0.0f32; 3], 0.0f32);
            for dy in 0..k {
                for dx in 0..k {
                    let p = model.get_pixel(x * k + dx, y * k + dy);
                    let a = p[3] as f32 / 255.0;
                    cover += a;
                    for c in 0..3 {
                        acc[c] += lin(p[c]) * a;
                    }
                    if let Some(s) = shadowed {
                        let q = s.get_pixel(x * k + dx, y * k + dy);
                        sh += (q[3] as f32 / 255.0 - a).max(0.0);
                    }
                }
            }
            let n = (k * k) as f32;
            let i = (y * w + x) as usize;
            if cover / n >= 0.5 {
                col[i] = Some([0, 1, 2].map(|c| to_srgb(acc[c] / cover)));
            } else if sh / n >= 0.12 {
                shadow[i] = true;
            }
        }
    }
    PixFrame { w, h, col, shadow }
}

pub fn outline(f: &mut PixFrame, mode: Outline) {
    if mode == Outline::None {
        return;
    }
    let (w, h) = (f.w as i64, f.h as i64);
    let mut add = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if f.col[i].is_some() {
                continue;
            }
            let mut acc = [0.0f32; 3];
            let mut n = 0;
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                if let Some(c) = f.col[(ny * w + nx) as usize] {
                    for k in 0..3 {
                        acc[k] += c[k];
                    }
                    n += 1;
                }
            }
            if n > 0 {
                let c = acc.map(|v| v / n as f32);
                let o = match mode {
                    Outline::Dark => [0.08, 0.06, 0.05],
                    _ => {
                        let mut l = oklab(c);
                        l[0] *= 0.42;
                        l[1] *= 0.8;
                        l[2] *= 0.8;
                        from_oklab(l)
                    }
                };
                add.push((i, o));
            }
        }
    }
    for (i, c) in add {
        f.col[i] = Some(c);
        f.shadow[i] = false;
    }
}

fn to_lin(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// sRGB (0..1) to Oklab.
pub fn oklab(c: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(to_lin);
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

pub fn from_oklab(c: [f32; 3]) -> [f32; 3] {
    let l = c[0] + 0.3963377774 * c[1] + 0.2158037573 * c[2];
    let m = c[0] - 0.1055613458 * c[1] - 0.0638541728 * c[2];
    let s = c[0] - 0.0894841775 * c[1] - 1.2914855480 * c[2];
    let (l, m, s) = (l * l * l, m * m * m, s * s * s);
    [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ]
    .map(to_srgb)
}

fn d2(a: [f32; 3], b: [f32; 3]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// Palette space: Oklab with the colour axes doubled, so a small gold or red area is not merged into a
/// large brown one that is only a little darker or lighter.
const CHROMA: f32 = 2.0;

fn pspace(c: [f32; 3]) -> [f32; 3] {
    let l = oklab(c);
    [l[0], l[1] * CHROMA, l[2] * CHROMA]
}

fn from_pspace(p: [f32; 3]) -> [f32; 3] {
    from_oklab([p[0], p[1] / CHROMA, p[2] / CHROMA])
}

/// One palette of at most `n` colours for all frames: k-means in Oklab over a histogram of the colours
/// (5 bits per channel), seeded deterministically (most common colour, then the farthest weighted by count).
pub fn palette(frames: &[PixFrame], n: usize) -> Vec<[f32; 3]> {
    use std::collections::HashMap;
    let mut hist: HashMap<[u8; 3], (u32, [f32; 3])> = HashMap::new();
    for f in frames {
        for c in f.col.iter().flatten() {
            let key = c.map(|v| (v.clamp(0.0, 1.0) * 31.0).round() as u8);
            let e = hist.entry(key).or_insert((0, [0.0; 3]));
            e.0 += 1;
            for k in 0..3 {
                e.1[k] += c[k];
            }
        }
    }
    let mut pts: Vec<(f32, [f32; 3])> = hist.values().map(|(cnt, s)| (*cnt as f32, pspace(s.map(|v| v / *cnt as f32)))).collect();
    pts.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1[0].total_cmp(&b.1[0])));
    if pts.is_empty() {
        return Vec::new();
    }
    let n = n.clamp(1, pts.len());
    let mut cent: Vec<[f32; 3]> = vec![pts[0].1];
    while cent.len() < n {
        let best = pts
            .iter()
            .map(|(w, p)| (w.sqrt() * cent.iter().map(|c| d2(*c, *p)).fold(f32::MAX, f32::min), *p))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        if best.0 <= 0.0 {
            break;
        }
        cent.push(best.1);
    }
    // square-root weights: large areas still win, but small distinct colours (gold, eyes, gems) keep a slot
    for (w, _) in pts.iter_mut() {
        *w = w.sqrt();
    }
    for _ in 0..16 {
        let mut sum = vec![([0.0f32; 3], 0.0f32); cent.len()];
        for (w, p) in &pts {
            let j = nearest(&cent, *p);
            for k in 0..3 {
                sum[j].0[k] += p[k] * w;
            }
            sum[j].1 += w;
        }
        for (j, (s, w)) in sum.iter().enumerate() {
            if *w > 0.0 {
                cent[j] = s.map(|v| v / w);
            }
        }
    }
    let mut out: Vec<[f32; 3]> = cent.into_iter().map(from_pspace).collect();
    out.sort_by(|a, b| oklab(*a)[0].total_cmp(&oklab(*b)[0]));
    out.dedup_by(|a, b| d2(*a, *b) < 1e-8);
    out
}

fn nearest(cent: &[[f32; 3]], p: [f32; 3]) -> usize {
    let mut best = (f32::MAX, 0);
    for (j, c) in cent.iter().enumerate() {
        let d = d2(*c, p);
        if d < best.0 {
            best = (d, j);
        }
    }
    best.1
}

/// The frame as RGBA: model pixels snapped to the palette (opaque), shadow pixels black at `shadow_alpha`.
pub fn to_rgba(f: &PixFrame, pal: &[[f32; 3]], shadow_alpha: f32) -> RgbaImage {
    let lab: Vec<[f32; 3]> = pal.iter().map(|c| pspace(*c)).collect();
    let mut img = RgbaImage::new(f.w, f.h);
    let sa = (shadow_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    for y in 0..f.h {
        for x in 0..f.w {
            let i = (y * f.w + x) as usize;
            let px = match f.col[i] {
                Some(c) => {
                    let q = if pal.is_empty() { c } else { pal[nearest(&lab, pspace(c))] };
                    let b = q.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
                    Rgba([b[0], b[1], b[2], 255])
                }
                None if f.shadow[i] && sa > 0 => Rgba([0, 0, 0, sa]),
                None => Rgba([0, 0, 0, 0]),
            };
            img.put_pixel(x, y, px);
        }
    }
    img
}

/// Nearest-neighbour upscale (for looking at pixel art).
pub fn upscale(img: &RgbaImage, s: u32) -> RgbaImage {
    image::imageops::resize(img, img.width() * s, img.height() * s, image::imageops::FilterType::Nearest)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a 4x-resolution "render": a red disc with a soft edge and a translucent shadow below it
    fn renders() -> (RgbaImage, RgbaImage) {
        let mut m = RgbaImage::new(64, 64);
        let mut s = RgbaImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                let d = (((x as f32 - 32.0).powi(2) + (y as f32 - 28.0).powi(2)).sqrt() - 16.0).clamp(-1.0, 1.0);
                let a = ((0.5 - d * 0.5) * 255.0) as u8;
                let shade = (120.0 + y as f32 * 2.0) as u8;
                m.put_pixel(x, y, Rgba([shade, 30, 20, a]));
                let sh = if y > 50 && (x as i32 - 32).abs() < 20 { 90 } else { 0 };
                s.put_pixel(x, y, Rgba([shade, 30, 20, a.max(sh)]));
            }
        }
        (m, s)
    }

    #[test]
    fn pixel_frames_have_hard_alpha_a_shared_palette_and_an_outline() {
        let (m, s) = renders();
        let mut f = reduce(&m, Some(&s), 4);
        assert_eq!((f.w, f.h), (16, 16));
        let before = f.col.iter().flatten().count();
        outline(&mut f, Outline::Shade);
        assert!(f.col.iter().flatten().count() > before, "outline adds pixels");
        let pal = palette(std::slice::from_ref(&f), 4);
        assert!(pal.len() <= 4 && pal.len() >= 2, "{}", pal.len());
        let img = to_rgba(&f, &pal, 0.4);
        let mut seen = std::collections::HashSet::new();
        for p in img.pixels() {
            assert!(p[3] == 0 || p[3] == 255 || p[3] == 102, "alpha {}", p[3]);
            if p[3] == 255 {
                seen.insert([p[0], p[1], p[2]]);
            }
        }
        assert!(seen.len() <= 4, "{} colours", seen.len());
        // the shadow survived below the disc, as flat pixels
        assert!(img.pixels().any(|p| p[3] == 102));
        // outline pixels are darker than the disc's colours
        let darkest = pal.iter().map(|c| oklab(*c)[0]).fold(f32::MAX, f32::min);
        assert!(darkest < 0.35, "{darkest}");
    }

    #[test]
    fn oklab_round_trips() {
        for c in [[0.1, 0.5, 0.9], [1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [0.8, 0.6, 0.3]] {
            let r = from_oklab(oklab(c));
            for k in 0..3 {
                assert!((r[k] - c[k]).abs() < 1e-3, "{c:?} -> {r:?}");
            }
        }
    }
}

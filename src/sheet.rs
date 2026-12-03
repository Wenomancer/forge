//! Contact sheets: tile several views into one image with labels (tiny built-in 5x7 font).

use image::{Rgba, RgbaImage};

fn glyph(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0A],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x11, 0x0A, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '.' => [0, 0, 0, 0, 0, 0x0C, 0x0C],
        ',' => [0, 0, 0, 0, 0x0C, 0x04, 0x08],
        ':' => [0, 0x0C, 0x0C, 0, 0x0C, 0x0C, 0],
        '-' => [0, 0, 0, 0x1F, 0, 0, 0],
        '+' => [0, 0x04, 0x04, 0x1F, 0x04, 0x04, 0],
        '/' => [0, 0x01, 0x02, 0x04, 0x08, 0x10, 0],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '=' => [0, 0, 0x1F, 0, 0x1F, 0, 0],
        '%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        '#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A],
        '_' => [0, 0, 0, 0, 0, 0, 0x1F],
        '|' => [0x04; 7],
        '\'' => [0x04, 0x04, 0, 0, 0, 0, 0],
        _ => [0; 7],
    }
}

pub fn text_width(s: &str, scale: u32) -> u32 {
    s.chars().count() as u32 * 6 * scale
}

pub fn draw_text(img: &mut RgbaImage, x: i32, y: i32, s: &str, scale: u32, color: [u8; 3]) {
    let (w, h) = (img.width() as i32, img.height() as i32);
    for (ci, ch) in s.chars().enumerate() {
        let g = glyph(ch);
        let ox = x + ci as i32 * 6 * scale as i32;
        for (row, bits) in g.iter().enumerate() {
            for col in 0..5 {
                if bits & (0x10 >> col) != 0 {
                    for dy in 0..scale as i32 {
                        for dx in 0..scale as i32 {
                            let px = ox + col * scale as i32 + dx;
                            let py = y + row as i32 * scale as i32 + dy;
                            if px >= 0 && py >= 0 && px < w && py < h {
                                img.put_pixel(px as u32, py as u32, Rgba([color[0], color[1], color[2], 255]));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// A horizontal line across the image at row `y`, blended at 70%.
pub fn hline(img: &mut RgbaImage, y: f32, color: [u8; 3]) {
    let yi = y.round() as i64;
    if yi < 0 || yi >= img.height() as i64 {
        return;
    }
    for x in 0..img.width() {
        let p = img.get_pixel_mut(x, yi as u32);
        for k in 0..3 {
            p[k] = (p[k] as f32 * 0.3 + color[k] as f32 * 0.7) as u8;
        }
    }
}

/// A filled dot with a dark outline.
pub fn dot(img: &mut RgbaImage, x: f32, y: f32, r: f32, color: [u8; 3]) {
    let (w, h) = (img.width() as i64, img.height() as i64);
    let ro = r + 1.5;
    for py in (y - ro).floor() as i64..=(y + ro).ceil() as i64 {
        for px in (x - ro).floor() as i64..=(x + ro).ceil() as i64 {
            if px < 0 || py < 0 || px >= w || py >= h {
                continue;
            }
            let d = ((px as f32 - x).powi(2) + (py as f32 - y).powi(2)).sqrt();
            if d <= r {
                img.put_pixel(px as u32, py as u32, Rgba([color[0], color[1], color[2], 255]));
            } else if d <= ro {
                img.put_pixel(px as u32, py as u32, Rgba([20, 20, 20, 255]));
            }
        }
    }
}

/// Label with a dark backing box in the top-left corner of a tile.
pub fn label(img: &mut RgbaImage, x: u32, y: u32, s: &str, scale: u32) {
    let tw = text_width(s, scale) + 6 * scale;
    let th = 7 * scale + 6 * scale;
    for py in y..(y + th).min(img.height()) {
        for px in x..(x + tw).min(img.width()) {
            let p = img.get_pixel_mut(px, py);
            for k in 0..3 {
                p[k] = (p[k] as f32 * 0.35) as u8;
            }
        }
    }
    draw_text(img, (x + 3 * scale) as i32, (y + 3 * scale) as i32, s, scale, [240, 240, 240]);
}

/// Tile images (all the same size) into a grid with `cols` columns and a footer line.
pub fn compose(tiles: &[(RgbaImage, String)], cols: u32, footer: &[String]) -> RgbaImage {
    let (tw, th) = (tiles[0].0.width(), tiles[0].0.height());
    let rows = (tiles.len() as u32).div_ceil(cols);
    let gap = 4;
    let scale = if tw >= 400 { 2 } else { 1 };
    let line_h = 7 * scale + 8;
    let foot = footer.len() as u32 * line_h + 8;
    let w = cols * tw + (cols + 1) * gap;
    let h = rows * th + (rows + 1) * gap + foot;
    let mut out = RgbaImage::from_pixel(w, h, Rgba([28, 30, 34, 255]));
    for (i, (img, name)) in tiles.iter().enumerate() {
        let (c, r) = (i as u32 % cols, i as u32 / cols);
        let (x0, y0) = (gap + c * (tw + gap), gap + r * (th + gap));
        image::imageops::replace(&mut out, img, x0 as i64, y0 as i64);
        label(&mut out, x0 + 6, y0 + 6, name, scale);
    }
    for (k, line) in footer.iter().enumerate() {
        let y = rows * th + (rows + 1) * gap + 6 + k as u32 * line_h;
        draw_text(&mut out, (gap + 4) as i32, y as i32, line, scale, [225, 225, 225]);
    }
    out
}

fn lin(c: u8) -> f32 {
    crate::build::srgb_to_linear(c as f32 / 255.0)
}

fn srgb(l: f32) -> u8 {
    let c = if l <= 0.0031308 { l * 12.92 } else { 1.055 * l.max(0.0).powf(1.0 / 2.4) - 0.055 };
    (c.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Halve an image with 2x2 averaging of premultiplied, linear colour (no dark fringes at
/// transparent edges).
pub fn downsample2_premul(img: &RgbaImage) -> RgbaImage {
    let (w, h) = (img.width() / 2, img.height() / 2);
    let mut out = RgbaImage::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let (mut c, mut a) = ([0.0f32; 3], 0.0f32);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let p = img.get_pixel(2 * x + dx, 2 * y + dy).0;
                let pa = p[3] as f32 / 255.0;
                for k in 0..3 {
                    c[k] += lin(p[k]) * pa;
                }
                a += pa;
            }
            let px = if a > 0.0 {
                [srgb(c[0] / a), srgb(c[1] / a), srgb(c[2] / a), (a / 4.0 * 255.0).round() as u8]
            } else {
                [0, 0, 0, 0]
            };
            out.put_pixel(x, y, Rgba(px));
        }
    }
    out
}

/// A transparent image over a light checkerboard (to look at sprites).
pub fn over_checker(img: &RgbaImage) -> RgbaImage {
    let mut out = RgbaImage::new(img.width(), img.height());
    for (x, y, p) in img.enumerate_pixels() {
        let bg = if ((x / 8) + (y / 8)) % 2 == 0 { 0.80 } else { 0.70 };
        let a = p.0[3] as f32 / 255.0;
        let mut q = [0u8; 4];
        for k in 0..3 {
            q[k] = srgb(lin(p.0[k]) * a + crate::build::srgb_to_linear(bg) * (1.0 - a));
        }
        q[3] = 255;
        out.put_pixel(x, y, Rgba(q));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downsample_keeps_edge_colour_without_dark_fringe() {
        // half the 2x2 block is opaque red, half transparent black: the result is red at 50% alpha
        let mut img = RgbaImage::new(2, 2);
        img.put_pixel(0, 0, Rgba([255, 0, 0, 255]));
        img.put_pixel(0, 1, Rgba([255, 0, 0, 255]));
        let out = downsample2_premul(&img);
        let p = out.get_pixel(0, 0).0;
        assert_eq!((p[0], p[1], p[2]), (255, 0, 0));
        assert!((p[3] as i32 - 128).abs() <= 1, "{p:?}");
    }
}

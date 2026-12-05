// Author  : Sean Ryan <seanmryan@gmail.com>
// Company : BagPipes

// Shared generator for the app icon: window/taskbar icon (src/main.rs), system tray icon
// (src/tray.rs) and the embedded .ico resource (build.rs, via `include!`: build scripts can't depend
// on the main crate, so this file stays free of egui/tray_icon/ico imports).
//
// AA pictogram (vault App-Icon-Standards.md § AA Pictogram Style): a monitor outline with a
// heartbeat line on its screen, drawn on a 256-unit reference canvas and 4x4 supersampled. Each
// sample takes the colour of the shape it falls in, and the samples are averaged.

const BG: [u8; 3] = [0x07, 0x07, 0x0B];
/// Neon pink, the app's registry colour: screen outline and stand.
const PINK: [u8; 3] = [0xFF, 0x14, 0x93];
/// 180° HSL complement of `PINK`: the heartbeat line and the top/right border.
const MINT: [u8; 3] = [0x14, 0xFF, 0x80];

/// The heartbeat line, in 256-unit coordinates.
const PULSE: [[f64; 2]; 7] = [
    [56.0, 112.0],
    [90.0, 112.0],
    [106.0, 80.0],
    [126.0, 146.0],
    [146.0, 94.0],
    [160.0, 112.0],
    [200.0, 112.0],
];

/// Signed distance to a rounded rectangle centred on (cx, cy): negative inside.
fn rounded_rect(x: f64, y: f64, cx: f64, cy: f64, half_w: f64, half_h: f64, r: f64) -> f64 {
    let qx = (x - cx).abs() - (half_w - r);
    let qy = (y - cy).abs() - (half_h - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Distance from (x, y) to the segment a-b.
fn segment(x: f64, y: f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    let (px, py, dx, dy) = (x - a[0], y - a[1], b[0] - a[0], b[1] - a[1]);
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - dx * t).hypot(py - dy * t)
}

/// The colour at one sample point, or `None` for background. `size` is the output frame, so the
/// heartbeat line thickens below 48 px, where the thin one turns to mud.
fn sample(x: f64, y: f64, size: usize) -> Option<[u8; 3]> {
    let half_stroke = if size >= 48 { 8.0 } else { 11.0 };
    if PULSE.windows(2).any(|w| segment(x, y, w[0], w[1]) <= half_stroke) {
        return Some(MINT);
    }
    let screen = rounded_rect(x, y, 128.0, 108.0, 94.0, 68.0, 20.0).abs() <= 9.0;
    let neck = rounded_rect(x, y, 128.0, 192.0, 10.0, 16.0, 3.0) <= 0.0;
    let base = rounded_rect(x, y, 128.0, 214.0, 48.0, 9.0, 9.0) <= 0.0;
    (screen || neck || base).then_some(PINK)
}

/// Draws the icon on a `size`x`size` RGBA canvas.
pub fn draw_icon_rgba(size: u32) -> Vec<u8> {
    const S: usize = 4;
    let size = size as usize;
    let scale = 256.0 / size as f64;
    let border = ((size as f64 / 16.0).round() as usize).max(1);
    let mut rgba = Vec::with_capacity(size * size * 4);
    for py in 0..size {
        for px in 0..size {
            let rgb = if py < border || px >= size - border {
                MINT
            } else {
                let mut acc = [0u32; 3];
                for sy in 0..S {
                    for sx in 0..S {
                        let x = (px as f64 + (sx as f64 + 0.5) / S as f64) * scale;
                        let y = (py as f64 + (sy as f64 + 0.5) / S as f64) * scale;
                        let c = sample(x, y, size).unwrap_or(BG);
                        for (a, v) in acc.iter_mut().zip(c) {
                            *a += u32::from(v);
                        }
                    }
                }
                acc.map(|a| ((a + (S * S / 2) as u32) / (S * S) as u32) as u8)
            };
            rgba.extend_from_slice(&rgb);
            rgba.push(0xFF);
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::{draw_icon_rgba, BG, MINT, PINK};

    fn hue(c: [u8; 3]) -> f64 {
        let [r, g, b] = c.map(|v| f64::from(v) / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let d = max - min;
        let h = if max == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        h * 60.0
    }

    /// App-Icon-Standards: the border is the 180° HSL rotation of the registry colour.
    #[test]
    fn the_border_is_the_complement_of_the_pink() {
        let diff = (hue(MINT) - hue(PINK)).rem_euclid(360.0);
        assert!((diff - 180.0).abs() < 1.0, "hue difference {diff}");
    }

    /// The border runs along the top and right only; the bottom-left corner is background.
    #[test]
    fn the_border_is_on_the_top_and_right_only() {
        for size in [16u32, 32, 256] {
            let px = draw_icon_rgba(size);
            let at = |x: u32, y: u32| {
                let i = ((y * size + x) * 4) as usize;
                [px[i], px[i + 1], px[i + 2]]
            };
            assert_eq!(px.len(), (size * size * 4) as usize);
            assert_eq!(at(0, 0), MINT, "{size}: top-left");
            assert_eq!(at(size - 1, size - 1), MINT, "{size}: bottom-right");
            assert_eq!(at(0, size - 1), BG, "{size}: bottom-left");
        }
    }
}

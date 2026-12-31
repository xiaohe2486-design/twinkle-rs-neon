//! Procedural 32×32 RGBA system tray icon generator for all `TrayIconStyle` presets.

use tauri::image::Image;
use twinkle_config::TrayIconStyle;

pub const ICON_SIZE: usize = 32;

/// Generates a Tauri `Image` for the chosen tray icon style and taskbar brightness.
pub fn render_tray_icon(style: TrayIconStyle, taskbar_is_light: bool) -> Image<'static> {
    let rgba = render_tray_icon_rgba(style, taskbar_is_light);
    Image::new_owned(rgba, ICON_SIZE as u32, ICON_SIZE as u32)
}

/// Renders raw premultiply-free RGBA8 bytes (`32 * 32 * 4`).
pub fn render_tray_icon_rgba(style: TrayIconStyle, taskbar_is_light: bool) -> Vec<u8> {
    let mut buf = vec![0u8; ICON_SIZE * ICON_SIZE * 4];
    let ink: (u8, u8, u8) = match style {
        TrayIconStyle::Default => (255, 236, 179),
        _ if taskbar_is_light => (28, 28, 28),
        _ => (255, 255, 255),
    };

    let c = (ICON_SIZE as f32 - 1.0) / 2.0;

    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let dist = (dx * dx + dy * dy).sqrt();

            let alpha = match style {
                TrayIconStyle::Default | TrayIconStyle::AdaptiveSun => {
                    let core = clamp01(6.9 - dist);
                    let rays = ray_alpha(dx, dy, 9.6, 13.8, 1.45, 8);
                    core.max(rays)
                }
                TrayIconStyle::Contrast => {
                    let outer_r = 12.6_f32;
                    let stroke = 2.0_f32;
                    let ring = clamp01(stroke * 0.5 + 0.65 - (dist - (outer_r - stroke * 0.5)).abs());
                    let inner_fill = clamp01(outer_r - stroke + 0.5 - dist);
                    let right_half = clamp01(dx + 0.5);
                    ring.max(inner_fill * right_half)
                }
                TrayIconStyle::Moon => {
                    let outer = clamp01(12.2 - dist);
                    let cdx = dx - 4.8;
                    let cdy = dy + 3.2;
                    let cutout = clamp01(9.8 - (cdx * cdx + cdy * cdy).sqrt());
                    (outer - cutout).max(0.0)
                }
                TrayIconStyle::Ring => {
                    let ring = clamp01(1.35 - (dist - 7.1).abs());
                    let rays = ray_alpha(dx, dy, 10.6, 14.0, 1.35, 8);
                    ring.max(rays)
                }
            };

            let idx = (y * ICON_SIZE + x) * 4;
            buf[idx] = ink.0;
            buf[idx + 1] = ink.1;
            buf[idx + 2] = ink.2;
            buf[idx + 3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }

    buf
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn ray_alpha(dx: f32, dy: f32, r_inner: f32, r_outer: f32, half_w: f32, count: usize) -> f32 {
    let mut best = 0.0_f32;
    for i in 0..count {
        let angle = (i as f32) * std::f32::consts::TAU / (count as f32);
        let ux = angle.cos();
        let uy = angle.sin();
        let proj = dx * ux + dy * uy;
        let perp = (-dx * uy + dy * ux).abs();
        if proj >= r_inner - 1.2 && proj <= r_outer + 1.2 {
            let clamped = proj.clamp(r_inner, r_outer);
            let cap_dist = ((proj - clamped).powi(2) + perp * perp).sqrt();
            let a = clamp01(half_w + 0.6 - cap_dist);
            if a > best {
                best = a;
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_tray_icon_styles_render_expected_size_and_polarity() {
        for style in [
            TrayIconStyle::Default,
            TrayIconStyle::AdaptiveSun,
            TrayIconStyle::Contrast,
            TrayIconStyle::Moon,
            TrayIconStyle::Ring,
        ] {
            let dark_rgba = render_tray_icon_rgba(style, false);
            let light_rgba = render_tray_icon_rgba(style, true);
            assert_eq!(dark_rgba.len(), ICON_SIZE * ICON_SIZE * 4);
            assert_eq!(light_rgba.len(), ICON_SIZE * ICON_SIZE * 4);
            assert!(dark_rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 200));
            if style != TrayIconStyle::Default {
                assert_ne!(dark_rgba, light_rgba);
            }
        }
    }
}

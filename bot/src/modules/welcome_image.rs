//! Génération de l'image de bienvenue (PNG 1024x360) : fond personnalisable, avatar circulaire, textes.

use ab_glyph::{FontArc, PxScale};
use image::{imageops, DynamicImage, ImageFormat, Rgba, RgbaImage};
use imageproc::drawing::{draw_filled_circle_mut, draw_text_mut, text_size};
use nexus_core::{parse_color, WelcomeImageConfig};
use std::io::Cursor;
use std::sync::OnceLock;

use crate::template::{render, Vars};

const W: u32 = 1024;
const H: u32 = 360;

static FONT: OnceLock<Option<FontArc>> = OnceLock::new();

/// Police : WELCOME_FONT_PATH, sinon police système courante.
fn font(custom: Option<&str>) -> Option<FontArc> {
    FONT.get_or_init(|| {
        let mut candidates: Vec<String> = custom.map(|c| vec![c.to_string()]).unwrap_or_default();
        candidates.extend(
            [
                "config/fonts/welcome.ttf",
                "C:\\Windows\\Fonts\\segoeuib.ttf",
                "C:\\Windows\\Fonts\\arialbd.ttf",
                "C:\\Windows\\Fonts\\arial.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
                "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
                "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
                "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            ]
            .map(String::from),
        );
        for p in candidates {
            if let Ok(bytes) = std::fs::read(&p) {
                if let Ok(f) = FontArc::try_from_vec(bytes) {
                    tracing::info!("police de l'image de bienvenue : {p}");
                    return Some(f);
                }
            }
        }
        tracing::warn!("aucune police trouvée pour l'image de bienvenue (définissez WELCOME_FONT_PATH)");
        None
    })
    .clone()
}

fn rgba(hex: &str, alpha: u8) -> Rgba<u8> {
    let c = parse_color(hex);
    Rgba([(c >> 16) as u8, (c >> 8) as u8, c as u8, alpha])
}

async fn download(client: &reqwest::Client, url: &str) -> Option<DynamicImage> {
    if !url.starts_with("https://") {
        return None;
    }
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().await.ok()?;
    if bytes.len() > 8 * 1024 * 1024 {
        return None;
    }
    image::load_from_memory(&bytes).ok()
}

pub async fn generate(
    client: &reqwest::Client,
    cfg: &WelcomeImageConfig,
    vars: &Vars,
    avatar_url: &str,
    font_path: Option<&str>,
) -> anyhow::Result<Vec<u8>> {
    let background = if cfg.background_url.is_empty() { None } else { download(client, &cfg.background_url).await };
    let avatar = download(client, avatar_url).await;
    let title = render(&cfg.title, vars);
    let subtitle = render(&cfg.subtitle, vars);
    let bg_color = cfg.background_color.clone();
    let accent = cfg.accent_color.clone();
    let font = font(font_path);
    tokio::task::spawn_blocking(move || compose(background, avatar, &title, &subtitle, &bg_color, &accent, font)).await?
}

fn compose(
    background: Option<DynamicImage>,
    avatar: Option<DynamicImage>,
    title: &str,
    subtitle: &str,
    bg_color: &str,
    accent: &str,
    font: Option<FontArc>,
) -> anyhow::Result<Vec<u8>> {
    let base = rgba(bg_color, 255);
    let acc = rgba(accent, 255);
    let mut img = RgbaImage::from_pixel(W, H, base);

    if let Some(bg) = background {
        let bg = bg.resize_to_fill(W, H, imageops::FilterType::Triangle).to_rgba8();
        img = bg;
        // Voile sombre pour la lisibilité.
        for p in img.pixels_mut() {
            p.0 = [(p.0[0] as u16 * 45 / 100) as u8, (p.0[1] as u16 * 45 / 100) as u8, (p.0[2] as u16 * 45 / 100) as u8, 255];
        }
    } else {
        // Dégradé diagonal fond -> accent.
        for (x, y, p) in img.enumerate_pixels_mut() {
            let t = ((x as f32 / W as f32) * 0.7 + (y as f32 / H as f32) * 0.3) * 0.45;
            for i in 0..3 {
                p.0[i] = (base.0[i] as f32 * (1.0 - t) + acc.0[i] as f32 * t) as u8;
            }
        }
    }

    // Bandeau lumineux en bas.
    for x in 0..W {
        for y in (H - 6)..H {
            img.put_pixel(x, y, acc);
        }
    }

    // Avatar circulaire avec anneau d'accent.
    let size = 220u32;
    let (cx, cy) = (60 + size / 2, H / 2);
    draw_filled_circle_mut(&mut img, (cx as i32, cy as i32), (size / 2 + 8) as i32, acc);
    if let Some(av) = avatar {
        let av = av.resize_to_fill(size, size, imageops::FilterType::Lanczos3).to_rgba8();
        let r = size as f32 / 2.0;
        for (x, y, p) in av.enumerate_pixels() {
            let dx = x as f32 - r + 0.5;
            let dy = y as f32 - r + 0.5;
            if dx * dx + dy * dy <= r * r {
                img.put_pixel(cx - size / 2 + x, cy - size / 2 + y, Rgba([p.0[0], p.0[1], p.0[2], 255]));
            }
        }
    } else {
        draw_filled_circle_mut(&mut img, (cx as i32, cy as i32), (size / 2) as i32, base);
    }

    if let Some(font) = font {
        let text_x = (cx + size / 2 + 50) as i32;
        let max_w = W as i32 - text_x - 40;
        let title_scale = fit_scale(&font, title, 64.0, max_w);
        let sub_scale = fit_scale(&font, subtitle, 36.0, max_w);
        draw_text_mut(&mut img, Rgba([255, 255, 255, 255]), text_x, 115, title_scale, &font, title);
        draw_text_mut(&mut img, Rgba([200, 200, 230, 255]), text_x, 205, sub_scale, &font, subtitle);
    }

    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img).write_to(&mut out, ImageFormat::Png)?;
    Ok(out.into_inner())
}

/// Réduit la taille de police pour que le texte tienne dans la largeur disponible.
fn fit_scale(font: &FontArc, text: &str, start: f32, max_w: i32) -> PxScale {
    let mut s = start;
    while s > 14.0 {
        let (w, _) = text_size(PxScale::from(s), font, text);
        if (w as i32) <= max_w {
            break;
        }
        s -= 2.0;
    }
    PxScale::from(s)
}

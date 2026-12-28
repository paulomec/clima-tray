use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Layout do ícone na bandeja do sistema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum IconLayout {
    /// Ícone da condição e temperatura lado a lado (canvas 64×32 ou 32×32).
    #[default]
    SideBySide,
    /// Mini-ícone no topo e temperatura grande embaixo (canvas quadrado 32×32).
    Stacked,
}

impl IconLayout {
    pub fn toggle(self) -> Self {
        match self {
            IconLayout::SideBySide => IconLayout::Stacked,
            IconLayout::Stacked => IconLayout::SideBySide,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            IconLayout::SideBySide => "lado a lado",
            IconLayout::Stacked => "empilhado",
        }
    }
}

/// Tema efetivo da barra de tarefas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedTheme {
    /// Barra escura → texto claro.
    Dark,
    /// Barra clara → texto escuro.
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// Imagem RGBA em memória pronta para `tray_icon::Icon::from_rgba`.
#[derive(Debug, Clone)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

const FONT_INTER_MEDIUM: &[u8] = include_bytes!("../../assets/Inter-Medium.ttf");

const ICON_CLEAR_DAY: &[u8] = include_bytes!("../../assets/icons/clear_day.png");
const ICON_CLEAR_NIGHT: &[u8] = include_bytes!("../../assets/icons/clear_night.png");
const ICON_PARTLY_CLOUDY_DAY: &[u8] = include_bytes!("../../assets/icons/partly_cloudy_day.png");
const ICON_CLOUDY: &[u8] = include_bytes!("../../assets/icons/cloudy.png");
const ICON_FOG: &[u8] = include_bytes!("../../assets/icons/fog.png");
const ICON_DRIZZLE: &[u8] = include_bytes!("../../assets/icons/drizzle.png");
const ICON_RAIN: &[u8] = include_bytes!("../../assets/icons/rain.png");
const ICON_SNOW: &[u8] = include_bytes!("../../assets/icons/snow.png");
const ICON_STORM: &[u8] = include_bytes!("../../assets/icons/storm.png");

/// Desenha o ícone oficial Fluent UI 3D (MIT) redimensionado com amostragem bilinear.
fn draw_embedded_icon(img: &mut RgbaImage, glyph: WeatherGlyph, cx: f32, cy: f32, size: f32) -> bool {
    let bytes = match glyph {
        WeatherGlyph::ClearDay => ICON_CLEAR_DAY,
        WeatherGlyph::ClearNight => ICON_CLEAR_NIGHT,
        WeatherGlyph::PartlyCloudyDay => ICON_PARTLY_CLOUDY_DAY,
        WeatherGlyph::PartlyCloudyNight => ICON_CLOUDY,
        WeatherGlyph::Cloudy => ICON_CLOUDY,
        WeatherGlyph::Fog => ICON_FOG,
        WeatherGlyph::Drizzle => ICON_DRIZZLE,
        WeatherGlyph::Rain => ICON_RAIN,
        WeatherGlyph::Snow => ICON_SNOW,
        WeatherGlyph::Storm => ICON_STORM,
    };

    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let Ok(mut reader) = decoder.read_info() else {
        return false;
    };
    let mut buf = vec![0u8; reader.output_buffer_size().unwrap_or(64 * 64 * 4)];
    let Ok(info) = reader.next_frame(&mut buf) else {
        return false;
    };
    let src_w = info.width;
    let src_h = info.height;
    let src = &buf[..info.buffer_size()];
    let bpp = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        _ => return false,
    };

    let half = size * 0.5;
    let dst_x0 = (cx - half).floor() as i32;
    let dst_y0 = (cy - half).floor() as i32;
    let dst_x1 = (cx + half).ceil() as i32;
    let dst_y1 = (cy + half).ceil() as i32;

    for dy in dst_y0..dst_y1 {
        for dx in dst_x0..dst_x1 {
            let u = ((dx as f32 + 0.5) - (cx - half)) / size;
            let v = ((dy as f32 + 0.5) - (cy - half)) / size;
            if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                continue;
            }
            let sx = u * (src_w as f32 - 1.0);
            let sy = v * (src_h as f32 - 1.0);
            let x0 = sx.floor() as u32;
            let y0 = sy.floor() as u32;
            let x1 = (x0 + 1).min(src_w - 1);
            let y1 = (y0 + 1).min(src_h - 1);
            let fx = sx - x0 as f32;
            let fy = sy - y0 as f32;

            let sample = |x: u32, y: u32| -> [f32; 4] {
                let i = ((y * src_w + x) as usize) * bpp;
                let a = if bpp == 4 { f32::from(src[i + 3]) } else { 255.0 };
                [f32::from(src[i]), f32::from(src[i + 1]), f32::from(src[i + 2]), a]
            };

            let p00 = sample(x0, y0);
            let p10 = sample(x1, y0);
            let p01 = sample(x0, y1);
            let p11 = sample(x1, y1);

            // Interpolação bilinear pré-multiplicada para bordas suaves sem franja escura.
            let mut pr = 0.0;
            let mut pg = 0.0;
            let mut pb = 0.0;
            let mut pa = 0.0;
            for (p, w) in [
                (p00, (1.0 - fx) * (1.0 - fy)),
                (p10, fx * (1.0 - fy)),
                (p01, (1.0 - fx) * fy),
                (p11, fx * fy),
            ] {
                let a = p[3] / 255.0;
                pr += p[0] * a * w;
                pg += p[1] * a * w;
                pb += p[2] * a * w;
                pa += a * w;
            }
            if pa > 0.002 {
                let r = (pr / pa).round().clamp(0.0, 255.0) as u8;
                let g = (pg / pa).round().clamp(0.0, 255.0) as u8;
                let b = (pb / pa).round().clamp(0.0, 255.0) as u8;
                img.blend_pixel(dx, dy, Color::rgba(r, g, b, 255), pa);
            }
        }
    }

    true
}

impl RgbaImage {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; (width * height * 4) as usize],
        }
    }

    /// Mistura um pixel usando alpha-blending (`src-over`).
    fn blend_pixel(&mut self, x: i32, y: i32, color: Color, coverage: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let cov = coverage.clamp(0.0, 1.0);
        let src_a = (f32::from(color.a) / 255.0) * cov;
        if src_a <= 0.001 {
            return;
        }

        let idx = ((y as u32 * self.width + x as u32) * 4) as usize;
        let dst_r = f32::from(self.pixels[idx]) / 255.0;
        let dst_g = f32::from(self.pixels[idx + 1]) / 255.0;
        let dst_b = f32::from(self.pixels[idx + 2]) / 255.0;
        let dst_a = f32::from(self.pixels[idx + 3]) / 255.0;

        let out_a = src_a + dst_a * (1.0 - src_a);
        if out_a <= 0.0001 {
            return;
        }

        let src_r = f32::from(color.r) / 255.0;
        let src_g = f32::from(color.g) / 255.0;
        let src_b = f32::from(color.b) / 255.0;

        let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
        let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
        let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;

        self.pixels[idx] = (out_r * 255.0).round().clamp(0.0, 255.0) as u8;
        self.pixels[idx + 1] = (out_g * 255.0).round().clamp(0.0, 255.0) as u8;
        self.pixels[idx + 2] = (out_b * 255.0).round().clamp(0.0, 255.0) as u8;
        self.pixels[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, color: Color) {
        let min_x = (cx - radius - 1.5).floor() as i32;
        let max_x = (cx + radius + 1.5).ceil() as i32;
        let min_y = (cy - radius - 1.5).floor() as i32;
        let max_y = (cy + radius + 1.5).ceil() as i32;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = (radius + 0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_pixel(x, y, color, cov);
                }
            }
        }
    }

    fn fill_segment(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, thickness: f32, color: Color) {
        let half = thickness * 0.5;
        let min_x = (x1.min(x2) - half - 1.5).floor() as i32;
        let max_x = (x1.max(x2) + half + 1.5).ceil() as i32;
        let min_y = (y1.min(y2) - half - 1.5).floor() as i32;
        let max_y = (y1.max(y2) + half + 1.5).ceil() as i32;

        let vx = x2 - x1;
        let vy = y2 - y1;
        let len_sq = vx * vx + vy * vy;

        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let t = if len_sq > 0.0001 {
                    (((px - x1) * vx + (py - y1) * vy) / len_sq).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let dx = px - (x1 + t * vx);
                let dy = py - (y1 + t * vy);
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = (half + 0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_pixel(x, y, color, cov);
                }
            }
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        for py in y..(y + h) {
            for px in x..(x + w) {
                self.blend_pixel(px, py, color, 1.0);
            }
        }
    }

    /// Retângulo com cantos arredondados anti-aliased via SDF.
    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        let r = radius.min(w * 0.5).min(h * 0.5);
        let min_x = (x - 1.0).floor() as i32;
        let max_x = (x + w + 1.0).ceil() as i32;
        let min_y = (y - 1.0).floor() as i32;
        let max_y = (y + h + 1.0).ceil() as i32;

        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hw = w * 0.5 - r;
        let hh = h * 0.5 - r;

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let dx = (px as f32 + 0.5 - cx).abs() - hw;
                let dy = (py as f32 + 0.5 - cy).abs() - hh;
                let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - r;
                let cov = (0.5 - dist).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_pixel(px, py, color, cov);
                }
            }
        }
    }

    /// Contorno fino de retângulo arredondado (1 px).
    pub fn stroke_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        let r = radius.min(w * 0.5).min(h * 0.5);
        let min_x = (x - 1.0).floor() as i32;
        let max_x = (x + w + 1.0).ceil() as i32;
        let min_y = (y - 1.0).floor() as i32;
        let max_y = (y + h + 1.0).ceil() as i32;

        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hw = w * 0.5 - r;
        let hh = h * 0.5 - r;

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let dx = (px as f32 + 0.5 - cx).abs() - hw;
                let dy = (py as f32 + 0.5 - cy).abs() - hh;
                let dist = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - r;
                let edge = (1.0 - dist.abs()).clamp(0.0, 1.0);
                if edge > 0.0 {
                    self.blend_pixel(px, py, color, edge);
                }
            }
        }
    }

    /// Desenha o ícone climático (Fluent UI 3D embutido, com fallback vetorial).
    pub fn draw_weather_icon(&mut self, wmo_code: u8, is_day: bool, cx: f32, cy: f32, scale: f32, theme: ResolvedTheme) {
        let glyph = glyph_for(wmo_code, is_day);
        if !draw_embedded_icon(self, glyph, cx, cy, scale * 2.05) {
            draw_weather_glyph(self, glyph, cx, cy, scale, theme);
        }
    }

    /// Mede a largura horizontal aproximada do texto em `Inter Medium` usando `ab_glyph`.
    pub fn measure_text_px(text: &str, px_size: f32) -> f32 {
        use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
        let Ok(font) = FontRef::try_from_slice(FONT_INTER_MEDIUM) else {
            return (text.chars().count() as f32) * px_size * 0.58;
        };
        let scaled = font.as_scaled(PxScale::from(px_size));
        let mut width = 0.0f32;
        let mut prev: Option<ab_glyph::GlyphId> = None;
        for ch in text.chars() {
            let id = scaled.glyph_id(ch);
            if let Some(p) = prev {
                width += scaled.kern(p, id);
            }
            width += scaled.h_advance(id);
            prev = Some(id);
        }
        width
    }

    /// Renderiza texto nítido com `Inter Medium` (anti-aliasing suave sem franja RGB).
    pub fn draw_text_px(&mut self, text: &str, start_x: f32, center_y: f32, px_size: f32, color: Color) {
        use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
        let Ok(font) = FontRef::try_from_slice(FONT_INTER_MEDIUM) else {
            return;
        };
        let scaled = font.as_scaled(PxScale::from(px_size));

        // Centraliza verticalmente pela altura real dos glifos (cap height visual).
        let ref_glyph = scaled.glyph_id('0').with_scale_and_position(PxScale::from(px_size), point(0.0, 0.0));
        let baseline_y = if let Some(og) = font.outline_glyph(ref_glyph) {
            let bb = og.px_bounds();
            let mid = (bb.min.y + bb.max.y) * 0.5;
            center_y - mid
        } else {
            center_y + (scaled.ascent() + scaled.descent()) * 0.5
        };

        let mut cursor_x = start_x;
        let mut prev: Option<ab_glyph::GlyphId> = None;
        for ch in text.chars() {
            let id = scaled.glyph_id(ch);
            if let Some(p) = prev {
                cursor_x += scaled.kern(p, id);
            }
            let glyph = id.with_scale_and_position(PxScale::from(px_size), point(cursor_x, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    let x = bounds.min.x as i32 + gx as i32;
                    let y = bounds.min.y as i32 + gy as i32;
                    self.blend_pixel(x, y, color, cov);
                });
            }
            cursor_x += scaled.h_advance(id);
            prev = Some(id);
        }
    }

    /// Salva preview em formato BMP 32-bit BGRA (zero dependências externas).
    pub fn save_bmp(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Falha ao criar pasta: {e}"))?;
        }

        let w = self.width;
        let h = self.height;
        let pixel_bytes = w * h * 4;
        let file_size = 54 + pixel_bytes;

        let mut buf = Vec::with_capacity(file_size as usize);
        // Header BMP
        buf.extend_from_slice(b"BM");
        buf.extend_from_slice(&file_size.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&54u32.to_le_bytes());
        // DIB Header (BITMAPINFOHEADER)
        buf.extend_from_slice(&40u32.to_le_bytes());
        buf.extend_from_slice(&(w as i32).to_le_bytes());
        buf.extend_from_slice(&(-(h as i32)).to_le_bytes()); // top-down
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&32u16.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&pixel_bytes.to_le_bytes());
        buf.extend_from_slice(&2835u32.to_le_bytes());
        buf.extend_from_slice(&2835u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());
        buf.extend_from_slice(&0u32.to_le_bytes());

        for chunk in self.pixels.chunks_exact(4) {
            // RGBA -> BGRA
            buf.push(chunk[2]);
            buf.push(chunk[1]);
            buf.push(chunk[0]);
            buf.push(chunk[3]);
        }

        fs::write(path, buf).map_err(|e| format!("Falha ao salvar {}: {e}", path.display()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WeatherGlyph {
    ClearDay,
    ClearNight,
    PartlyCloudyDay,
    PartlyCloudyNight,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Storm,
}

fn glyph_for(wmo_code: u8, is_day: bool) -> WeatherGlyph {
    match wmo_code {
        0 => {
            if is_day {
                WeatherGlyph::ClearDay
            } else {
                WeatherGlyph::ClearNight
            }
        }
        1 | 2 => {
            if is_day {
                WeatherGlyph::PartlyCloudyDay
            } else {
                WeatherGlyph::PartlyCloudyNight
            }
        }
        3 => WeatherGlyph::Cloudy,
        45 | 48 => WeatherGlyph::Fog,
        51..=57 => WeatherGlyph::Drizzle,
        61..=67 | 80..=82 => WeatherGlyph::Rain,
        71..=77 | 85..=86 => WeatherGlyph::Snow,
        95..=99 => WeatherGlyph::Storm,
        _ => WeatherGlyph::PartlyCloudyDay,
    }
}

/// Renderiza o ícone dinâmico da bandeja (ícone climático + temperatura atual).
pub fn render_tray_icon(
    temperature: f64,
    wmo_code: u8,
    is_day: bool,
    theme: ResolvedTheme,
    layout: IconLayout,
) -> RgbaImage {
    let temp_int = temperature.round() as i32;
    let temp_text = format!("{temp_int}°");
    let glyph = glyph_for(wmo_code, is_day);

    let (fg, shadow) = match theme {
        ResolvedTheme::Dark => (Color::rgba(255, 255, 255, 255), Color::rgba(0, 0, 0, 170)),
        ResolvedTheme::Light => (Color::rgba(24, 24, 28, 255), Color::rgba(255, 255, 255, 190)),
    };

    match layout {
        IconLayout::SideBySide => {
            // Canvas 64×32 para preservar proporção do texto ao lado do ícone.
            // Obs.: Win10 pode comprimir para quadrado; validar visualmente com --layout stacked.
            let mut img = RgbaImage::new(64, 32);
            draw_weather_glyph(&mut img, glyph, 12.5, 16.0, 10.5, theme);
            let scale = if temp_text.chars().count() <= 3 { 3 } else { 2 };
            let spacing = if scale == 3 { 2 } else { 1 };
            draw_text_centered(&mut img, &temp_text, 44, 16, scale, spacing, fg, shadow);
            img
        }
        IconLayout::Stacked => {
            // Canvas quadrado 32×32: mini-ícone no topo + dígitos grandes na base.
            let mut img = RgbaImage::new(32, 32);
            draw_weather_glyph(&mut img, glyph, 16.0, 8.0, 6.8, theme);
            let digits_only = format!("{temp_int}");
            let len = digits_only.chars().count();
            let scale = 2;
            let spacing = if len >= 3 { 1 } else { 2 };
            let center_x = if len >= 3 { 15 } else { 14 };
            draw_text_centered(&mut img, &digits_only, center_x, 23, scale, spacing, fg, shadow);
            // Ponto de grau compacto no canto superior direito do número.
            let deg_x = if len >= 3 { 29 } else { 26 };
            img.fill_rect(deg_x, 16, 3, 3, fg);
            img
        }
    }
}

fn draw_weather_glyph(
    img: &mut RgbaImage,
    glyph: WeatherGlyph,
    cx: f32,
    cy: f32,
    scale: f32,
    theme: ResolvedTheme,
) {
    let sun_color = Color::rgba(255, 194, 48, 255);
    let moon_color = match theme {
        ResolvedTheme::Dark => Color::rgba(220, 232, 255, 255),
        ResolvedTheme::Light => Color::rgba(82, 108, 165, 255),
    };
    let cloud_color = match theme {
        ResolvedTheme::Dark => Color::rgba(232, 238, 245, 255),
        ResolvedTheme::Light => Color::rgba(98, 114, 134, 255),
    };
    let rain_color = Color::rgba(72, 172, 255, 255);
    let snow_color = match theme {
        ResolvedTheme::Dark => Color::rgba(205, 235, 255, 255),
        ResolvedTheme::Light => Color::rgba(70, 145, 220, 255),
    };
    let bolt_color = Color::rgba(255, 210, 48, 255);

    match glyph {
        WeatherGlyph::ClearDay => draw_sun(img, cx, cy, scale, sun_color),
        WeatherGlyph::ClearNight => draw_moon(img, cx, cy, scale, moon_color),
        WeatherGlyph::PartlyCloudyDay => {
            draw_sun(img, cx + scale * 0.25, cy - scale * 0.22, scale * 0.62, sun_color);
            draw_cloud(img, cx - scale * 0.08, cy + scale * 0.2, scale * 0.78, cloud_color);
        }
        WeatherGlyph::PartlyCloudyNight => {
            draw_moon(img, cx + scale * 0.25, cy - scale * 0.22, scale * 0.56, moon_color);
            draw_cloud(img, cx - scale * 0.08, cy + scale * 0.2, scale * 0.78, cloud_color);
        }
        WeatherGlyph::Cloudy => draw_cloud(img, cx, cy + scale * 0.05, scale * 0.92, cloud_color),
        WeatherGlyph::Fog => {
            draw_cloud(img, cx, cy - scale * 0.14, scale * 0.76, cloud_color);
            let y1 = cy + scale * 0.42;
            let y2 = cy + scale * 0.72;
            let t = (scale * 0.16).max(1.2);
            img.fill_segment(cx - scale * 0.6, y1, cx + scale * 0.6, y1, t, cloud_color);
            img.fill_segment(cx - scale * 0.42, y2, cx + scale * 0.48, y2, t, cloud_color);
        }
        WeatherGlyph::Drizzle => {
            draw_cloud(img, cx, cy - scale * 0.16, scale * 0.78, cloud_color);
            for dx in [-0.36f32, 0.0, 0.36] {
                img.fill_circle(cx + dx * scale, cy + scale * 0.56, (scale * 0.11).max(0.9), rain_color);
            }
        }
        WeatherGlyph::Rain => {
            draw_cloud(img, cx, cy - scale * 0.18, scale * 0.78, cloud_color);
            let t = (scale * 0.15).max(1.1);
            for dx in [-0.36f32, 0.0, 0.36] {
                let x = cx + dx * scale;
                img.fill_segment(x, cy + scale * 0.36, x - scale * 0.16, cy + scale * 0.78, t, rain_color);
            }
        }
        WeatherGlyph::Snow => {
            draw_cloud(img, cx, cy - scale * 0.18, scale * 0.78, cloud_color);
            for (dx, dy) in [(-0.34f32, 0.48f32), (0.0, 0.68), (0.34, 0.48)] {
                img.fill_circle(cx + dx * scale, cy + dy * scale, (scale * 0.14).max(1.0), snow_color);
            }
        }
        WeatherGlyph::Storm => {
            draw_cloud(img, cx, cy - scale * 0.18, scale * 0.78, cloud_color);
            let t = (scale * 0.18).max(1.3);
            img.fill_segment(cx + scale * 0.06, cy + scale * 0.22, cx - scale * 0.14, cy + scale * 0.55, t, bolt_color);
            img.fill_segment(cx - scale * 0.14, cy + scale * 0.55, cx + scale * 0.12, cy + scale * 0.55, t, bolt_color);
            img.fill_segment(cx + scale * 0.12, cy + scale * 0.55, cx - scale * 0.1, cy + scale * 0.9, t, bolt_color);
        }
    }
}

fn draw_sun(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, color: Color) {
    img.fill_circle(cx, cy, r * 0.52, color);
    let ray_inner = r * 0.72;
    let ray_outer = r * 0.98;
    let thickness = (r * 0.18).max(1.2);
    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
        let (s, c) = angle.sin_cos();
        img.fill_segment(
            cx + c * ray_inner,
            cy + s * ray_inner,
            cx + c * ray_outer,
            cy + s * ray_outer,
            thickness,
            color,
        );
    }
}

fn draw_moon(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, color: Color) {
    // Crescente simples via subtração de alpha em canvas temporário.
    let size = (r * 2.6).ceil() as u32;
    let half = size as f32 * 0.5;
    let min_x = (cx - half).floor() as i32;
    let max_x = (cx + half).ceil() as i32;
    let min_y = (cy - half).floor() as i32;
    let max_y = (cy + half).ceil() as i32;

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let d1 = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let d2 = ((px - (cx + r * 0.36)).powi(2) + (py - (cy - r * 0.22)).powi(2)).sqrt();
            let outer = (r * 0.76 + 0.5 - d1).clamp(0.0, 1.0);
            let cutout = (r * 0.64 + 0.5 - d2).clamp(0.0, 1.0);
            let cov = outer * (1.0 - cutout);
            if cov > 0.0 {
                img.blend_pixel(x, y, color, cov);
            }
        }
    }
}

fn draw_cloud(img: &mut RgbaImage, cx: f32, cy: f32, r: f32, color: Color) {
    img.fill_circle(cx - r * 0.36, cy + r * 0.14, r * 0.36, color);
    img.fill_circle(cx + r * 0.36, cy + r * 0.16, r * 0.32, color);
    img.fill_circle(cx - r * 0.05, cy - r * 0.12, r * 0.44, color);
    img.fill_segment(
        cx - r * 0.38,
        cy + r * 0.28,
        cx + r * 0.38,
        cy + r * 0.28,
        r * 0.42,
        color,
    );
}

/// Fonte bitmap bold compacta (largura 4..5, altura 7) para alta legibilidade em 16×16..32×32.
fn glyph_rows(ch: char) -> (&'static [&'static str], i32) {
    match ch {
        '0' => (&["01110", "11011", "11011", "11011", "11011", "11011", "01110"], 5),
        '1' => (&["00110", "01110", "00110", "00110", "00110", "00110", "01111"], 5),
        '2' => (&["01110", "11011", "00011", "00110", "01100", "11000", "11111"], 5),
        '3' => (&["11110", "00011", "00011", "01110", "00011", "00011", "11110"], 5),
        '4' => (&["00110", "01110", "11010", "11010", "11111", "00010", "00010"], 5),
        '5' => (&["11111", "11000", "11110", "00011", "00011", "11011", "01110"], 5),
        '6' => (&["01110", "11000", "11110", "11011", "11011", "11011", "01110"], 5),
        '7' => (&["11111", "00011", "00110", "00110", "01100", "01100", "01100"], 5),
        '8' => (&["01110", "11011", "11011", "01110", "11011", "11011", "01110"], 5),
        '9' => (&["01110", "11011", "11011", "01111", "00011", "00110", "11100"], 5),
        '-' => (&["000", "000", "000", "111", "000", "000", "000"], 3),
        '°' => (&["11", "11", "00", "00", "00", "00", "00"], 2),
        _ => (&["000", "000", "000", "000", "000", "000", "000"], 3),
    }
}

fn draw_text_centered(
    img: &mut RgbaImage,
    text: &str,
    center_x: i32,
    center_y: i32,
    scale: i32,
    spacing: i32,
    fg: Color,
    shadow: Color,
) {
    let total_w: i32 = text
        .chars()
        .map(|c| glyph_rows(c).1 * scale)
        .sum::<i32>()
        + spacing * (text.chars().count().saturating_sub(1) as i32);
    let total_h = 7 * scale;

    let start_x = center_x - total_w / 2;
    let start_y = center_y - total_h / 2;

    // Sombra sutil para garantir contraste sobre qualquer cor de barra.
    let mut cursor_x = start_x;
    for ch in text.chars() {
        let (rows, w) = glyph_rows(ch);
        for (ry, row) in rows.iter().enumerate() {
            for (rx, bit) in row.bytes().enumerate() {
                if bit == b'1' {
                    img.fill_rect(
                        cursor_x + (rx as i32) * scale + 1,
                        start_y + (ry as i32) * scale + 1,
                        scale,
                        scale,
                        shadow,
                    );
                }
            }
        }
        cursor_x += w * scale + spacing;
    }

    // Texto principal.
    let mut cursor_x = start_x;
    for ch in text.chars() {
        let (rows, w) = glyph_rows(ch);
        for (ry, row) in rows.iter().enumerate() {
            for (rx, bit) in row.bytes().enumerate() {
                if bit == b'1' {
                    img.fill_rect(
                        cursor_x + (rx as i32) * scale,
                        start_y + (ry as i32) * scale,
                        scale,
                        scale,
                        fg,
                    );
                }
            }
        }
        cursor_x += w * scale + spacing;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_expected_dimensions_and_non_empty_pixels() {
        let side = render_tray_icon(32.6, 0, true, ResolvedTheme::Dark, IconLayout::SideBySide);
        assert_eq!(side.width, 64);
        assert_eq!(side.height, 32);
        assert!(side.pixels.chunks_exact(4).any(|px| px[3] > 0));

        let stacked = render_tray_icon(24.0, 61, true, ResolvedTheme::Light, IconLayout::Stacked);
        assert_eq!(stacked.width, 32);
        assert_eq!(stacked.height, 32);
        assert!(stacked.pixels.chunks_exact(4).any(|px| px[3] > 0));
    }
}

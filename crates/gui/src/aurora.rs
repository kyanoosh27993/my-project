//! پس‌زمینهٔ شیشه: بوم مات + لکه‌های آورورا با حرکت بسیار کند (۴۰–۶۰ ثانیه‌ای).
//!
//! شیشهٔ واقعی (بلور پشت پنجره) در egui شدنی نیست؛ شبیه‌سازی: بومِ خودِ برنامه
//! دیده می‌شود و پنل‌های نیمه‌شفاف روی آن می‌نشینند — همان کاری که Rustyfiles می‌کند.
//! اسپرایت شعاعی ۶۴×۶۴ یک‌بار پخته می‌شود و هر فریم فقط ۳ کواد کشیده می‌شود.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, ColorImage, Rect, TextureHandle, TextureOptions, Vec2};

use crate::theme::Tokens;

/// حالت حرکت
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// کامل: لکه‌ها آرام حرکت می‌کنند
    Full,
    /// کاهش‌یافته: لکه‌ها ثابت‌اند (تنظیم «کاهش حرکت» یا صرفه‌جویی باتری)
    Reduced,
}

pub struct Background {
    sprite: Option<TextureHandle>,
    started: Instant,
    /// آخرین لحظهٔ تعامل (برای توقف رپینت در موبایل)
    pub last_interaction: Instant,
    pub motion: Motion,
}

impl Default for Background {
    fn default() -> Self {
        Background {
            sprite: None,
            started: Instant::now(),
            last_interaction: Instant::now(),
            motion: Motion::Full,
        }
    }
}

/// اسپرایت شعاعی نرم: سفید با آلفای (1 − r)²
fn make_sprite() -> ColorImage {
    const N: usize = 64;
    let mut pixels = Vec::with_capacity(N * N);
    for y in 0..N {
        for x in 0..N {
            let dx = (x as f32 + 0.5) / N as f32 - 0.5;
            let dy = (y as f32 + 0.5) / N as f32 - 0.5;
            let r = (dx * dx + dy * dy).sqrt() * 2.0; // 0 مرکز، 1 گوشه
            let a = (1.0 - r.min(1.0)).powi(2);
            pixels.push(Color32::from_white_alpha((a * 255.0) as u8));
        }
    }
    ColorImage::new([N, N], pixels)
}

impl Background {
    /// زمانِ حرکت (ثانیه)
    fn t(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    /// ترسیم پس‌زمینه در کل مستطیل
    pub fn paint(&mut self, ctx: &egui::Context, t: Tokens, rect: Rect) {
        let sprite = self
            .sprite
            .get_or_insert_with(|| {
                ctx.load_texture("mghb-aurora", make_sprite(), TextureOptions::LINEAR)
            })
            .clone();

        let painter = ctx
            .layer_painter(egui::LayerId::background())
            .with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, t.canvas);
        let time = self.t();
        let (w, h) = (rect.width(), rect.height());
        let uv = egui::Rect::from_min_max(egui::Pos2::new(0.0, 0.0), egui::Pos2::new(1.0, 1.0));
        // حرکت لیساژو با دامنهٔ ۶٪ عرض/ارتفاع و دورهٔ ۴۷ و ۵۹ ثانیه
        let (a, b) = match self.motion {
            Motion::Full => (time, time * 0.79),
            Motion::Reduced => (20.0, 15.0),
        };
        let blob = |cx: f32, cy: f32, sx: f32, sy: f32, tint: Color32| {
            let c = egui::Pos2::new(rect.left() + cx * w, rect.top() + cy * h);
            painter.image(
                sprite.id(),
                Rect::from_center_size(c, Vec2::new(sx * w, sy * h)),
                uv,
                tint,
            );
        };
        // لکهٔ بنفش: بالا-راست (در RTL جایی که چشم شروع می‌کند)
        blob(
            0.80 + 0.06 * (a / 47.0 * std::f32::consts::TAU).sin(),
            0.12 + 0.06 * (a / 59.0 * std::f32::consts::TAU).cos(),
            1.10,
            0.90,
            t.aurora_a,
        );
        // لکهٔ صورتی: پایین-چپ
        blob(
            0.18 + 0.06 * (b / 53.0 * std::f32::consts::TAU).cos(),
            0.90 - 0.05 * (b / 43.0 * std::f32::consts::TAU).sin(),
            0.95,
            0.80,
            t.aurora_b,
        );
        // لکهٔ کم‌رنگ عمق: مرکز
        blob(
            0.50 + 0.08 * (a / 61.0 * std::f32::consts::TAU).cos(),
            0.50 + 0.08 * (b / 67.0 * std::f32::consts::TAU).sin(),
            0.70,
            0.60,
            crate::theme::with_alpha(t.accent, if t.dark { 0.07 } else { 0.09 }),
        );
    }

    /// درخواست رپینت محیطی (۱۰ فریم/ثانیه؛ در موبایل فقط تا ۳۰ ثانیه پس از آخرین تعامل)
    pub fn request_repaint(&mut self, ctx: &egui::Context, mobile: bool) {
        if self.motion == Motion::Reduced {
            return;
        }
        let idle = self.last_interaction.elapsed().as_secs_f32();
        if mobile && idle > 30.0 {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprite_is_soft_and_opaque_at_center() {
        let img = make_sprite();
        assert_eq!(img.resolution(), [64, 64]);
        let c = img.pixels()[32 * 64 + 32];
        let corner = img.pixels()[0];
        assert!(c.a() > 240, "مرکز تقریباً مات");
        assert_eq!(corner.a(), 0, "گوشه کاملاً شفاف");
    }
}

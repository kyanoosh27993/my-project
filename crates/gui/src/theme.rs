//! سیستم طراحی — توکن‌های رنگ/شعاع/فاصله/تایپ برای تم تیره و روشنِ شیشه‌ای.
//!
//! مبنای اعداد: گزارش پنل طراحی (`docs/11-redesign/reviews/design.md`)؛ رنگ‌ها با
//! کنتراست WCAG روی بدترین ترکیبِ پنل نیمه‌شفاف سنجیده شده‌اند.
//!
//! قاعده: همهٔ رنگ‌های نیمه‌شفاف «unmultiplied» ساخته می‌شوند و فقط در پوشش‌های
//! شیشه (پنل/کروم/شناور) به‌کار می‌روند؛ متن و کنترل روی پنل مات می‌نشیند.

use eframe::egui;

/// رنگ از hex (`0xRRGGBB`) با آلفای 0..=1
pub fn rgba(hex: u32, a: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// رنگ مات از hex
pub fn rgb(hex: u32) -> egui::Color32 {
    egui::Color32::from_rgb(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

/// آلفای یک رنگ را جایگزین می‌کند (برای حالت‌های hover/pressed)
pub fn with_alpha(c: egui::Color32, a: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        c.r(),
        c.g(),
        c.b(),
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// مخلوط دو رنگ در فضای sRGB (t=0 → a، t=1 → b)
pub fn mix(a: egui::Color32, b: egui::Color32, t: f32) -> egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    egui::Color32::from_rgba_unmultiplied(
        l(a.r(), b.r()),
        l(a.g(), b.g()),
        l(a.b(), b.b()),
        l(a.a(), b.a()),
    )
}

/// مقیاس تایپ — پایه‌های pt دسکتاپ و dp موبایل
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub caption: f32,
    pub small: f32,
    pub body: f32,
    pub button: f32,
    pub heading: f32,
    pub title: f32,
    pub kpi: f32,
}

impl Type {
    pub const DESKTOP: Type = Type {
        caption: 12.0,
        small: 13.0,
        body: 15.0,
        button: 15.0,
        heading: 20.0,
        title: 24.0,
        kpi: 28.0,
    };
    pub const MOBILE: Type = Type {
        caption: 13.0,
        small: 14.0,
        body: 16.0,
        button: 16.0,
        heading: 20.0,
        title: 22.0,
        kpi: 26.0,
    };
}

/// سطوح شعاع (u8؛ قرارداد egui)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Radii {
    pub chip: u8,   // 6
    pub button: u8, // 10
    pub card: u8,   // 14
    pub panel: u8,  // 18
    pub float: u8,  // 22
}

pub const RADII: Radii = Radii {
    chip: 6,
    button: 10,
    card: 14,
    panel: 18,
    float: 22,
};

/// مقیاس فاصله‌ها
pub const SPACE: [f32; 7] = [4.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0];
pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S5: f32 = 24.0;
pub const S6: f32 = 32.0;
pub const S7: f32 = 48.0;

/// نقش رنگی وضعیت (هرگز رنگ تنها نیست؛ همیشه با گلیف)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tone {
    Ok,
    Fix,
    Bad,
    Info,
    Neutral,
    Accent,
}

impl Tone {
    pub fn glyph(self) -> &'static str {
        match self {
            Tone::Ok => "✓",
            Tone::Fix => "▲",
            Tone::Bad => "✕",
            Tone::Info => "●",
            Tone::Neutral => "●",
            Tone::Accent => "◆",
        }
    }
}

/// توکن‌های یک تم (تیره یا روشن) در یک نقطهٔ شکست (دسکتاپ/موبایل)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    pub mobile: bool,
    pub type_: Type,
    /// بوم پشت شیشه
    pub canvas: egui::Color32,
    /// لکه‌های آورورا (با آلفای پخته‌شده)
    pub aurora_a: egui::Color32,
    pub aurora_b: egui::Color32,
    pub accent: egui::Color32,
    pub accent_fill: egui::Color32,
    pub text1: egui::Color32,
    pub text2: egui::Color32,
    pub text3: egui::Color32,
    pub ok: egui::Color32,
    pub fix: egui::Color32,
    pub bad: egui::Color32,
    pub info: egui::Color32,
    /// پوشش‌های شیشه (نیمه‌شفاف)
    pub panel_fill: egui::Color32,
    pub chrome_fill: egui::Color32,
    pub float_fill: egui::Color32,
    pub input_fill: egui::Color32,
    pub input_border: egui::Color32,
    pub card_border: egui::Color32,
    pub hover: egui::Color32,
    pub pressed: egui::Color32,
    pub row_selected: egui::Color32,
    pub row_alt: egui::Color32,
    pub on_accent: egui::Color32,
    /// خط براق لبهٔ بالای شیشه
    pub shine: egui::Color32,
    pub shadow_l1: egui::Shadow,
    pub shadow_l2: egui::Shadow,
    pub radii: Radii,
    /// ارتفاع هدف لمس (48dp) یا دسکتاپ (36)
    pub touch: f32,
    pub row_height: f32,
    pub icon: f32,
}

impl Tokens {
    pub fn new(dark: bool, mobile: bool) -> Self {
        let (
            canvas,
            aurora_a,
            aurora_b,
            accent,
            accent_fill,
            text1,
            text2,
            text3,
            ok,
            fix,
            bad,
            info,
            panel,
            chrome,
            float_,
            input_fill,
            input_border,
            card_border,
            hover,
            pressed,
            shine,
            on_accent,
            row_alt,
        ) = if dark {
            (
                rgb(0x121016),
                rgba(0x8B5CF6, 0.20),
                rgba(0xE879F9, 0.12),
                rgb(0xC99BF5),
                rgb(0x7C4DE6),
                rgb(0xF3F1F6),
                rgb(0xB9B4C2),
                rgb(0x8C8697),
                rgb(0x4ADE80),
                rgb(0xE3B341),
                rgb(0xFF7B72),
                rgb(0x79B8FF),
                rgba(0x0B0A0F, 0.78),
                rgba(0x0B0A0F, 0.62),
                rgba(0x14121A, 0.72),
                rgba(0x000000, 0.28),
                rgba(0xFFFFFF, 0.36),
                rgba(0xFFFFFF, 0.14),
                rgba(0xFFFFFF, 0.07),
                rgba(0xFFFFFF, 0.12),
                rgba(0xFFFFFF, 0.26),
                rgb(0xFFFFFF),
                rgba(0xFFFFFF, 0.03),
            )
        } else {
            (
                rgb(0xEDEAF2),
                rgba(0xA78BFA, 0.22),
                rgba(0xF0ABFC, 0.14),
                rgb(0x7333B8),
                rgb(0x7C4DE6),
                rgb(0x1C1822),
                rgb(0x4E485C),
                rgb(0x6F6A7A),
                rgb(0x116329),
                rgb(0x7A4B00),
                rgb(0xA40E26),
                rgb(0x0550AE),
                rgba(0xFFFFFF, 0.70),
                rgba(0xFFFFFF, 0.58),
                rgba(0xFFFFFF, 0.80),
                rgba(0x000000, 0.05),
                rgb(0x8D8995),
                rgba(0x000000, 0.10),
                rgba(0x000000, 0.05),
                rgba(0x000000, 0.10),
                rgb(0xFFFFFF),
                rgb(0xFFFFFF),
                rgba(0x000000, 0.025),
            )
        };
        let accent_dark = dark;
        Tokens {
            dark,
            mobile,
            type_: if mobile { Type::MOBILE } else { Type::DESKTOP },
            canvas,
            aurora_a,
            aurora_b,
            accent,
            accent_fill,
            text1,
            text2,
            text3,
            ok,
            fix,
            bad,
            info,
            panel_fill: panel,
            chrome_fill: chrome,
            float_fill: float_,
            input_fill,
            input_border,
            card_border,
            hover,
            pressed,
            row_selected: rgba(if accent_dark { 0xC99BF5 } else { 0x7333B8 }, 0.16),
            row_alt,
            on_accent,
            shine,
            shadow_l1: egui::Shadow {
                offset: [0, 2],
                blur: 8,
                spread: 0,
                color: rgba(0x000000, 0.25),
            },
            shadow_l2: egui::Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: rgba(0x000000, 0.50),
            },
            radii: RADII,
            touch: if mobile { 48.0 } else { 36.0 },
            row_height: if mobile { 52.0 } else { 34.0 },
            icon: if mobile { 24.0 } else { 20.0 },
        }
    }

    pub fn dark() -> Self {
        Tokens::new(true, false)
    }
    pub fn light() -> Self {
        Tokens::new(false, false)
    }

    /// رنگ یک نقش وضعیت
    pub fn tone(self, t: Tone) -> egui::Color32 {
        match t {
            Tone::Ok => self.ok,
            Tone::Fix => self.fix,
            Tone::Bad => self.bad,
            Tone::Info => self.info,
            Tone::Neutral => self.text3,
            Tone::Accent => self.accent,
        }
    }

    /// نسخهٔ نیمه‌شفاف یک رنگ
    pub fn alpha(self, c: egui::Color32, a: f32) -> egui::Color32 {
        with_alpha(c, a)
    }

    /// رنگ متن روی دکمهٔ پر
    pub fn on_fill(self) -> egui::Color32 {
        self.on_accent
    }

    /// شعاع دکمه
    pub fn r_button(self) -> egui::CornerRadius {
        egui::CornerRadius::same(self.radii.button)
    }
    pub fn r_chip(self) -> egui::CornerRadius {
        egui::CornerRadius::same(self.radii.chip)
    }
    pub fn r_card(self) -> egui::CornerRadius {
        egui::CornerRadius::same(self.radii.card)
    }
    pub fn r_panel(self) -> egui::CornerRadius {
        egui::CornerRadius::same(self.radii.panel)
    }
    pub fn r_float(self) -> egui::CornerRadius {
        egui::CornerRadius::same(self.radii.float)
    }

    // --- فریم‌های شیشه (پرشده + حاشیهٔ تزئینی + سایهٔ درست)
    /// پنل محتوا (مات‌تر تا متن بخواند بماند)
    pub fn frame_panel(self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.panel_fill)
            .stroke(egui::Stroke::new(1.0, self.card_border))
            .corner_radius(self.r_panel())
    }
    /// کروم: نوار تب/وضعیت
    pub fn frame_chrome(self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.chrome_fill)
            .stroke(egui::Stroke::new(1.0, self.card_border))
            .corner_radius(self.r_panel())
    }
    /// شناور: داک/پاپ‌آپ/مودال
    pub fn frame_float(self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.float_fill)
            .stroke(egui::Stroke::new(1.0, self.card_border))
            .corner_radius(self.r_float())
            .shadow(self.shadow_l2)
    }
    /// کارت داخل صفحه
    pub fn frame_card(self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.hover)
            .stroke(egui::Stroke::new(1.0, self.card_border))
            .corner_radius(self.r_card())
    }
    /// فیلد ورودی
    pub fn frame_input(self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.input_fill)
            .stroke(egui::Stroke::new(1.0, self.input_border))
            .corner_radius(self.r_button())
    }

    /// اعمال توکن به استایل egui (هر دو تم؛ تم فعلی با set_theme انتخاب می‌شود)
    pub fn apply(self, ctx: &egui::Context) {
        use egui::{FontFamily, FontId, TextStyle};
        let dark = Tokens::new(true, self.mobile);
        let light = Tokens::new(false, self.mobile);
        ctx.all_styles_mut(|style| {
            let t = if style.visuals.dark_mode { dark } else { light };
            let ty = t.type_;
            let mut v = if t.dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            };
            v.override_text_color = Some(t.text1);
            v.weak_text_alpha = 1.0;
            v.weak_text_color = Some(t.text3);
            v.panel_fill = egui::Color32::TRANSPARENT;
            v.window_fill = t.float_fill;
            v.window_stroke = egui::Stroke::new(1.0, t.card_border);
            v.window_corner_radius = t.r_float();
            v.window_shadow = t.shadow_l2;
            v.popup_shadow = t.shadow_l1;
            v.menu_corner_radius = t.r_button();
            v.faint_bg_color = t.row_alt;
            v.extreme_bg_color = t.input_fill;
            v.text_edit_bg_color = None;
            v.hyperlink_color = t.info;
            v.warn_fg_color = t.fix;
            v.error_fg_color = t.bad;
            v.selection.bg_fill = with_alpha(t.accent, 0.30);
            v.selection.stroke = egui::Stroke::new(1.0, t.accent);
            v.text_cursor.stroke = egui::Stroke::new(2.0, t.accent);
            v.grid.striped = false;
            for (w, bg) in [
                (&mut v.widgets.noninteractive, with_alpha(t.text3, 0.0)),
                (&mut v.widgets.inactive, t.hover),
                (&mut v.widgets.hovered, t.pressed),
                (&mut v.widgets.active, t.pressed),
                (&mut v.widgets.open, with_alpha(t.accent, 0.18)),
            ] {
                w.bg_fill = bg;
                w.weak_bg_fill = bg;
                w.bg_stroke = egui::Stroke::new(1.0, t.card_border);
                w.corner_radius = t.r_button();
                w.fg_stroke = egui::Stroke::new(1.0, t.text1);
                w.expansion = 0.0;
            }
            v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, t.text2);
            style.visuals = v;
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(12.0, 6.0);
            style.spacing.window_margin = egui::Margin::symmetric(12, 10);
            style.spacing.indent = 16.0;
            style.spacing.interact_size = if t.mobile {
                egui::vec2(48.0, 40.0)
            } else {
                egui::vec2(44.0, 28.0)
            };
            style.spacing.slider_width = 180.0;
            style.spacing.combo_width = 220.0;
            style.spacing.icon_width = t.icon;
            style.spacing.icon_width_inner = t.icon - 2.0;
            style.spacing.tooltip_width = 320.0;
            style.spacing.scroll.floating = true;
            style.spacing.scroll.bar_width = if t.mobile { 6.0 } else { 8.0 };
            style.spacing.scroll.floating_width = 4.0;
            style.interaction.selectable_labels = false;
            style.interaction.tooltip_delay = 0.4;
            style.interaction.interact_radius = if t.mobile { 12.0 } else { 5.0 };
            style.wrap_mode = Some(egui::TextWrapMode::Wrap);
            style.animation_time = 0.12;
            style.text_styles.insert(
                TextStyle::Small,
                FontId::new(ty.small, FontFamily::Proportional),
            );
            style.text_styles.insert(
                TextStyle::Body,
                FontId::new(ty.body, FontFamily::Proportional),
            );
            style.text_styles.insert(
                TextStyle::Button,
                FontId::new(ty.button, FontFamily::Proportional),
            );
            style.text_styles.insert(
                TextStyle::Heading,
                FontId::new(ty.heading, FontFamily::Name(crate::app::FAMILY_BOLD.into())),
            );
            style
                .text_styles
                .insert(TextStyle::Monospace, FontId::monospace(14.0));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_and_light_tokens_differ_in_canvas_and_text() {
        let d = Tokens::dark();
        let l = Tokens::light();
        assert!(d.dark && !l.dark);
        assert_ne!(d.canvas, l.canvas);
        assert_ne!(d.text1, l.text1);
        assert_eq!(d.radii, l.radii);
    }

    #[test]
    fn mobile_type_scale_is_larger_and_touch_is_48() {
        let m = Tokens::new(true, true);
        assert!(m.type_.body > Type::DESKTOP.body);
        assert_eq!(m.touch, 48.0);
        assert!(m.row_height >= 48.0);
    }
}

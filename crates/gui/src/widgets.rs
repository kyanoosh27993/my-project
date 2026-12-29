//! ویجت‌های شیشه‌ای — همهٔ متن از موتور RTL می‌گذرد؛ بدون ایموجی.
//!
//! قاعده‌ها (پنل طراحی): یک تأکید (accent) + ۴ معنایی + خنثی؛ هر chip گلیف + متن دارد؛
//! حالت‌ها hover α.07 / pressed α.12 / انتخاب accent α.16 + نوار 2pt در لبهٔ راست.

use eframe::egui::{self, Color32, Response, Sense, Stroke, Ui, Vec2};
use mghb_core::persian::to_persian_digits;

use crate::app::{font, font_bold};
use crate::icons::Icon;
use crate::rtl;
use crate::theme::{self, Tokens, Tone};

/// شناسهٔ توکن‌های فریم جاری (در ctx.data)
pub fn tokens_id() -> egui::Id {
    egui::Id::unique("mghb-tokens")
}

/// توکن‌های فریم جاری (پیش‌فرض: تیره)
pub fn tokens(ctx: &egui::Context) -> Tokens {
    ctx.data(|d| d.get_temp(tokens_id()))
        .unwrap_or_else(Tokens::dark)
}

/// ثبت توکن‌های فریم (App هر فریم صدا می‌زند)
pub fn set_tokens(ctx: &egui::Context, t: Tokens) {
    ctx.data_mut(|d| d.insert_temp(tokens_id(), t));
}

// ---------------------------------------------------------------------------
// متن
// ---------------------------------------------------------------------------

/// متن معمولی (اندازهٔ بدنه)
pub fn label(ui: &mut Ui, text: &str) -> Response {
    let t = tokens(ui.ctx());
    rtl::label(ui, text, font(t.type_.body), t.text1)
}

/// متن با اندازه/رنگ
pub fn label_s(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    rtl::label(ui, text, font(size), color)
}

/// متن بولد
pub fn label_b(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    rtl::label(ui, text, font_bold(size), color)
}

/// متن ثانویه (ضعیف)
pub fn label_weak(ui: &mut Ui, text: &str) -> Response {
    let t = tokens(ui.ctx());
    label_s(ui, text, t.type_.small, t.text3)
}

/// متن بسته‌شده در عرض (چندخطی)
pub fn label_wrap(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    let width = ui.available_width();
    rtl::label_wrapped_width(ui, text, font(size), color, width, egui::Align::Min)
}

/// عنوان صفحه
pub fn h1(ui: &mut Ui, text: &str) -> Response {
    let t = tokens(ui.ctx());
    label_b(ui, text, t.type_.title, t.text1)
}
/// عنوان بخش
pub fn h2(ui: &mut Ui, text: &str) -> Response {
    let t = tokens(ui.ctx());
    label_b(ui, text, t.type_.heading, t.text1)
}
/// عنوان کارت
pub fn h3(ui: &mut Ui, text: &str) -> Response {
    let t = tokens(ui.ctx());
    label_b(ui, text, t.type_.body + 1.0, t.text1)
}

/// قالب عدد با جداکنندهٔ هزارگان و ارقام فارسی: ۱۲٬۳۴۵٬۶۷۸ (منفی با «-»)
pub fn fmt_num(v: i64) -> String {
    let neg = v < 0;
    let digits = v.unsigned_abs().to_string();
    let mut grouped = String::with_capacity(digits.len() + 4);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let s = to_persian_digits(&grouped).replace(',', "٬");
    if neg {
        format!("−{s}")
    } else {
        s
    }
}

/// «۱۲٬۳۴۵ ریال»
pub fn fmt_rial(v: i64) -> String {
    format!("{} ریال", fmt_num(v))
}

/// «۸۷٫۶٪»
pub fn fmt_pct(v: f32) -> String {
    let s = format!("{v:.1}").replace('.', "٫");
    format!("{}٪", to_persian_digits(&s))
}

/// «۱۴۰۳/۰۵/۱۲»
pub fn fmt_date(d: &mghb_core::jalali::JalaliDate) -> String {
    d.to_persian_string()
}

/// فونت Num (ارقام جدولی فارسی)
pub fn num_font(size: f32, bold: bool) -> egui::FontId {
    let fam = if bold {
        crate::app::FAMILY_NUM_BOLD
    } else {
        crate::app::FAMILY_NUM_REGULAR
    };
    egui::FontId::new(size, egui::FontFamily::Name(fam.into()))
}

/// عدد با ارقام جدولی فارسی (اندازه/رنگ دلخواه)
pub fn num(ui: &mut Ui, v: i64, size: f32, color: Color32) -> Response {
    rtl::label(ui, &fmt_num(v), num_font(size, false), color)
}

/// عدد بولد
pub fn num_b(ui: &mut Ui, v: i64, size: f32, color: Color32) -> Response {
    rtl::label(ui, &fmt_num(v), num_font(size, true), color)
}

/// متن با فونت Num (ارقام جدولی) — راست‌چین در عرض مشخص
pub fn num_text(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    rtl::label(ui, text, num_font(size, false), color)
}

/// عدد راست‌چین در عرض مشخص (ستون‌های جدول)
pub fn num_right(
    ui: &mut Ui,
    text: &str,
    width: f32,
    size: f32,
    color: Color32,
    bold: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, size * 1.6), Sense::hover());
    let line = rtl::layout_line(ui.ctx(), text, num_font(size, bold), color);
    rtl::paint_line(
        ui,
        egui::pos2(
            rect.right() - line.size.x,
            rect.center().y - line.size.y / 2.0,
        ),
        &line,
    );
    resp
}

/// متن راست‌چین در عرض مشخص؛ اگر جا نشد از انتها (سمت چپ بصری) بریده می‌شود و «…» در لبهٔ چپ کشیده می‌شود.
/// (نویسهٔ «…» در انتهای رشته با رقم‌ها ادغام می‌شود و وسط خط می‌افتد؛ پس جدا کشیده می‌شود.)
pub fn label_right(ui: &mut Ui, text: &str, width: f32, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, size * 1.6), Sense::hover());
    paint_text_right(ui, rect, text, font(size), color);
    resp
}

/// ترسیم متن راست‌چین در مستطیل با بریدن و «…» مجزا در لبهٔ چپ؛ true اگر بریده شد
pub fn paint_text_right(
    ui: &Ui,
    rect: egui::Rect,
    text: &str,
    fid: egui::FontId,
    color: Color32,
) -> bool {
    let ctx = ui.ctx().clone();
    let line = rtl::layout_line(&ctx, text, fid.clone(), color);
    if line.size.x <= rect.width() {
        rtl::paint_line_at(
            &ui.painter().with_clip_rect(rect),
            egui::pos2(
                rect.right() - line.size.x,
                rect.center().y - line.size.y / 2.0,
            ),
            &line,
        );
        return false;
    }
    let ell = rtl::layout_line(&ctx, "…", fid.clone(), color);
    let budget = rect.width() - ell.size.x - 3.0;
    // برش با جست‌وجوی دودویی روی نویسه‌ها
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let full_len = text.len();
    let fits = |n: usize| -> bool {
        let end = chars.get(n).map(|(i, _)| *i).unwrap_or(full_len);
        rtl::measure(&ctx, &text[..end], fid.clone()).x <= budget
    };
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if fits(mid) {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let end = chars.get(lo).map(|(i, _)| *i).unwrap_or(full_len);
    let head = &text[..end];
    let line = rtl::layout_line(&ctx, head, fid, color);
    let p = ui.painter().with_clip_rect(rect);
    rtl::paint_line_at(
        &p,
        egui::pos2(
            rect.right() - line.size.x,
            rect.center().y - line.size.y / 2.0,
        ),
        &line,
    );
    rtl::paint_line_at(
        &p,
        egui::pos2(rect.left(), rect.center().y - ell.size.y / 2.0),
        &ell,
    );
    true
}

/// متن با اندازه/رنگ
pub fn label_at(ui: &mut Ui, text: &str, width: f32, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, size * 1.6), Sense::hover());
    let line = rtl::layout_line(ui.ctx(), text, font(size), color);
    rtl::paint_line(
        ui,
        egui::pos2(
            rect.right() - line.size.x,
            rect.center().y - line.size.y / 2.0,
        ),
        &line,
    );
    resp
}

/// اندازه‌گیری عرض متن
pub fn text_w(ctx: &egui::Context, text: &str, size: f32, bold: bool) -> f32 {
    let fid = if bold { font_bold(size) } else { font(size) };
    rtl::measure(ctx, text, fid).x
}

// ---------------------------------------------------------------------------
// دکمه‌ها
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Btn {
    Primary,
    Secondary,
    Ghost,
    Danger,
    Selected,
}

fn btn_colors(kind: Btn, t: Tokens) -> (Color32, Option<Color32>, Color32, bool) {
    // (fill, stroke, text, bold)
    match kind {
        Btn::Primary => (t.accent_fill, None, t.on_accent, true),
        Btn::Secondary => (t.hover, Some(t.card_border), t.text1, false),
        Btn::Ghost => (Color32::TRANSPARENT, None, t.text1, false),
        Btn::Danger => (
            Color32::TRANSPARENT,
            Some(theme::with_alpha(t.bad, 0.55)),
            t.bad,
            false,
        ),
        Btn::Selected => (
            theme::with_alpha(t.accent, 0.18),
            Some(t.accent),
            t.accent,
            true,
        ),
    }
}

/// ترسیم بدنهٔ دکمه با حالت‌ها (hover/pressed با انیمیشن ≤ ۸۰ms)
fn paint_button(ui: &Ui, rect: egui::Rect, resp: &Response, kind: Btn) {
    let ctx = ui.ctx().clone();
    let t = tokens(&ctx);
    let (fill, stroke, _, _) = btn_colors(kind, t);
    let hov = if resp.enabled() {
        ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.08)
    } else {
        0.0
    };
    let down = resp.is_pointer_button_down_on();
    // فشردن: ۰.۹۷ (دسکتاپ) / ۰.۹۴ (لمس) → ۱
    let pressed_t = ctx.animate_bool_with_time(resp.id.with("press"), down, 0.06);
    let scale = 1.0 - (if t.mobile { 0.06 } else { 0.03 }) * pressed_t;
    let mut r = rect;
    if scale < 1.0 {
        r = rect.shrink2(rect.size() * ((1.0 - scale) * 0.5));
    }
    let hover_fill = match kind {
        Btn::Primary => theme::mix(t.accent_fill, t.on_accent, 0.12),
        Btn::Ghost | Btn::Secondary => t.pressed,
        Btn::Danger => theme::with_alpha(t.bad, 0.12),
        Btn::Selected => theme::with_alpha(t.accent, 0.28),
    };
    let fill = if fill.a() == 0 && !matches!(kind, Btn::Primary) {
        hover_fill.linear_multiply(0.0)
    } else {
        fill
    };
    let fill = if hov > 0.0 {
        theme::mix(fill, hover_fill, hov)
    } else {
        fill
    };
    let p = ui.painter_at(rect.expand(4.0));
    let fill = if !resp.enabled() {
        theme::with_alpha(fill, fill.a() as f32 / 255.0 * 0.4)
    } else {
        fill
    };
    p.rect_filled(r, t.r_button(), fill);
    if let Some(s) = stroke {
        let s = if hov > 0.0 {
            theme::mix(s, t.text3, hov)
        } else {
            s
        };
        p.rect_stroke(
            r,
            t.r_button(),
            Stroke::new(1.0, s),
            egui::StrokeKind::Middle,
        );
    }
    // حلقهٔ فوکوس 2pt با فاصله ۱
    if resp.has_focus() {
        p.rect_stroke(
            r.expand(2.0),
            t.r_button(),
            Stroke::new(2.0, t.accent),
            egui::StrokeKind::Middle,
        );
    }
}

fn paint_button_content(ui: &Ui, rect: egui::Rect, text: &str, icon: Option<Icon>, kind: Btn) {
    let ctx = ui.ctx().clone();
    let t = tokens(&ctx);
    let (_, _, color, bold) = btn_colors(kind, t);
    let color = if ui.is_enabled() {
        color
    } else {
        theme::with_alpha(color, color.a() as f32 / 255.0 * 0.4)
    };
    let size = t.type_.button;
    let fid = if bold { font_bold(size) } else { font(size) };
    let tw = if text.is_empty() {
        0.0
    } else {
        rtl::measure(&ctx, text, fid.clone()).x
    };
    let icon_size = if icon.is_some() { t.icon - 4.0 } else { 0.0 };
    let gap = if icon.is_some() && !text.is_empty() {
        8.0
    } else {
        0.0
    };
    let total = icon_size + gap + tw;
    let cx = rect.center().x;
    let cy = rect.center().y;
    // RTL: آیکن در سمت راست (آغاز)، متن در چپِ آن
    if let Some(ic) = icon {
        let ir = egui::Rect::from_center_size(
            egui::pos2(cx + total / 2.0 - icon_size / 2.0, cy),
            Vec2::splat(icon_size),
        );
        ic.paint(ui.painter(), ir, color, 1.75);
    }
    if !text.is_empty() {
        let line = rtl::layout_line(&ctx, text, fid, color);
        // متن در نیمهٔ چپِ کل: از لبهٔ چپ total شروع می‌شود
        let pos = egui::pos2(cx - total / 2.0, cy - line.size.y / 2.0);
        rtl::paint_line(ui, pos, &line);
    }
}

/// اندازهٔ محتوای دکمه: (عرض، ارتفاع)
fn button_size(ui: &Ui, text: &str, icon: Option<Icon>) -> Vec2 {
    let ctx = ui.ctx().clone();
    let t = tokens(&ctx);
    let tw = if text.is_empty() {
        0.0
    } else {
        text_w(&ctx, text, t.type_.button, false)
    };
    let icon_size = if icon.is_some() { t.icon - 4.0 } else { 0.0 };
    let gap = if icon.is_some() && !text.is_empty() {
        8.0
    } else {
        0.0
    };
    let h = t.touch.max(t.type_.button * 2.0);
    Vec2::new((28.0 + icon_size + gap + tw).max(h), h)
}

/// دکمه: متن + آیکن اختیاری + نوع
pub fn button(ui: &mut Ui, text: &str, icon: Option<Icon>, kind: Btn) -> Response {
    let (rect, resp) = ui.allocate_exact_size(button_size(ui, text, icon), Sense::click());
    paint_button(ui, rect, &resp, kind);
    paint_button_content(ui, rect, text, icon, kind);
    resp
}

/// دکمه در اندازهٔ دلخواه
pub fn button_sized(
    ui: &mut Ui,
    size: Vec2,
    text: &str,
    icon: Option<Icon>,
    kind: Btn,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    paint_button(ui, rect, &resp, kind);
    paint_button_content(ui, rect, text, icon, kind);
    resp
}

/// دکمهٔ آیکنی با راهنمای شناور
pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    let t = tokens(ui.ctx());
    let h = t.touch.max(32.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(h), Sense::click());
    paint_button(ui, rect, &resp, Btn::Ghost);
    let color = if ui.is_enabled() { t.text1 } else { t.text3 };
    icon.paint(
        ui.painter(),
        rect.shrink((h - (t.icon - 2.0)) * 0.5),
        color,
        1.75,
    );
    tip(&resp, tooltip);
    resp
}

/// دکمهٔ آیکنی پرشده (نوع دلخواه)
pub fn icon_button_kind(ui: &mut Ui, icon: Icon, kind: Btn, tooltip: &str) -> Response {
    let t = tokens(ui.ctx());
    let h = t.touch.max(32.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(h), Sense::click());
    paint_button(ui, rect, &resp, kind);
    let (_, _, color, _) = btn_colors(kind, t);
    icon.paint(
        ui.painter(),
        rect.shrink((h - (t.icon - 2.0)) * 0.5),
        color,
        1.75,
    );
    tip(&resp, tooltip);
    resp
}

/// راهنمای شناور RTL
pub fn tip(resp: &Response, text: &str) {
    tip_ir(resp, text);
}

/// مثل `tip` ولی مستطیل Tooltip را برمی‌گرداند (برای آزمون اندازه)
pub fn tip_ir(resp: &Response, text: &str) -> Option<egui::InnerResponse<()>> {
    if text.is_empty() || std::env::var_os("MGHB_NO_TOOLTIPS").is_some() {
        return None;
    }
    // اندروید: اشاره‌گرِ لمسی hover ندارد؛ Tooltip فقط با اولین اشاره‌گرِ مجازی/ماوس
    // (0,0) باز می‌ماند و روی گوشی دو جعبهٔ تیره در گوشه می‌کشید (امولاتور API 34).
    if cfg!(target_os = "android") {
        return None;
    }
    let ctx = resp.ctx.clone();
    let t = tokens(&ctx);
    // عرض ثابت = عرض متن + حاشیه (وگرنه Tooltip متن را در ستون باریک می‌شکند)
    let w = text_w(&ctx, text, t.type_.small, false) + 24.0;
    // layout باید عمودی (top_down) باشد: ردیف افقی با Align::Center در Area ارتفاع Tooltip را
    // به کل فضای موجود باز می‌کند (۱۵۰pt جعبهٔ بلند — اسکرین‌شات ویندوز)؛ متن RTL خودمان
    // رسم می‌شود و به جهت layout وابسته نیست.
    egui::Tooltip::for_widget(resp)
        .width(w)
        .layout(egui::Layout::top_down(egui::Align::Min))
        .show(|ui| {
            label_s(ui, text, t.type_.small, t.text1);
        })
}

// ---------------------------------------------------------------------------
// چیپ‌ها
// ---------------------------------------------------------------------------

/// چیپ فیلتر (قابل انتخاب): گلیف + متن + شمارندهٔ اختیاری
pub fn chip(ui: &mut Ui, text: &str, tone: Tone, selected: bool) -> Response {
    let ctx = ui.ctx().clone();
    let t = tokens(&ctx);
    let glyph = tone.glyph();
    let size = t.type_.small;
    let text_full = format!("{glyph} {text}");
    let tw = text_w(&ctx, &text_full, size, false);
    let h = if t.mobile { 34.0 } else { 26.0 };
    let w = 20.0 + tw;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.08);
    let base = if selected {
        theme::with_alpha(t.accent, 0.18)
    } else {
        t.hover
    };
    let fill = theme::mix(base, t.pressed, hov);
    ui.painter().rect_filled(rect, t.r_chip(), fill);
    let (stroke, color) = if selected {
        (Stroke::new(1.0, t.accent), t.accent)
    } else {
        (Stroke::new(1.0, t.card_border), t.text2)
    };
    ui.painter()
        .rect_stroke(rect, t.r_chip(), stroke, egui::StrokeKind::Middle);
    let line = rtl::layout_line(&ctx, &text_full, font(size), color);
    rtl::paint_line(
        ui,
        egui::pos2(
            rect.right() - 10.0 - line.size.x,
            rect.center().y - line.size.y / 2.0,
        ),
        &line,
    );
    resp
}

/// چیپ با سقف عرض: اگر متن جا نشد بریده می‌شود و «…» در لبهٔ چپ چیپ می‌نشیند
pub fn chip_max(ui: &mut Ui, text: &str, tone: Tone, selected: bool, max_w: f32) -> Response {
    let ctx = ui.ctx().clone();
    let t = tokens(&ctx);
    let glyph = tone.glyph();
    let size = t.type_.small;
    let text_full = format!("{glyph} {text}");
    let tw = text_w(&ctx, &text_full, size, false);
    let h = if t.mobile { 34.0 } else { 26.0 };
    let w = (20.0 + tw).min(max_w.max(60.0));
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.08);
    let base = if selected {
        theme::with_alpha(t.accent, 0.18)
    } else {
        t.hover
    };
    let fill = theme::mix(base, t.pressed, hov);
    ui.painter().rect_filled(rect, t.r_chip(), fill);
    let (stroke, color) = if selected {
        (Stroke::new(1.0, t.accent), t.accent)
    } else {
        (Stroke::new(1.0, t.card_border), t.text2)
    };
    ui.painter()
        .rect_stroke(rect, t.r_chip(), stroke, egui::StrokeKind::Middle);
    let text_r = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 8.0, rect.top()),
        egui::pos2(rect.right() - 10.0, rect.bottom()),
    );
    let _ = paint_text_right(ui, text_r, &text_full, font(size), color);
    resp
}

/// چیپ وضعیت (غیرتعاملی): نقطه رنگ + متن
pub fn status(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    let ctx = ui.ctx().clone();
    let t = tokens(&ctx);
    let size = t.type_.small;
    let tw = text_w(&ctx, text, size, false);
    let h = if t.mobile { 30.0 } else { 22.0 };
    let w = 24.0 + tw;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let c = t.tone(tone);
    ui.painter()
        .rect_filled(rect, t.r_chip(), theme::with_alpha(c, 0.14));
    ui.painter()
        .circle_filled(egui::pos2(rect.right() - 9.0, rect.center().y), 3.5, c);
    let line = rtl::layout_line(&ctx, text, font(size), c);
    rtl::paint_line(
        ui,
        egui::pos2(
            rect.right() - 18.0 - line.size.x,
            rect.center().y - line.size.y / 2.0,
        ),
        &line,
    );
    resp
}

/// چیپ شمارنده: «۳ مورد» با رنگ وضعیت
pub fn count_chip(ui: &mut Ui, n: usize, tone: Tone) -> Response {
    status(ui, &format!("{} مورد", fmt_num(n as i64)), tone)
}

// ---------------------------------------------------------------------------
// کارت و بخش‌ها
// ---------------------------------------------------------------------------

/// درخشش شیشه: خط 1pt سفید در لبهٔ بالا + گرادیان α.05→0 تا ۴۰٪ ارتفاع
pub fn paint_shine(ui: &Ui, rect: egui::Rect, radius: egui::CornerRadius, t: Tokens) {
    let p = ui.painter_at(rect.expand(2.0));
    let r = radius.average();
    p.line_segment(
        [
            egui::pos2(rect.left() + r + 2.0, rect.top() + 0.5),
            egui::pos2(rect.right() - r - 2.0, rect.top() + 0.5),
        ],
        Stroke::new(1.0, t.shine),
    );
    let ctx = ui.ctx().clone();
    let shine_id = egui::Id::unique("mghb-shine");
    let tex: egui::TextureHandle = match ctx.data(|d| d.get_temp::<egui::TextureHandle>(shine_id)) {
        Some(t) => t,
        None => {
            const N: usize = 32;
            let pixels: Vec<Color32> = (0..N)
                .map(|i| {
                    Color32::from_white_alpha(
                        ((1.0 - i as f32 / N as f32).powi(2) * 0.08 * 255.0) as u8,
                    )
                })
                .collect();
            let t = ctx.load_texture(
                "mghb-shine",
                egui::ColorImage::new([1, N], pixels),
                egui::TextureOptions::LINEAR,
            );
            ctx.data_mut(|d| d.insert_temp(shine_id, t.clone()));
            t
        }
    };
    let grad = egui::Rect::from_min_size(
        rect.left_top(),
        Vec2::new(rect.width(), rect.height() * 0.4),
    );
    let _ = grad;
    // با قیچی به بدنهٔ گرد
    let clip = ui.painter().clip_rect();
    let _ = clip;
    p.with_clip_rect(rect).image(
        tex.id(),
        grad,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
}

/// کارت شیشه‌ای با عنوان اختیاری — عرض/ارتفاع معلوم (ارتفاع 0 = به‌اندازهٔ محتوا)
pub fn card<R>(
    ui: &mut Ui,
    width: f32,
    height: f32,
    title: Option<&str>,
    subtitle: Option<&str>,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let t = tokens(ui.ctx());
    let column = block(
        ui,
        Vec2::new(width, if height > 0.0 { height } else { f32::NAN }),
        |ui| {
            let frame = t.frame_card().inner_margin(egui::Margin::symmetric(16, 14));
            let inner_w = ui.available_width();
            let r = frame.show(ui, |ui| {
                // عرض ثابتِ همین بلوک (نه available_width ردیف RTL که کل عرض باقی‌مانده است)
                ui.set_width(inner_w - 32.0);
                if height > 0.0 {
                    ui.set_min_height(height - 28.0);
                }
                if let Some(title) = title {
                    let fid = font_bold(t.type_.body + 1.0);
                    let h = rtl::ctx_row_height(ui.ctx(), &fid).max(if subtitle.is_some() {
                        18.0
                    } else {
                        0.0
                    }) + 2.0;
                    row(ui, h, |ui| {
                        h3(ui, title);
                        if let Some(s) = subtitle {
                            label_weak(ui, s);
                        }
                    });
                    ui.add_space(8.0);
                }
                add(ui)
            });
            let (ret, rect) = (r.inner, r.response.rect);
            paint_shine(ui, rect, t.r_card(), t);
            ret
        },
    );
    let rect = column.response.rect;
    egui::InnerResponse::new(
        column.inner,
        ui.interact(rect, column.response.id, Sense::hover()),
    )
}

/// بلوک با ابعاد معلوم (فرزند top_down راست‌چین) — فقط با allocate_exact_size؛ در ردیف RTL هم امن است.
/// height = NaN → ارتفاع به‌اندازهٔ محتوا (پس از اندازه‌گیری)
pub fn block<R>(ui: &mut Ui, size: Vec2, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let width = size.x.max(0.0);
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(
            width,
            if size.y.is_nan() {
                0.0
            } else {
                size.y.max(0.0)
            },
        ),
        Sense::hover(),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_size(
                rect.min,
                Vec2::new(
                    width,
                    if size.y.is_nan() {
                        f32::INFINITY
                    } else {
                        rect.height()
                    },
                ),
            ))
            .layout(egui::Layout::top_down(egui::Align::Max)),
    );
    let ret = add(&mut child);
    let used = child.min_rect();
    if size.y.is_nan() {
        // تخصیص ارتفاع واقعی محتوا
        let full = egui::Rect::from_min_size(rect.min, Vec2::new(width, used.height()));
        let resp2 = ui.allocate_rect(full, Sense::hover());
        return egui::InnerResponse::new(ret, resp2);
    }
    egui::InnerResponse::new(ret, resp)
}

/// جداکنندهٔ 1pt
pub fn divider(ui: &mut Ui) {
    let t = tokens(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, t.card_border);
}

/// عنوان بخش با خط کنار آن
pub fn section_title(ui: &mut Ui, text: &str) -> Response {
    let t = tokens(ui.ctx());
    let fid = font_bold(t.type_.heading);
    let h = rtl::ctx_row_height(ui.ctx(), &fid) + 4.0;
    let mut r = row(ui, h, |ui| {
        let h2r = h2(ui, text);
        ui.add_space(10.0);
        let (bar, _) = ui.allocate_exact_size(Vec2::new(3.0, 18.0), Sense::hover());
        ui.painter()
            .rect_filled(bar, egui::CornerRadius::same(1), t.accent);
        h2r
    });
    r.response = r.response.union(r.inner.clone());
    r.inner
}

/// فاصلهٔ استاندارد
pub fn gap(ui: &mut Ui, n: usize) {
    ui.add_space(theme::SPACE[n.min(6)]);
}

/// ناحیهٔ فرعی با ابعاد معلوم: مستطیل در والد تخصیص می‌یابد (cursor جلو می‌رود) و یک Ui تازه برمی‌گردد.
/// (new_child تنها max_rect می‌دهد و در والد چیزی تخصیص نمی‌دهد → با آن ردیف‌ها روی هم می‌افتند!)
pub fn sub_ui(ui: &mut Ui, size: Vec2) -> (Ui, Response) {
    let width = size.x.max(0.0).min(ui.available_width().max(0.0));
    let height = if size.y.is_finite() {
        size.y.max(0.0)
    } else {
        ui.available_height().max(0.0)
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    (child, resp)
}

/// ناحیهٔ فرعی LTR (برای ویجت‌های بومی egui مثل DragValue که در RTL خراب می‌شوند)
pub fn sub_ui_ltr(ui: &mut Ui, size: Vec2) -> (Ui, Response) {
    let width = size.x.max(0.0).min(ui.available_width().max(0.0));
    let height = if size.y.is_finite() {
        size.y.max(0.0)
    } else {
        ui.available_height().max(0.0)
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    (child, resp)
}

/// ردیف راست‌به‌چپ با ارتفاع معلوم — تنها راه امن RTL در egui:
/// یک Ui مقیدِ LTR با ارتفاع ثابت تخصیص می‌یابد و داخل آن یک Ui راست‌به‌چپ با max_rect صریح باز می‌شود.
/// (with_layout(right_to_left) مستقیم در والدِ top_down کل ارتفاع باقی‌مانده را می‌بلعد!)
pub fn row<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let w = ui.available_width();
    let outer = ui.allocate_ui_with_layout(
        Vec2::new(w, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let rect = ui.max_rect();
            ui.allocate_rect(rect, Sense::hover());
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                add,
            )
        },
    );
    egui::InnerResponse::new(outer.inner.inner, outer.response)
}

/// ردیف در عرض دلخواه (نه کل عرض موجود)
pub fn row_w<R>(
    ui: &mut Ui,
    width: f32,
    height: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    let w = width.min(ui.available_width());
    let outer = ui.allocate_ui_with_layout(
        Vec2::new(w, height),
        egui::Layout::left_to_right(egui::Align::Max),
        |ui| {
            let rect = ui.max_rect();
            ui.allocate_rect(rect, Sense::hover());
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
                add,
            )
        },
    );
    egui::InnerResponse::new(outer.inner.inner, outer.response)
}

/// پشتهٔ عمودی محتوا در ارتفاع/عرض معلوم (LTR top_down، تراز راست)
pub fn column<R>(
    ui: &mut Ui,
    size: Vec2,
    add: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<R> {
    block(ui, size, add)
}

// ---------------------------------------------------------------------------
// فیلدها
// ---------------------------------------------------------------------------

/// جعبهٔ جستجو (آیکن + TextEdit + پاک‌کردن)
pub fn search_box(ui: &mut Ui, text: &mut String, placeholder: &str) -> Response {
    let t = tokens(ui.ctx());
    let h = t.touch.max(34.0);
    let w = ui.available_width().min(360.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let p = ui.painter().clone();
    p.rect_filled(rect, t.r_button(), t.input_fill);
    p.rect_stroke(
        rect,
        t.r_button(),
        Stroke::new(
            1.0,
            if resp.has_focus() {
                t.accent
            } else {
                t.input_border
            },
        ),
        egui::StrokeKind::Middle,
    );
    let icon_size = t.icon - 4.0;
    Icon::Search.paint(
        &p,
        egui::Rect::from_center_size(
            egui::pos2(rect.right() - 8.0 - icon_size / 2.0, rect.center().y),
            Vec2::splat(icon_size),
        ),
        t.text3,
        1.75,
    );
    let inner = rect
        .shrink2(Vec2::new(8.0 + icon_size, 0.0))
        .shrink2(Vec2::new(0.0, 6.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let clear = if text.is_empty() { None } else { Some(()) };
    let te_resp = child.add(
        egui::TextEdit::singleline(text)
            .desired_width(inner.width() - if clear.is_some() { 24.0 } else { 0.0 })
            .frame(egui::Frame::NONE)
            .hint_text(egui::RichText::new(placeholder).color(t.text3))
            .font(egui::TextStyle::Small),
    );
    crate::app::note_text_focus(te_resp.has_focus());
    if clear.is_some() {
        let cr = egui::Rect::from_center_size(
            egui::pos2(inner.left() + 10.0, rect.center().y),
            Vec2::splat(20.0),
        );
        if ui
            .interact(cr, ui.scope_id().with("clear"), Sense::click())
            .clicked()
        {
            text.clear();
        }
        Icon::Close.paint(&p, cr, t.text3, 1.75);
    }
    resp | te_resp
}

/// کلید روشن/خاموش (سوییچ)
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let ctx = ui.ctx().clone();
    let t = tokens(&ctx);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(44.0, 26.0), Sense::click());
    let v = ctx.animate_bool_with_time_and_easing(resp.id, *on, 0.15, emath_cubic_out());
    let track = theme::mix(t.text3, t.accent, v);
    let r = rect.shrink2(Vec2::new(0.0, 5.0));
    ui.painter().rect_filled(
        r,
        egui::CornerRadius::same(8),
        theme::with_alpha(track, 0.55),
    );
    let kx = r.left() + 11.0 + (r.width() - 22.0) * v;
    let kr = egui::Rect::from_center_size(egui::pos2(kx, r.center().y), Vec2::splat(18.0));
    ui.painter()
        .rect_filled(kr, egui::CornerRadius::same(6), t.text1);
    if resp.clicked() {
        *on = !*on;
    }
    resp
}

fn emath_cubic_out() -> fn(f32) -> f32 {
    egui::emath::easing::cubic_out
}

/// کنترل قطعه‌ای (segmented) با شمارندهٔ اختیاری
pub fn segmented(
    ui: &mut Ui,
    items: &[(&str, Option<usize>)],
    selected: &mut usize,
    id_salt: &str,
) -> Response {
    let ctx = ui.ctx().clone();
    let t = tokens(&ctx);
    let mut widths = Vec::with_capacity(items.len());
    for (label, cnt) in items {
        let l = match cnt {
            Some(c) => format!("{label} {}", fmt_num(*c as i64)),
            None => label.to_string(),
        };
        widths.push(text_w(&ctx, &l, t.type_.button, false) + 24.0);
    }
    let total: f32 = widths.iter().sum();
    let h = t.touch.max(32.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, h), Sense::hover());
    ui.painter().rect_filled(rect, t.r_button(), t.hover);
    let mut any = None;
    // RTL: اولین گزینه در راست
    let mut x_right = rect.right();
    for (i, (label, cnt)) in items.iter().enumerate() {
        let w = widths[i];
        let r = egui::Rect::from_min_max(
            egui::pos2(x_right - w, rect.top()),
            egui::pos2(x_right, rect.bottom()),
        );
        x_right -= w;
        let l = match cnt {
            Some(c) => format!("{label} {}", fmt_num(*c as i64)),
            None => label.to_string(),
        };
        let resp = ui.interact(r, ui.scope_id().with(id_salt).with(i), Sense::click());
        let sel = *selected == i;
        let hov = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.08);
        let base = if sel {
            theme::with_alpha(t.accent, 0.18)
        } else {
            Color32::TRANSPARENT
        };
        let fill = theme::mix(base, t.pressed, hov);
        if fill.a() > 0 {
            ui.painter()
                .rect_filled(r.shrink2(Vec2::new(2.0, 2.0)), t.r_chip(), fill);
        }
        let color = if sel { t.accent } else { t.text2 };
        let line = rtl::layout_line(&ctx, &l, font(t.type_.button), color);
        rtl::paint_line(
            ui,
            egui::pos2(
                r.center().x - line.size.x / 2.0,
                r.center().y - line.size.y / 2.0,
            ),
            &line,
        );
        if resp.clicked() {
            any = Some(i);
        }
    }
    if let Some(i) = any {
        *selected = i;
    }
    ui.response()
}

/// انتخاب از فهرست (دراپ‌داون شیشه‌ای)
pub fn select(ui: &mut Ui, options: &[String], selected: &mut usize, id_salt: &str) -> Response {
    let t = tokens(ui.ctx());
    let current = options
        .get(*selected)
        .cloned()
        .unwrap_or_else(|| "—".into());
    let text = if options.is_empty() {
        "—".to_string()
    } else {
        current
    };
    let w = (text_w(ui.ctx(), &text, t.type_.body, false) + 44.0).clamp(120.0, 320.0);
    let h = t.touch.max(34.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, t.r_button(), t.input_fill);
    p.rect_stroke(
        rect,
        t.r_button(),
        Stroke::new(1.0, t.input_border),
        egui::StrokeKind::Middle,
    );
    let line = rtl::layout_line(ui.ctx(), &text, font(t.type_.body), t.text1);
    rtl::paint_line(
        ui,
        egui::pos2(
            rect.right() - 12.0 - line.size.x,
            rect.center().y - line.size.y / 2.0,
        ),
        &line,
    );
    Icon::ChevronDown.paint(
        p,
        egui::Rect::from_center_size(
            egui::pos2(rect.left() + 14.0, rect.center().y),
            Vec2::splat(t.icon - 4.0),
        ),
        t.text3,
        1.75,
    );
    let cloned: Vec<String> = options.to_vec();
    let mut chosen: Option<usize> = None;
    egui::Popup::menu(&resp)
        .id(ui.scope_id().with(id_salt))
        .frame(t.frame_float().inner_margin(egui::Margin::symmetric(6, 6)))
        .show(|ui| {
            let mut sel: Option<usize> = None;
            let cloned2 = cloned.clone();
            for (i, o) in cloned2.iter().enumerate() {
                let r = button_sized(
                    ui,
                    Vec2::new(w - 4.0, h - 6.0),
                    o,
                    None,
                    if i == *selected {
                        Btn::Selected
                    } else {
                        Btn::Ghost
                    },
                );
                if r.clicked() {
                    sel = Some(i);
                }
            }
            chosen = sel;
        });
    if let Some(i) = chosen {
        *selected = i;
    }
    resp
}

/// فیلد متنی آزاد (توضیح، نام) — TextEdit استاندارد داخل قاب شیشه
pub fn text_field(ui: &mut Ui, text: &mut String, placeholder: &str, width: f32) -> Response {
    let t = tokens(ui.ctx());
    let h = t.touch.max(34.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click());
    let p = ui.painter().clone();
    p.rect_filled(rect, t.r_button(), t.input_fill);
    let te = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(10.0, 6.0)))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    let mut te = te;
    let te_resp = te.add(
        egui::TextEdit::singleline(text)
            .desired_width(rect.width() - 20.0)
            .frame(egui::Frame::NONE)
            .hint_text(egui::RichText::new(placeholder).color(t.text3))
            .font(egui::TextStyle::Body),
    );
    crate::app::note_text_focus(te_resp.has_focus());
    p.rect_stroke(
        rect,
        t.r_button(),
        Stroke::new(
            1.0,
            if te_resp.has_focus() {
                t.accent
            } else {
                t.input_border
            },
        ),
        egui::StrokeKind::Middle,
    );
    resp | te_resp
}

/// نوار پیشرفت 4pt
pub fn bar(ui: &mut Ui, value: f32, color: Color32) -> Response {
    let t = tokens(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
    let v = value.clamp(0.0, 1.0);
    // RTL: نوار از راست پر می‌شود
    let fill = egui::Rect::from_min_max(
        egui::pos2(rect.right() - rect.width() * v, rect.top()),
        egui::pos2(rect.right(), rect.bottom()),
    );
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(2),
        theme::with_alpha(color, 0.18),
    );
    ui.painter()
        .rect_filled(fill, egui::CornerRadius::same(2), color);
    let _ = t;
    resp
}

/// حلقهٔ پیشرفت (پوشش)
pub fn ring(ui: &mut Ui, value: f32, size: f32, color: Color32) -> (egui::Rect, Response) {
    let t = tokens(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    let r = size * 0.5 - 4.0;
    let c = rect.center();
    let v = value.clamp(0.0, 1.0);
    p.circle_stroke(c, r, Stroke::new(5.0, theme::with_alpha(color, 0.18)));
    // قوس از بالای دایره، در جهت ساعت‌گرد
    let mut pts = Vec::new();
    let n = 60;
    let a0 = -std::f32::consts::FRAC_PI_2;
    for k in 0..=n {
        let a = a0 + std::f32::consts::TAU * v * (k as f32 / n as f32);
        pts.push(egui::pos2(c.x + r * a.cos(), c.y + r * a.sin()));
    }
    if v > 0.0 {
        p.add(egui::Shape::line(pts, Stroke::new(5.0, color)));
    }
    let _ = t;
    (rect, resp)
}

// ---------------------------------------------------------------------------
// پیام‌های شناور (Toast)
// ---------------------------------------------------------------------------

/// نوار پیام‌ها: پایین-وسط بالای داک؛ ورود ۲۰۰ms؛ ماندن ۴ ثانیه (خطا: ماندگار تا بسته شود)
pub fn toasts(ctx: &egui::Context, toasts: &mut Vec<crate::app::Toast>) {
    use crate::app::ToastKind;
    if toasts.is_empty() {
        return;
    }
    let t = tokens(ctx);
    let mut close: Vec<usize> = Vec::new();
    let mobile = t.mobile;
    egui::Area::new(egui::Id::unique("mghb-toasts"))
        .order(egui::Order::Foreground)
        .anchor(
            egui::Align2::CENTER_BOTTOM,
            egui::vec2(0.0, if mobile { -70.0 } else { -96.0 }),
        )
        .fade_in(true)
        .show(ctx, |ui| {
            ui.set_max_width(if mobile { 340.0 } else { 440.0 });
            ui.spacing_mut().item_spacing.y = 8.0;
            for (i, toast) in toasts.iter_mut().enumerate() {
                let alpha = (toast.age / 0.2).min(1.0)
                    * match toast.kind {
                        ToastKind::Error => 1.0,
                        _ => 1.0 - ((toast.age - 5.6) / 0.4).clamp(0.0, 1.0),
                    };
                if alpha <= 0.0 {
                    continue;
                }
                let tone = match toast.kind {
                    ToastKind::Info => Tone::Info,
                    ToastKind::Success => Tone::Ok,
                    ToastKind::Error => Tone::Bad,
                };
                let (icon, _) = match toast.kind {
                    ToastKind::Info => (Icon::Info, ()),
                    ToastKind::Success => (Icon::Ok, ()),
                    ToastKind::Error => (Icon::Error, ()),
                };
                let frame = t
                    .frame_float()
                    .inner_margin(egui::Margin::symmetric(12, 10));
                let width = if mobile { 320.0 } else { 420.0 };
                let text_h = ui.fonts_mut(|f| {
                    f.layout_job(egui::text::LayoutJob::single_section(
                        toast.text.clone(),
                        egui::text::TextFormat::simple(font(t.type_.body), t.text1),
                    ))
                    .rect
                    .height()
                });
                let _ = text_h;
                let lines = rtl::wrap(ctx, &toast.text, font(t.type_.body), t.text1, width - 56.0);
                let row_h = rtl::ctx_row_height(ctx, &font(t.type_.body));
                let h = (lines.len().max(1) as f32 * row_h + 20.0).max(44.0);
                let alpha_c = |c: Color32| theme::with_alpha(c, alpha);
                let resp = frame.show(ui, |ui| {
                    ui.push_id(egui::Id::unique("toast").with(i), |ui| {
                        let _ = i;
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
                        let p = ui.painter().clone();
                        // متن چندخطی RTL
                        let wrapped = rtl::label_wrapped_width(
                            ui,
                            &toast.text,
                            font(t.type_.body),
                            alpha_c(t.text1),
                            width - 60.0,
                            egui::Align::Min,
                        );
                        let _ = wrapped;
                        let icon_r = egui::Rect::from_center_size(
                            egui::pos2(rect.right() - 18.0, rect.top() + 20.0),
                            Vec2::splat(18.0),
                        );
                        icon.paint(&p, icon_r, alpha_c(t.tone(tone)), 1.75);
                        if toast.kind == ToastKind::Error {
                            let cr = egui::Rect::from_center_size(
                                egui::pos2(rect.left() + 16.0, rect.top() + 20.0),
                                Vec2::splat(24.0),
                            );
                            if ui
                                .interact(cr, ui.scope_id().with("close"), Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                close.push(i);
                            }
                            Icon::Close.paint(&p, cr, alpha_c(t.text2), 1.75);
                        }
                        rect
                    })
                });
                let _ = resp;
            }
        });
    if !close.is_empty() {
        for i in close.into_iter().rev() {
            toasts.remove(i.min(toasts.len() - 1));
        }
    }
}

// ---------------------------------------------------------------------------
// اسکلتن (شیمر) و پیام‌ها
// ---------------------------------------------------------------------------

/// اسکلتن با شیمر (فقط دسکتاپ) — متن «در حال …» کنار آن
pub fn skeleton(ui: &mut Ui, text: &str) -> Response {
    let ctx = ui.ctx().clone();
    let t = tokens(&ctx);
    let h = 20.0;
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().min(320.0), h),
        Sense::hover(),
    );
    let time = ctx.input(|i| i.time) as f32;
    let phase = (time * 0.7) % 1.0;
    let base = if t.dark {
        theme::rgba(0xFFFFFF, 0.06)
    } else {
        theme::rgba(0x000000, 0.06)
    };
    ui.painter().rect_filled(rect, t.r_chip(), base);
    if !t.mobile {
        let sh = rect.width() * 0.4;
        let x = rect.left() - sh + phase * (rect.width() + 2.0 * sh);
        let p = ui.painter().with_clip_rect(rect);
        // شیب روشنایی با چند نوار نیمه‌شفاف (تقریب گرادیان)
        for k in 0..6 {
            let a = 0.025 * (6 - k) as f32 / 6.0;
            let r = egui::Rect::from_min_size(
                egui::pos2(x + k as f32 * sh / 6.0, rect.top()),
                Vec2::new(sh / 6.0, h),
            );
            p.rect_filled(r, 0, Color32::from_white_alpha((a * 255.0) as u8));
        }
    }
    if !text.is_empty() {
        let _ = label_weak(ui, text);
    }
    resp
}

// ---------------------------------------------------------------------------
// آزمون‌ها
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fmt_helpers_are_persian() {
        assert_eq!(fmt_num(1_234_567), "۱٬۲۳۴٬۵۶۷");
        assert_eq!(fmt_num(-500), "−۵۰۰");
        assert_eq!(fmt_num(0), "۰");
        assert!(fmt_rial(4_000_000).contains("۴٬۰۰۰٬۰۰۰"));
        assert!(fmt_pct(87.6).ends_with('٪'));
        assert!(fmt_pct(87.6).contains('٫'));
        let d = mghb_core::jalali::JalaliDate::new(1403, 5, 12);
        assert_eq!(fmt_date(&d), "۱۴۰۳/۰۵/۱۲");
    }

    #[test]
    fn button_kinds_map_to_colors() {
        let t = Tokens::dark();
        for k in [
            Btn::Primary,
            Btn::Secondary,
            Btn::Ghost,
            Btn::Danger,
            Btn::Selected,
        ] {
            let (f, s, c, b) = btn_colors(k, t);
            let _ = (f, s, c, b);
        }
    }
}

#[cfg(test)]
mod rtl_tests {
    use super::*;

    #[test]
    fn row_places_exact_blocks_right_to_left() {
        let mut got: Vec<egui::Rect> = Vec::new();
        egui::__run_test_ui(|ui| {
            let out = row_w(ui, 1168.0, 150.0, |ui| {
                let mut v: Vec<egui::Rect> = Vec::new();
                for _i in 0..3 {
                    let r = block(ui, Vec2::new(230.0, 150.0), |_ui| ());
                    v.push(r.response.rect);
                    ui.add_space(8.0);
                }
                v
            });
            got = out.inner;
        });
        let rects = got;
        for (i, r) in rects.iter().enumerate() {
            eprintln!("block {i}: {r:?}");
            assert!(
                (r.width() - 230.0).abs() < 0.6,
                "block {i} width {}",
                r.width()
            );
        }
        assert!(
            rects[0].right() > rects[1].right() && rects[1].right() > rects[2].right(),
            "right to left order"
        );
    }
}

/// ردیف «فایل اسکن‌شده»: آیکن منبع در لبهٔ راست، نام و متا راست‌چین کنار آن، نقطهٔ وضعیت در لبهٔ چپ.
/// همه‌چیز نسبت به مستطیل ردیف ترسیم می‌شود (هیچ وابستگی به cursor در Ui راست‌به‌چپ).
pub struct FileRow<'a> {
    pub name: &'a str,
    pub meta: Option<&'a str>,
    pub kind_icon: Icon,
    pub tone: Tone,
    pub selected: bool,
}

/// برمی‌گرداند پاسخ کلیک ردیف
pub fn file_row(ui: &mut Ui, height: f32, row: &FileRow<'_>) -> Response {
    let t = tokens(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if row.selected || resp.hovered() {
        ui.painter().rect_filled(
            r,
            t.r_button(),
            if row.selected {
                theme::with_alpha(t.accent, 0.16)
            } else {
                t.hover
            },
        );
        if row.selected {
            let bar = egui::Rect::from_min_max(
                egui::pos2(r.right() - 3.0, r.top() + 6.0),
                egui::pos2(r.right(), r.bottom() - 6.0),
            );
            ui.painter().rect_filled(bar, t.r_chip(), t.accent);
        }
    }
    let icon_c = egui::pos2(r.right() - 16.0, r.center().y);
    Icon::paint(
        row.kind_icon,
        ui.painter(),
        egui::Rect::from_center_size(icon_c, Vec2::new(18.0, 18.0)),
        t.text2,
        1.75,
    );
    let dot_c = egui::pos2(r.left() + 12.0, r.center().y);
    ui.painter().circle_filled(dot_c, 4.0, t.tone(row.tone));
    // ناحیهٔ متن: از لبهٔ چپ نقطه تا لبهٔ راست آیکن
    let text_r = egui::Rect::from_min_max(
        egui::pos2(r.left() + 26.0, r.top()),
        egui::pos2(r.right() - 32.0, r.bottom()),
    );
    match row.meta {
        Some(m) => {
            let name_r = egui::Rect::from_min_max(
                text_r.min,
                egui::pos2(text_r.right(), r.top() + r.height() * 0.52),
            );
            let meta_r = egui::Rect::from_min_max(
                egui::pos2(text_r.left(), r.top() + r.height() * 0.52),
                text_r.max,
            );
            paint_text_right(ui, name_r, row.name, font(t.type_.body), t.text1);
            paint_text_right(ui, meta_r, m, font(t.type_.small), t.text3);
        }
        None => {
            paint_text_right(ui, text_r, row.name, font(t.type_.body), t.text1);
        }
    }
    resp
}

#[cfg(test)]
mod tooltip_tests {
    use super::*;

    /// Tooltip باید جمع‌وجور باشد: ارتفاعِ فریم ≈ یک خط متن + حاشیه (نه یک جعبهٔ بلند).
    /// ردیف افقیِ Align::Center در Area ارتفاع را به کل فضای موجود باز می‌کرد (۱۵۰pt).
    #[test]
    fn tooltip_is_compact_across_passes() {
        let ctx = egui::Context::default();
        // everything_is_visible → Tooltip بدون تأخیر و بدون اشاره‌گر باز می‌شود
        ctx.memory_mut(|m| m.set_everything_is_visible(true));
        let mut last: Option<egui::Rect> = None;
        for _ in 0..4 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    egui::vec2(400.0, 300.0),
                )),
                ..Default::default()
            };
            ctx.run_ui(raw, |c| {
                egui::CentralPanel::default().show(c, |ui| {
                    let (_r, resp) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), Sense::click());
                    if let Some(ir) = tip_ir(&resp, "دربارهٔ برنامه") {
                        last = Some(ir.response.rect);
                    }
                });
            })
            .textures_delta
            .clear();
        }
        let r = last.expect("Tooltip باید با everything_is_visible باز شود");
        let t = tokens(&ctx);
        let line_h = crate::rtl::ctx_row_height(&ctx, &crate::app::font(t.type_.small));
        eprintln!(
            "tooltip rect: {r:?} size={}x{} line_h={line_h}",
            r.width(),
            r.height()
        );
        assert!(
            r.height() < line_h * 2.5,
            "Tooltip بلند است: {:?}",
            r.size()
        );
        assert!(r.width() < 200.0, "Tooltip پهن است: {:?}", r.size());
    }
}

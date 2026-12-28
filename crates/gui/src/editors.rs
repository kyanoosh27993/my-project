//! ویرایشگرهای درجا — عدد/تاریخ با TextEdit + فونت Num (ارقام ASCII در بافر → LTR تضمینی، گلیف فارسی).
//!
//! چرا؟ TextEdit با فونت معمولی رشتهٔ فقط-رقمیِ فارسی را (harfrust) RTL حدس می‌زند و معکوس می‌کند.
//! در بافر فقط رقم ASCII نگه می‌داریم و با فونت Num نمایش می‌دهیم؛ هر رقم فارسی/عربی تایپ‌شده بلافاصله به ASCII تبدیل می‌شود
//! (تعداد نویسه ثابت می‌ماند، پس مکان‌نما می‌ماند).

use eframe::egui::{self, Layout, Rect, Ui};
use mghb_core::persian::to_english_digits;

use crate::widgets::{num_font, tokens};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumKind {
    /// مبلغ: رقم و جداکننده‌ها
    Amount,
    /// تاریخ: رقم و `/` `-` `.`
    Date,
}

impl NumKind {
    fn allowed(self, c: char) -> bool {
        match self {
            NumKind::Amount => c.is_ascii_digit() || matches!(c, ',' | '.' | '-' | ' '),
            NumKind::Date => c.is_ascii_digit() || matches!(c, '/' | '-' | '.'),
        }
    }
    fn max_len(self) -> usize {
        match self {
            NumKind::Amount => 24,
            NumKind::Date => 14,
        }
    }
}

/// بافر تمیز: ارقام فارسی/عربی → ASCII، حذف نویسه‌های ناهماهنگ، سقف طول
pub fn sanitize(kind: NumKind, raw: &str) -> String {
    let ascii = to_english_digits(raw)
        .replace('٬', ",")
        .replace('٫', ".")
        .replace('−', "-");
    ascii
        .chars()
        .filter(|c| kind.allowed(*c))
        .take(kind.max_len())
        .collect()
}

/// نتیجهٔ یک فریم ویرایشگر
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct EditOut {
    /// Enter زده شد و بافر معتبر است
    pub committed: bool,
    /// Esc زده شد
    pub cancelled: bool,
    /// فوکوس از دست رفت (تعهد نرم)
    pub blurred: bool,
}

pub struct NumEditor {
    pub buffer: String,
    pub kind: NumKind,
    pub id: egui::Id,
    focus_requested: bool,
}

impl NumEditor {
    pub fn new(kind: NumKind, initial: &str, id: egui::Id) -> Self {
        NumEditor {
            buffer: sanitize(kind, initial),
            kind,
            id,
            focus_requested: false,
        }
    }

    /// معتبر بودن بافر
    pub fn valid(&self) -> bool {
        match self.kind {
            NumKind::Amount => mghb_core::amounts::parse_one(&self.buffer).value.is_some(),
            NumKind::Date => {
                self.buffer.chars().filter(|c| c.is_ascii_digit()).count() >= 6
                    && mghb_core::dates::parse_one(&self.buffer).date.is_some()
            }
        }
    }

    /// نمایش در مستطیل داده‌شده (قاب شیشه‌ای؛ حلقهٔ قرمز اگر نامعتبر)
    pub fn show(&mut self, ui: &mut Ui, rect: Rect) -> EditOut {
        let ctx = ui.ctx().clone();
        let t = tokens(&ctx);
        if !self.focus_requested {
            ctx.memory_mut(|m| m.request_focus(self.id));
            self.focus_requested = true;
        }
        let valid = self.valid();
        let border = if !valid { t.bad } else { t.accent };
        let p = ui.painter().clone();
        p.rect_filled(rect, t.r_button(), t.input_fill);
        p.rect_stroke(
            rect,
            t.r_button(),
            egui::Stroke::new(1.0, border),
            egui::StrokeKind::Middle,
        );
        let inner = rect.shrink2(egui::vec2(8.0, 4.0));
        let mut te = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::left_to_right(egui::Align::Center)),
        );
        let size = t.type_.body;
        let mut out = EditOut::default();
        let resp = te.add(
            egui::TextEdit::singleline(&mut self.buffer)
                .id(self.id)
                .frame(egui::Frame::NONE)
                .desired_width(inner.width())
                .align(egui::Align2::RIGHT_BOTTOM)
                .font(egui::FontSelection::FontId(num_font(size, false))),
        );
        crate::app::note_text_focus(resp.has_focus());
        let sanitized = sanitize(self.kind, &self.buffer);
        if sanitized != self.buffer {
            self.buffer = sanitized;
        }
        let enter = te.input(|i| i.key_pressed(egui::Key::Enter));
        let esc = te.input(|i| i.key_pressed(egui::Key::Escape));
        if enter && valid {
            out.committed = true;
        }
        if esc {
            out.cancelled = true;
        }
        if resp.lost_focus() && !enter && !esc {
            out.blurred = true;
        }
        out
    }
}

/// ویرایشگر متن آزاد (توضیح/نام) — TextEdit استاندارد با وزیرمتن در قاب شیشه
pub struct TextEditor {
    pub buffer: String,
    pub id: egui::Id,
    focus_requested: bool,
}

impl TextEditor {
    pub fn new(initial: &str, id: egui::Id) -> Self {
        TextEditor {
            buffer: initial.to_string(),
            id,
            focus_requested: false,
        }
    }
    pub fn show(&mut self, ui: &mut Ui, rect: Rect) -> EditOut {
        let ctx = ui.ctx().clone();
        let t = tokens(&ctx);
        if !self.focus_requested {
            ctx.memory_mut(|m| m.request_focus(self.id));
            self.focus_requested = true;
        }
        let p = ui.painter().clone();
        p.rect_filled(rect, t.r_button(), t.input_fill);
        p.rect_stroke(
            rect,
            t.r_button(),
            egui::Stroke::new(1.0, t.accent),
            egui::StrokeKind::Middle,
        );
        let inner = rect.shrink2(egui::vec2(8.0, 4.0));
        let mut te = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::right_to_left(egui::Align::Center)),
        );
        let mut out = EditOut::default();
        let resp = te.add(
            egui::TextEdit::singleline(&mut self.buffer)
                .id(self.id)
                .frame(egui::Frame::NONE)
                .desired_width(inner.width())
                .align(egui::Align2::RIGHT_BOTTOM)
                .font(egui::TextStyle::Body),
        );
        crate::app::note_text_focus(resp.has_focus());
        let enter = te.input(|i| i.key_pressed(egui::Key::Enter));
        let esc = te.input(|i| i.key_pressed(egui::Key::Escape));
        if enter {
            out.committed = true;
        }
        if esc {
            out.cancelled = true;
        }
        if resp.lost_focus() && !enter && !esc {
            out.blurred = true;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_amount_and_date() {
        assert_eq!(sanitize(NumKind::Amount, "۱۲٬۳۴۵"), "12,345");
        assert_eq!(sanitize(NumKind::Amount, "۴.000.000abc"), "4.000.000");
        assert_eq!(sanitize(NumKind::Date, "۱۴۰۳/۰۵/۱۲ x"), "1403/05/12");
        assert_eq!(sanitize(NumKind::Date, "1403-5-12"), "1403-5-12");
        assert!(
            sanitize(NumKind::Amount, &"1".repeat(40)).chars().count() <= NumKind::Amount.max_len()
        );
    }

    #[test]
    fn validity_rules() {
        let e = NumEditor::new(NumKind::Amount, "5000000", egui::Id::unique("a"));
        assert!(e.valid());
        let d = NumEditor::new(NumKind::Date, "1403/05/12", egui::Id::unique("b"));
        assert!(d.valid());
        let bad = NumEditor::new(NumKind::Date, "1403/13/45", egui::Id::unique("c"));
        assert!(!bad.valid());
    }
}

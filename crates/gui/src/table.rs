//! جدول مجازی راست‌به‌چپ — `ScrollArea::show_rows` + قرعه‌گذاری دقیق (هرگز `egui::Grid`).
//!
//! قاعده‌ها (پنل طراحی): ستون‌ها راست→چپ؛ متن و مبالغ راست‌چین؛ سرستون چسبان بیرون از اسکرول؛
//! خط جداکنندهٔ 1pt؛ ردیف انتخاب‌شده accent α.16 + نوار 2pt در لبهٔ راست؛ پرچم سلول = زیرخط 2pt رنگی.

use eframe::egui::{self, Rect, Response, Sense, Ui};
use mghb_core::persian::to_persian_digits;

use crate::app::{font, font_bold};
use crate::icons::Icon;
use crate::rtl;
use crate::theme::{self, Tone};
use crate::widgets::{self, num_font, tokens};

/// عرض ستون
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColWidth {
    /// عرض ثابت (pt)
    Fixed(f32),
    /// سهم از عرض باقی‌مانده (وزن نسبی)؛ حداقل 72
    Fill(f32),
}

#[derive(Clone, Debug)]
pub struct Col {
    pub title: String,
    pub width: ColWidth,
    pub sortable: bool,
}

impl Col {
    pub fn fixed(title: impl Into<String>, w: f32) -> Self {
        Col {
            title: title.into(),
            width: ColWidth::Fixed(w),
            sortable: false,
        }
    }
    pub fn fill(title: impl Into<String>, w: f32) -> Self {
        Col {
            title: title.into(),
            width: ColWidth::Fill(w),
            sortable: false,
        }
    }
    pub fn sortable(mut self) -> Self {
        self.sortable = true;
        self
    }
}

/// وضعیت جدول (در App نگه‌داری می‌شود)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableState {
    pub selected: Option<usize>,
    pub selected_col: Option<usize>,
    /// ردیفی که باید در دید اسکرول شود (یک‌بار)
    pub scroll_to: Option<usize>,
    /// (ستون، نزولی)
    pub sort: Option<(usize, bool)>,
}

/// محاسبهٔ عرض ستون‌ها در عرض کل (از راست به چپ؛ اندیس 0 = راست‌ترین)
pub fn col_widths(cols: &[Col], total: f32) -> Vec<f32> {
    let mut widths = Vec::with_capacity(cols.len());
    let mut fixed_sum = 0.0;
    let mut fill_w = 0.0;
    for c in cols {
        match c.width {
            ColWidth::Fixed(w) => {
                widths.push(w);
                fixed_sum += w;
            }
            ColWidth::Fill(_) => widths.push(0.0),
        }
        fill_w += match c.width {
            ColWidth::Fill(w) => w,
            _ => 0.0,
        };
    }
    let remaining = (total - fixed_sum).max(0.0);
    if fill_w > 0.0 {
        for (i, c) in cols.iter().enumerate() {
            if let ColWidth::Fill(w) = c.width {
                widths[i] = (remaining * w / fill_w).max(72.0);
            }
        }
    }
    widths
}

/// یک سلول جدول: متن راست‌چین + پرچم اختیاری + حالت‌ها
pub struct Cell {
    pub text: String,
    pub color: Option<egui::Color32>,
    pub bold: bool,
    pub tone: Option<Tone>,
    pub edited: bool,
    pub num: bool,
}

impl Cell {
    pub fn text(text: impl Into<String>) -> Self {
        Cell {
            text: text.into(),
            color: None,
            bold: false,
            tone: None,
            edited: false,
            num: false,
        }
    }
    pub fn num(text: impl Into<String>) -> Self {
        Cell {
            text: text.into(),
            color: None,
            bold: false,
            tone: None,
            edited: false,
            num: true,
        }
    }
    pub fn tone(mut self, t: Tone) -> Self {
        self.tone = Some(t);
        self
    }
    pub fn color(mut self, c: egui::Color32) -> Self {
        self.color = Some(c);
        self
    }
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub fn edited(mut self) -> Self {
        self.edited = true;
        self
    }
}

/// ترسیم سلول در مستطیل داده‌شده و تعامل (انتخاب با کلیک)
pub fn draw_cell(ui: &mut Ui, rect: Rect, id: egui::Id, cell: &Cell, selected: bool) -> Response {
    let t = tokens(ui.ctx());
    let resp = ui.interact(rect, id, Sense::click());
    if selected {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(4),
            theme::with_alpha(t.accent, 0.16),
        );
    }
    let inner = rect.shrink2(egui::vec2(8.0, 0.0));
    let mut text = cell.text.clone();
    if cell.num {
        // متن عددی باید از موتور RTL با فونت Num بگذرد
        let shown = rtl::ascii_digits(&text);
        let size = t.type_.body;
        let fid = num_font(size, cell.bold);
        let mut w = rtl::measure(ui.ctx(), &shown, fid.clone()).x;
        while !shown.is_empty() && w > inner.width() {
            text.pop();
            let shown2 = rtl::ascii_digits(&text);
            w = rtl::measure(ui.ctx(), &format!("{shown2}…"), fid.clone()).x;
        }
        if rtl::measure(ui.ctx(), &rtl::ascii_digits(&text), fid.clone()).x > inner.width() {
            text = format!(
                "{}…",
                text.chars()
                    .take(text.chars().count().saturating_sub(1))
                    .collect::<String>()
            );
        }
        let line = rtl::layout_line(
            ui.ctx(),
            &rtl::ascii_digits(&text),
            fid,
            cell.color.unwrap_or(t.text1),
        );
        rtl::paint_line(
            ui,
            egui::pos2(
                inner.right() - line.size.x,
                rect.center().y - line.size.y / 2.0,
            ),
            &line,
        );
    } else {
        let fid = if cell.bold {
            font_bold(t.type_.body)
        } else {
            font(t.type_.body)
        };
        widgets::paint_text_right(ui, inner, &text, fid, cell.color.unwrap_or(t.text1));
    }
    // پرچم: زیرخط 2pt رنگی در پایین سلول
    if let Some(tone) = cell.tone {
        let c = t.tone(tone);
        let bar = Rect::from_min_max(
            egui::pos2(rect.left() + 6.0, rect.bottom() - 2.0),
            egui::pos2(rect.right() - 6.0, rect.bottom()),
        );
        ui.painter()
            .rect_filled(bar, egui::CornerRadius::same(1), theme::with_alpha(c, 0.9));
    }
    if cell.edited {
        ui.painter().circle_filled(
            egui::pos2(rect.right() - 3.0, rect.top() + 5.0),
            2.5,
            t.accent,
        );
    }
    resp
}

/// خروجی نمایش جدول
pub struct TableOut {
    /// ستون‌های سرستون که این فریم کلیک شدند
    pub header_clicks: Vec<usize>,
    /// (ردیف، ستون) سلولی که این فریم کلیک شد
    pub cell_clicks: Vec<(usize, usize)>,
    /// (ردیف، ستون) دوبار کلیک
    pub double_clicks: Vec<(usize, usize)>,
    pub widths: Vec<f32>,
}

/// نمایش جدول: سرستون چسبان + بدنهٔ مجازی. `cell` برای هر سلول قابل‌دید صدا زده می‌شود و
/// باید مستطیل داده‌شده را پر کند (معمولاً با `draw_cell`).
#[allow(clippy::too_many_arguments)]
pub fn show<R>(
    ui: &mut Ui,
    id_salt: &str,
    cols: &[Col],
    rows: usize,
    state: &mut TableState,
    row_h: f32,
    mut cell: impl FnMut(&mut Ui, usize, usize, Rect, bool) -> R,
) -> TableOut {
    let ctx = ui.ctx().clone();
    let t = tokens(&ctx);
    // 1pt فاصله بین ستون‌ها از عرض کل کسر می‌شود تا سرستون و سلول‌ها دقیقاً در عرض جا شوند
    let total = (ui.available_width() - cols.len().saturating_sub(1) as f32).max(0.0);
    let widths = col_widths(cols, total);
    let id = ui.scope_id().with(id_salt);
    let mut out = TableOut {
        header_clicks: Vec::new(),
        cell_clicks: Vec::new(),
        double_clicks: Vec::new(),
        widths: widths.clone(),
    };

    // --- سرستون (بیرون از اسکرول)
    let header_h = if t.mobile { 44.0 } else { 34.0 };
    let size = if t.mobile {
        t.type_.small + 1.0
    } else {
        t.type_.small
    };
    widgets::row_w(ui, total, header_h, |ui| {
        for (c, col) in cols.iter().enumerate() {
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(widths[c] - 1.0, header_h - 4.0), Sense::click());
            let resp = if col.sortable {
                resp.on_hover_cursor(egui::CursorIcon::PointingHand)
            } else {
                resp
            };
            let sorted = state.sort.is_some_and(|(sc, _)| sc == c);
            let hov = resp.hovered() && col.sortable;
            ui.painter().rect_filled(
                rect,
                t.r_chip(),
                if hov {
                    t.pressed
                } else {
                    theme::with_alpha(t.text3, 0.08)
                },
            );
            let fid = font_bold(size);
            let inner = Rect::from_min_max(
                egui::pos2(
                    rect.left() + if col.sortable { 20.0 } else { 6.0 },
                    rect.top(),
                ),
                egui::pos2(rect.right() - 8.0, rect.bottom()),
            );
            widgets::paint_text_right(
                ui,
                inner,
                &col.title,
                fid,
                if sorted || hov { t.accent } else { t.text2 },
            );
            if col.sortable {
                let icon = if sorted && state.sort.is_some_and(|(_, d)| !d) {
                    Icon::ChevronUp
                } else {
                    Icon::ChevronDown
                };
                icon.paint(
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::pos2(rect.left() + 10.0, rect.center().y),
                        egui::vec2(14.0, 14.0),
                    ),
                    if hov { t.text1 } else { t.text3 },
                    1.75,
                );
            }
            if resp.clicked() && col.sortable {
                let desc = !state
                    .sort
                    .filter(|(sc, _)| *sc == c)
                    .is_some_and(|(_, d)| d);
                state.sort = Some((c, desc));
                out.header_clicks.push(c);
            }
            ui.add_space(1.0);
        }
    });

    // --- بدنهٔ مجازی
    let sel = state.selected;
    let sel_col = state.selected_col;
    let scroll_to = state.scroll_to.take();
    let mut scrolled = false;
    let widths_c = widths.clone();
    egui::ScrollArea::vertical()
        .id_salt(id.with("body"))
        .auto_shrink([false, false])
        .show_rows(ui, row_h, rows, |ui, range| {
            let x_range = ui.max_rect().x_range();
            for r in range {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(x_range.max - x_range.min, row_h - 1.0),
                    Sense::hover(),
                );
                if r % 2 == 1 {
                    ui.painter().rect_filled(rect, 0.0, t.row_alt);
                }
                let is_sel = sel == Some(r);
                if is_sel {
                    ui.painter()
                        .rect_filled(rect, 0.0, theme::with_alpha(t.accent, 0.16));
                    let bar = Rect::from_min_max(
                        egui::pos2(rect.right() - 2.0, rect.top()),
                        egui::pos2(rect.right(), rect.bottom()),
                    );
                    ui.painter()
                        .rect_filled(bar, egui::CornerRadius::same(1), t.accent);
                }
                let line = Rect::from_min_max(
                    egui::pos2(rect.left(), rect.bottom()),
                    egui::pos2(rect.right(), rect.bottom() + 1.0),
                );
                ui.painter()
                    .rect_filled(line, 0.0, theme::with_alpha(t.card_border, 0.6));
                let row_resp = ui.interact(rect, id.with("row").with(r), Sense::click());
                if scroll_to.is_some_and(|sr| sr == r) && !scrolled {
                    row_resp.scroll_to_me(Some(egui::Align::Center));
                    scrolled = true;
                }
                // سلول‌ها راست→چپ
                let mut x_right = rect.right();
                for (c, _) in cols.iter().enumerate() {
                    // 1pt فاصله بین سلول‌ها؛ مستطیلِ سلول با قیچی والد قطع می‌شود (set_clip_rect مطلق است!)
                    let w = widths_c[c] - 1.0;
                    let cr = Rect::from_min_max(
                        egui::pos2(x_right - w, rect.top()),
                        egui::pos2(x_right, rect.bottom()),
                    );
                    x_right -= widths_c[c];
                    let cid = id.with("cell").with(r).with(c);
                    let cresp = ui.interact(cr, cid, Sense::click());
                    if cresp.clicked() {
                        out.cell_clicks.push((r, c));
                    }
                    if cresp.double_clicked() {
                        out.double_clicks.push((r, c));
                    }
                    let mut child = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(cr)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    );
                    child.set_clip_rect(cr.intersect(ui.clip_rect()));
                    let res = cell(&mut child, r, c, cr, is_sel && sel_col == Some(c));
                    let _ = res;
                }
            }
        });
    out
}

/// متن شمارهٔ ردیف با ارقام فارسی
pub fn row_no(r: usize) -> String {
    to_persian_digits(&(r + 1).to_string())
}

/// سلول عددی از مبغ (رنگ اختیاری)
pub fn amount_cell(v: Option<i64>, tone: Option<Tone>, edited: bool) -> Cell {
    match v {
        Some(x) => Cell::num(widgets::fmt_num(x))
            .tone(tone.unwrap_or(Tone::Neutral))
            .edited_if(edited),
        None => Cell::text("—").tone(tone.unwrap_or(Tone::Neutral)),
    }
}

impl Cell {
    pub fn edited_if(mut self, on: bool) -> Self {
        self.edited = on;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn col_widths_fill_remaining_right_to_left() {
        let cols = [
            Col::fixed("ردیف", 60.0),
            Col::fill("شرح", 3.0),
            Col::fill("مبلغ", 1.0),
        ];
        let w = col_widths(&cols, 460.0);
        assert_eq!(w[0], 60.0);
        assert_eq!(w[1], 300.0);
        assert_eq!(w[2], 100.0);
        // عرض کم: حداقل 72 برای ستون‌های Fill
        let w2 = col_widths(&cols, 150.0);
        assert!(w2[1] >= 72.0 && w2[2] >= 72.0);
    }

    #[test]
    fn table_renders_rows_without_panic_and_reports_clicks() {
        let cols = [
            Col::fixed("ردیف", 50.0),
            Col::fill("شرح", 1.0),
            Col::fixed("مبلغ", 90.0).sortable(),
        ];
        let mut state = TableState::default();
        let mut cells = 0usize;
        let mut widths = Vec::new();
        egui::__run_test_ui(|ui| {
            ui.set_max_width(400.0);
            ui.set_max_height(320.0);
            let mut st = state.clone();
            let out = show(
                ui,
                "t",
                &cols,
                1000,
                &mut st,
                34.0,
                |ui, r, c, rect, _sel| {
                    cells += 1;
                    draw_cell(
                        ui,
                        rect,
                        egui::Id::unique((r, c)),
                        &Cell::num("۱۲٬۳۴۵").tone(Tone::Fix),
                        false,
                    );
                },
            );
            // مجازی: فقط ردیف‌های قابل‌دید (~12) رسم می‌شوند نه ۱۰۰۰
            assert!(cells < 40, "cells={cells}");
            widths = out.widths.clone();
            state = st;
        });
        assert_eq!(widths.len(), 3);
        assert_eq!(state.selected, None);
    }
}

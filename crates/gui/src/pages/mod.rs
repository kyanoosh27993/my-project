//! صفحه‌های برنامه — هر صفحه فقط وضعیت خود را از App می‌گیرد و با ویجت‌های شیشه‌ای رسم می‌شود.

pub mod dashboard;
pub mod exports;
pub mod files;
pub mod results;
pub mod review;
pub mod settings;

use crate::app::App;
use crate::shell::Breakpoint;
use crate::widgets as w;
use eframe::egui;

/// نمایش صفحهٔ جاری با حاشیهٔ محتوایی؛ صفحه‌های بلند (خروجی‌ها/تنظیمات) در ScrollArea عمودی
pub fn show(app: &mut App, ui: &mut egui::Ui, bp: Breakpoint) {
    let t = w::tokens(ui.ctx());
    let pad = match bp {
        Breakpoint::Desktop => 16.0,
        _ => 12.0,
    };
    // از مکان‌نمای فعلی شروع می‌کنیم (پس از بنر گزارش کرش) و تا پایین ناحیه
    let mr = ui.max_rect();
    let top = ui.cursor().min.y.max(mr.top()) + if bp == Breakpoint::Desktop { 8.0 } else { 6.0 };
    let inner = egui::Rect::from_min_max(
        egui::pos2(mr.left() + pad, top),
        egui::pos2(
            mr.right() - pad,
            mr.bottom() - if bp == Breakpoint::Desktop { 8.0 } else { 6.0 },
        ),
    );
    let scrollable = matches!(
        app.page,
        crate::app::Page::Exports | crate::app::Page::Settings
    );
    if scrollable {
        egui::ScrollArea::vertical()
            .id_salt(egui::Id::unique(("mghb-page", app.page as u8)))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(inner.width());
                let mut cui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                cui.set_clip_rect(inner);
                match app.page {
                    crate::app::Page::Exports => exports::show(app, &mut cui, bp, t),
                    crate::app::Page::Settings => settings::show(app, &mut cui, bp, t),
                    _ => {}
                }
            });
        return;
    }
    let mut cui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    // جلوگیری از «بازشدن» max_rect وقتی فرزندی بیرون آن تخصیص می‌دهد (پیت‌فال egui)
    cui.set_clip_rect(inner);
    match app.page {
        crate::app::Page::Dashboard => dashboard::show(app, &mut cui, bp, t),
        crate::app::Page::Review => review::show(app, &mut cui, bp, t),
        crate::app::Page::Results => results::show(app, &mut cui, bp, t),
        _ => {}
    }
}

/// بریدن متن با «…» تا عرض دلخواه (برای زیرعنوان‌های بلند در گوشی)
pub(crate) fn truncate_to(
    ctx: &egui::Context,
    text: &str,
    fid: egui::FontId,
    max_w: f32,
) -> String {
    if crate::rtl::measure(ctx, text, fid.clone()).x <= max_w {
        return text.to_string();
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let end = chars.get(mid).map(|(i, _)| *i).unwrap_or(text.len());
        if crate::rtl::measure(ctx, &text[..end], fid.clone()).x <= max_w - 14.0 {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let end = chars.get(lo).map(|(i, _)| *i).unwrap_or(text.len());
    // برای RTL، «…» در انتهای بصری (ابتدای رشته) می‌نشیند تا سرِ متن حفظ شود
    format!("…{}", &text[..end])
}

/// عنوان صفحه + زیرعنوان + ردیف اقدام (اندازهٔ ثابت)
pub fn page_header(
    app: &mut App,
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    actions: impl FnOnce(&mut App, &mut egui::Ui),
) {
    let t = w::tokens(ui.ctx());
    let ctx = ui.ctx().clone();
    let h1 = crate::rtl::ctx_row_height(&ctx, &crate::app::font_bold(t.type_.title));
    let h2 = crate::rtl::ctx_row_height(&ctx, &crate::app::font(t.type_.small));
    let phone = t.mobile || ui.available_width() < 600.0;
    let title_w = crate::rtl::measure(&ctx, title, crate::app::font_bold(t.type_.title)).x;
    let sub_w = crate::rtl::measure(&ctx, subtitle, crate::app::font(t.type_.small)).x;
    let avail = ui.available_width();
    // گوشی: عنوان/زیرعنوان تمام‌عرض، دکمه‌ها در ردیف بعدی (بدون سرریز)
    let stack = phone || (title_w.max(sub_w.min(avail * 0.9)) + 160.0) > avail;
    if stack {
        let sub2 = if sub_w > avail {
            truncate_to(&ctx, subtitle, crate::app::font(t.type_.small), avail)
        } else {
            subtitle.to_string()
        };
        if t.mobile {
            // گوشی: عنوان صفحه در نوار کروم هست؛ اینجا فقط زیرعنوان (بدون تکرار h1)
            w::block(ui, egui::vec2(avail, h2 + 6.0), |ui| {
                w::label_weak(ui, &sub2);
            });
        } else {
            let hh = t.touch.max(h1 + h2 + 4.0);
            let bw = avail.min(title_w.max(sub_w).max(avail));
            w::block(ui, egui::vec2(bw, hh), |ui| {
                w::h1(ui, title);
                w::label_weak(ui, &sub2);
            });
        }
        // ردیف اکشن‌ها — فقط اگر چیزی کشیده شود جا می‌گیرد (روی گوشیِ خالی، CTA در کارت شروع است)
        let avail2 = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(avail2, 0.0), egui::Sense::hover());
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_size(
                    rect.min,
                    egui::vec2(avail2, t.touch),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        actions(app, &mut child);
        let used = child.min_rect().height() > 0.5 || child.min_rect().width() > 0.5;
        drop(child);
        if used {
            let _ = ui.allocate_exact_size(egui::vec2(avail2, t.touch), egui::Sense::hover());
        }
        return;
    }
    let h = t.touch.max(h1 + h2 + 8.0) + 8.0;
    w::row(ui, h, |ui| {
        // عنوان‌ها در یک بلوک عمودی
        let bw = title_w.max(sub_w).min(ui.available_width() * 0.6);
        w::block(ui, egui::vec2(bw, h), |ui| {
            w::h1(ui, title);
            w::label_weak(ui, subtitle);
        });
        ui.add_space(8.0);
        actions(app, ui);
    });
}

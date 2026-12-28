//! ابزارهای مشترک رابط: قالب‌بندی فارسی، کارت آماری، رنگ‌ها و دیالوگ انتخاب فایل.

use eframe::egui;
use mghb_core::models::{MatchKind, SuggestKind};
use mghb_core::persian;

use crate::app::ToastKind;

// ---------------------------------------------------------------------------
// قالب‌بندی اعداد/مبلغ/درصد (ارقام فارسی)
// ---------------------------------------------------------------------------

pub fn num(n: usize) -> String {
    persian::format_number(n as i64, true)
}

pub fn ial(v: i64) -> String {
    persian::format_rial(v, true)
}

pub fn pct(v: f32) -> String {
    format!("{}٪", persian::format_number(v.round() as i64, true))
}

pub fn conf_pct(c: u8) -> String {
    format!("{}٪", persian::format_number(c as i64, true))
}

pub fn conf_color(c: u8) -> egui::Color32 {
    if c >= 80 {
        egui::Color32::from_rgb(34, 139, 34)
    } else if c >= 50 {
        egui::Color32::from_rgb(196, 124, 0)
    } else {
        egui::Color32::from_rgb(196, 44, 44)
    }
}

pub fn kind_color(kind: MatchKind) -> egui::Color32 {
    use MatchKind::*;
    match kind {
        RefExact => egui::Color32::from_rgb(20, 120, 200),
        Exact => egui::Color32::from_rgb(34, 139, 34),
        Fuzzy => egui::Color32::from_rgb(196, 124, 0),
        AggregateBankToLedger | AggregateLedgerToBank => egui::Color32::from_rgb(120, 60, 190),
        AmountMismatch => egui::Color32::from_rgb(196, 44, 44),
    }
}

pub fn suggest_kind_color(kind: SuggestKind) -> egui::Color32 {
    match kind {
        SuggestKind::BookBankTxn => egui::Color32::from_rgb(34, 139, 34),
        SuggestKind::AdjustDiff => egui::Color32::from_rgb(196, 44, 44),
        SuggestKind::InvestigateLedger => egui::Color32::from_rgb(196, 124, 0),
    }
}

pub fn toast_color(kind: ToastKind) -> egui::Color32 {
    match kind {
        ToastKind::Info => egui::Color32::from_rgb(40, 90, 200),
        ToastKind::Success => egui::Color32::from_rgb(34, 139, 34),
        ToastKind::Error => egui::Color32::from_rgb(200, 40, 40),
    }
}

/// قرمز ملایم برای پس‌زمینه ردیف‌های مغایرت مبلغ
pub fn soft_red_bg(ui: &egui::Ui) -> egui::Color32 {
    if ui.visuals().dark_mode {
        egui::Color32::from_rgb(70, 25, 25)
    } else {
        egui::Color32::from_rgb(252, 228, 228)
    }
}

// ---------------------------------------------------------------------------
// ویجت‌های ترکیبی
// ---------------------------------------------------------------------------

/// کارت آماری (عدد بزرگ + عنوان)
pub fn stat_card(ui: &mut egui::Ui, title: &str, value: &str) {
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width(120.0);
        ui.set_min_height(56.0);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(value).size(20.0).strong());
            ui.label(egui::RichText::new(title).weak().small());
        });
    });
}

/// بخش با عنوان داخل قاب
pub fn section<R>(
    ui: &mut egui::Ui,
    title: &str,
    body: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    let mut ret = None;
    // در چیدمان راست‌چینِ top_down عرضِ قابل‌استفاده ممکن است بی‌نهایت شود → سقف متناهی
    let avail_w = ui.available_width();
    let width = if avail_w.is_finite() {
        (avail_w - 16.0).max(0.0)
    } else {
        (ui.clip_rect().width() - 16.0).max(0.0).min(2000.0)
    };
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_width(width);
        ui.strong(egui::RichText::new(title).size(16.0));
        ui.separator();
        ret = Some(body(ui));
    });
    ret.expect("section body must run")
}

/// ردیف برگزینِ تب‌ها (بدون وابستگی به egui_extras)
pub fn tab_row<T: Copy + PartialEq>(ui: &mut egui::Ui, current: &mut T, tabs: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        for (tab, label) in tabs {
            let selected = *current == *tab;
            let resp = ui.add(
                egui::Button::new(egui::RichText::new(*label).size(15.0)).selected(selected),
            );
            if resp.clicked() && !selected {
                *current = *tab;
            }
        }
    });
}

// ---------------------------------------------------------------------------
// دیالوگ انتخاب فایل (دسکتاپ) / مسیر دستی (اندروید)
// ---------------------------------------------------------------------------

#[cfg(not(target_os = "android"))]
pub fn pick_open_file(filter_name: &str, exts: &[&str]) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().add_filter(filter_name, exts).pick_file()
}

#[cfg(not(target_os = "android"))]
pub fn pick_save_file(default_name: &str, exts: &[&str]) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_file_name(default_name)
        .add_filter("فایل", exts)
        .save_file()
}

#[cfg(not(target_os = "android"))]
pub fn pick_folder() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().pick_folder()
}

#[cfg(target_os = "android")]
pub fn pick_open_file(_filter_name: &str, _exts: &[&str]) -> Option<std::path::PathBuf> {
    None // در اندروید مسیر به‌صورت دستی در TextField وارد می‌شود
}

#[cfg(target_os = "android")]
pub fn pick_save_file(_default_name: &str, _exts: &[&str]) -> Option<std::path::PathBuf> {
    None
}

#[cfg(target_os = "android")]
pub fn pick_folder() -> Option<std::path::PathBuf> {
    None
}

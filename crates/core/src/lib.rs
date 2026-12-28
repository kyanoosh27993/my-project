//! هسته موتور «مغایرت‌گیری هوشمند بانکی» — بدون وابستگی به رابط کاربری.
//!
//! لایه‌ها: واردات (CSV/Excel + استنتاج ستون‌ها) → نرمال‌سازی (جلالی/ریال) →
//! موتور تطبیق ۵ گذر (شامل تجمیعی) → سند پیشنهادی → خروجی‌ها.

pub mod amounts;
pub mod dates;
pub mod encoding;
pub mod export;
pub mod import;
pub mod jalali;
pub mod matching;
pub mod models;
pub mod persian;
pub mod project;
pub mod report;
pub mod sample;
pub mod scan;
pub mod scan_export;
pub mod suggest;

pub const APP_NAME_FA: &str = "مغایرت‌گیری هوشمند بانکی";
pub const APP_NAME_EN: &str = "Smart Bank Reconciliation";

/// نسخه هسته (هم‌گام با VERSION مخزن در ریلزها)
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub mod pdf;

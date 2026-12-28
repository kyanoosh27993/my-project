//! ماژول PDF: خروجی گزارش (writer) و استخراج جدول از ورودی (extract) — فاز ۲.
//!
//! - [`writer`]: تولید PDF گزارش فارسی با krilla+parley (از موج ۲، مصوبه D12)
//! - [`extract`]: موتور استخراج جدول از PDF ورودی روی lopdf (مصوبات D13/D14/D16/D19..D23)
//! - [`sample_pdf`]: تولید نمونه PDF واقع‌نمای بانک/دفتر برای تست رفت‌وبرگشتی (D17)

pub mod bidi;
pub mod extract;
pub mod sample_pdf;
pub mod writer;

pub use writer::write_pdf;

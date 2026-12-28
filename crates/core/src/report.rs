//! گزارش متنی خلاصه (فارسی) برای CLI و تست‌ها.

use crate::models::ReconciliationResult;
use crate::persian::{format_number, to_persian_digits};

/// خلاصه متنی نتیجه — هم برای نمایش و هم به‌عنوان شاهد تست
pub fn summary_text(result: &ReconciliationResult) -> String {
    let s = &result.stats;
    let mut lines = Vec::new();
    lines.push("═══ گزارش مغایرت‌گیری هوشمند بانکی ═══".to_string());
    lines.push(format!(
        "تعداد تراکنش‌های بانکی: {}",
        to_persian_digits(&s.bank_total.to_string())
    ));
    lines.push(format!(
        "تعداد ثبت‌های دفتری: {}",
        to_persian_digits(&s.ledger_total.to_string())
    ));
    lines.push(String::new());
    lines.push("── تطبیق‌ها ──".to_string());
    lines.push(format!(
        "تطبیق با شماره مرجع یکسان: {} مورد",
        to_persian_digits(&s.ref_exact.to_string())
    ));
    lines.push(format!(
        "تطبیق دقیق مبلغ و تاریخ: {} مورد",
        to_persian_digits(&s.exact.to_string())
    ));
    lines.push(format!(
        "تطبیق تقریبی (اختلاف تاریخ): {} مورد",
        to_persian_digits(&s.fuzzy.to_string())
    ));
    lines.push(format!(
        "مغایرت مبلغ (نیازمند سند اصلاحی): {} مورد",
        to_persian_digits(&s.amount_mismatch.to_string())
    ));
    lines.push(format!(
        "ثبت تجمیعی (چند تراکنش بانکی ↔ یک ثبت): {} مورد",
        to_persian_digits(&s.aggregate_b2l.to_string())
    ));
    lines.push(format!(
        "ثبت تجمیعی معکوس (یک تراکنش ↔ چند ثبت): {} مورد",
        to_persian_digits(&s.aggregate_l2b.to_string())
    ));
    lines.push(format!(
        "پوشش تراکنش‌های بانکی: {}٪",
        to_persian_digits(&format!("{:.1}", s.bank_coverage_pct).replace('.', "٫"))
    ));
    lines.push(String::new());
    lines.push("── مغایرت‌های باز ──".to_string());
    lines.push(format!(
        "تراکنش بانکی بدون ثبت: {} مورد — واریز {} ریال / برداشت {} ریال",
        to_persian_digits(&s.unmatched_bank.to_string()),
        format_number(s.sum_unmatched_bank_deposit, true),
        format_number(s.sum_unmatched_bank_withdrawal, true)
    ));
    lines.push(format!(
        "ثبت دفتری بدون مبنای بانکی: {} مورد — بدهکار {} ریال / بستانکار {} ریال",
        to_persian_digits(&s.unmatched_ledger.to_string()),
        format_number(s.sum_unmatched_ledger_debit, true),
        format_number(s.sum_unmatched_ledger_credit, true)
    ));
    lines.join("\n")
}

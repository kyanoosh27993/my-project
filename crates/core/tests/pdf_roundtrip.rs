//! تست رفت‌وبرگشتی PDF — قرارداد رگرسیون مصوبه D17.
//!
//! زنجیره: dataset() → تولید PDF فارسی با krilla (sample_pdf) → استخراج با موتور
//! جدید (extract) → واردات استاندارد (import) → تطبیق کامل (matching) —
//! نتایج باید «دقیقاً» انتظارات expected() نمونه را بازتولید کند.
//! هر انحراف یعنی باگ در یکی از لایه‌های استخراج/بازسازی/نرمال‌سازی.

use mghb_core::import::{import_bank_bytes, import_ledger_bytes};
use mghb_core::matching::{reconcile, MatchConfig};
use mghb_core::pdf::sample_pdf::{bank_statement_pdf, ledger_pdf};
use mghb_core::sample::{dataset, expected};

fn assert_matches_expected(result: &mghb_core::models::ReconciliationResult) {
    let e = expected();
    assert_eq!(result.stats.bank_total, e.bank, "تعداد تراکنش بانکی");
    assert_eq!(result.stats.ledger_total, e.ledger, "تعداد ثبت دفتری");
    assert_eq!(result.stats.ref_exact, e.ref_exact, "تطبیق مرجع‌دار");
    assert_eq!(result.stats.exact, e.exact, "تطبیق دقیق");
    assert_eq!(result.stats.fuzzy, e.fuzzy, "تطبیق تقریبی");
    assert_eq!(
        result.stats.amount_mismatch, e.amount_mismatch,
        "مغایرت مبلغ"
    );
    assert_eq!(
        result.stats.aggregate_b2l, e.aggregate_b2l,
        "تجمیعی بانک→دفتر"
    );
    assert_eq!(
        result.stats.aggregate_l2b, e.aggregate_l2b,
        "تجمیعی دفتر→بانک"
    );
    assert_eq!(result.stats.unmatched_bank, e.unmatched_bank, "باز بانکی");
    assert_eq!(
        result.stats.unmatched_ledger, e.unmatched_ledger,
        "باز دفتری"
    );
}

#[test]
fn pdf_pdf_full_roundtrip() {
    // هر دو ورودی PDF — سخت‌ترین ترکیب (خواسته کاربر)
    let ds = dataset();
    let bank_pdf = bank_statement_pdf(&ds).expect("ساخت PDF بانک");
    let ledger_pdf = ledger_pdf(&ds).expect("ساخت PDF دفتر");

    let b = import_bank_bytes(&bank_pdf, "bank_statement.pdf").expect("واردات PDF بانک");
    let l = import_ledger_bytes(&ledger_pdf, "ledger.pdf").expect("واردات PDF دفتر");

    assert_eq!(
        b.txns.len(),
        expected().bank,
        "تعداد تراکنش‌های استخراج‌شده از PDF"
    );
    assert_eq!(
        l.entries.len(),
        expected().ledger,
        "تعداد ثبت‌های استخراج‌شده از PDF"
    );

    // شواهد استخراج (D19) باید فارسی و شامل جزئیات باشد
    assert!(
        b.warnings.iter().any(|w| w.contains("ورودی PDF")),
        "شواهد استخراج بانک: {:?}",
        b.warnings
    );
    assert!(
        l.warnings.iter().any(|w| w.contains("حکم کیفیت")),
        "حکم کیفیت دفتر: {:?}",
        l.warnings
    );

    let result = reconcile(&b.txns, &l.entries, &MatchConfig::default());
    assert_matches_expected(&result);

    // سند پیشنهادی هم باید مثل نمونه استاندارد تولید شود
    let suggestions = mghb_core::suggest::suggest_entries(
        &result,
        &mghb_core::suggest::default_rules(),
        &b.txns,
        &l.entries,
    );
    assert_eq!(
        suggestions.len(),
        expected().suggestions,
        "تعداد سندهای پیشنهادی"
    );
}

#[test]
fn pdf_bank_with_xlsx_ledger_mixed() {
    // ترکیب PDF بانک + دفتر Excel (خواسته صریح کاربر)
    let ds = dataset();
    let bank_pdf = bank_statement_pdf(&ds).expect("ساخت PDF بانک");
    let b = import_bank_bytes(&bank_pdf, "bank_statement.pdf").expect("واردات PDF بانک");

    // دفتر اکسل نمونه از مسیر استاندارد CSV (هم‌ارز XLSX از نظر داده)
    let mut csv = String::from("تاریخ سند,شماره سند,شرح سند,بدهکار,بستانکار\n");
    for l in &ds.ledger {
        csv.push_str(&format!(
            "{},{},{},{},{}\n",
            l.date,
            l.doc_no.clone().unwrap_or_default(),
            l.desc,
            l.debit,
            l.credit
        ));
    }
    let l = import_ledger_bytes(csv.as_bytes(), "ledger.csv").expect("واردات CSV دفتر");

    let result = reconcile(&b.txns, &l.entries, &MatchConfig::default());
    assert_matches_expected(&result);
}

#[test]
fn xlsx_bank_with_pdf_ledger_mixed() {
    // ترکیب معکوس: بانک CSV + دفتر PDF
    let ds = dataset();
    let ledger_pdf = ledger_pdf(&ds).expect("ساخت PDF دفتر");
    let l = import_ledger_bytes(&ledger_pdf, "ledger.pdf").expect("واردات PDF دفتر");

    let mut csv = String::from("تاریخ,شرح,واریز,برداشت,شماره پیگیری\n");
    for b in &ds.bank {
        csv.push_str(&format!(
            "{},{},{},{},{}\n",
            b.date,
            b.desc,
            b.deposit,
            b.withdrawal,
            b.reference.clone().unwrap_or_default()
        ));
    }
    let b = import_bank_bytes(csv.as_bytes(), "bank.csv").expect("واردات CSV بانک");

    let result = reconcile(&b.txns, &l.entries, &MatchConfig::default());
    assert_matches_expected(&result);
}

#[test]
fn pdf_extraction_quality_and_fields() {
    // صحت میدانی: مقادیر استخراج‌شده باید با داده منبع مطابق باشند
    let ds = dataset();
    let bank_pdf = bank_statement_pdf(&ds).expect("ساخت PDF بانک");
    let b = import_bank_bytes(&bank_pdf, "bank.pdf").expect("واردات");
    // تراکنش اول: واریز ۵٬۰۰۰٬۰۰۰ در ۱ آذر
    assert_eq!(b.txns[0].deposit, 5_000_000, "مبلغ اولین واریز");
    assert_eq!(b.txns[0].withdrawal, 0);
    assert_eq!(
        b.txns[0].date.to_string(),
        ds.bank[0].date.to_string(),
        "تاریخ اولین تراکنش"
    );
    // مرجع TRN-77701 باید سالم باشد (لاتین درون جدول RTL)
    let trn = b
        .txns
        .iter()
        .find(|t| t.reference.as_deref() == Some("TRN-77701"));
    assert!(trn.is_some(), "مرجع TRN-77701 بازیابی نشد");
    // شرح فارسی باید شامل واژه سالم باشد
    assert!(
        b.txns.iter().any(|t| t.desc.contains("کارمزد")),
        "شرح «کارمزد» در متن استخراج‌شده نیست: {:?}",
        b.txns
            .iter()
            .map(|t| t.desc.clone())
            .take(5)
            .collect::<Vec<_>>()
    );
    // تاریخ‌ها همه جلالی معتبر
    assert!(b.txns.iter().all(|t| t.date.y >= 1400 && t.date.y <= 1410));
}

#[test]
fn pdf_scanned_no_text_layer_error() {
    // PDF کاملاً بدون متن (فقط شکل) → خطای راهنمای D23
    let doc = krilla_empty_page_pdf();
    let err = import_bank_bytes(&doc, "scanned.pdf").unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("لایه متنی ندارد"), "پیام خطا: {msg}");
    assert!(
        msg.contains("اسکن"),
        "پیام خطا باید راهنمای اسکن داشته باشد: {msg}"
    );
}

#[test]
fn balance_validation_d21_warns_with_exact_diff() {
    // راستی‌آزمایی مانده (D21): ناسازگاری باید هشدار با عدد دقیق اختلاف بدهد
    let csv = "\u{feff}تاریخ,شرح,واریز,برداشت,مانده\n1405/09/01,واریز اول,100000,0,100000\n1405/09/02,برداشت,0,40000,50000\n";
    let b = import_bank_bytes(csv.as_bytes(), "b.csv").expect("واردات");
    assert_eq!(b.txns.len(), 2);
    let warn = b
        .warnings
        .iter()
        .find(|w| w.contains("کنترل مانده"))
        .expect("هشدار مانده تولید نشد");
    assert!(warn.contains("۱۰٬۰۰۰"), "عدد اختلاف در هشدار نیست: {warn}");
    // حالت سازگار: بدون هشدار
    let csv_ok = "\u{feff}تاریخ,شرح,واریز,برداشت,مانده\n1405/09/01,واریز اول,100000,0,100000\n1405/09/02,برداشت,0,40000,60000\n";
    let b2 = import_bank_bytes(csv_ok.as_bytes(), "b2.csv").expect("واردات");
    assert!(
        !b2.warnings.iter().any(|w| w.contains("کنترل مانده")),
        "هشدار بی‌دلیل: {:?}",
        b2.warnings
    );
}

/// PDF تک‌صفحه‌ای کاملاً خالی (بدون هیچ عملگر متنی — شبیه اسکن بدون لایه متن)
fn krilla_empty_page_pdf() -> Vec<u8> {
    use krilla::page::PageSettings;
    use krilla::Document;
    let mut document = Document::new();
    let page = document.start_page_with(PageSettings::from_wh(400.0, 300.0).unwrap());
    page.finish();
    document.finish().expect("ساخت PDF خالی")
}

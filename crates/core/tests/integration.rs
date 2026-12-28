//! تست‌های یکپارچگی هسته: داده نمونه، استنتاج ستون‌ها، کدگذاری‌ها، موتور تطبیق و سند پیشنهادی.

use mghb_core::import::{import_bank_bytes, import_ledger_bytes, SourceKind};
use mghb_core::matching::{reconcile, MatchConfig};
use mghb_core::persian::similarity;
use mghb_core::sample::{dataset, expected};
use mghb_core::suggest::{default_rules, suggest_entries};

#[test]
fn test_full_dataset_classification() {
    let ds = dataset();
    let exp = expected();
    assert_eq!(ds.bank.len(), exp.bank);
    assert_eq!(ds.ledger.len(), exp.ledger);
    let result = reconcile(&ds.bank, &ds.ledger, &MatchConfig::default());
    let s = &result.stats;
    assert_eq!(s.ref_exact, exp.ref_exact, "مرجع یکسان");
    assert_eq!(s.exact, exp.exact, "دقیق");
    assert_eq!(s.fuzzy, exp.fuzzy, "تقریبی");
    assert_eq!(s.amount_mismatch, exp.amount_mismatch, "مغایرت مبلغ");
    assert_eq!(s.aggregate_b2l, exp.aggregate_b2l, "تجمیعی بانک↔دفتر");
    assert_eq!(s.aggregate_l2b, exp.aggregate_l2b, "تجمیعی معکوس");
    assert_eq!(s.unmatched_bank, exp.unmatched_bank, "بانک باز");
    assert_eq!(s.unmatched_ledger, exp.unmatched_ledger, "دفتر باز");
}

#[test]
fn test_no_double_usage() {
    // هر قلم فقط یک‌بار مصرف می‌شود
    let ds = dataset();
    let result = reconcile(&ds.bank, &ds.ledger, &MatchConfig::default());
    let mut bank_used = vec![false; ds.bank.len()];
    let mut ledger_used = vec![false; ds.ledger.len()];
    for m in &result.matches {
        for &b in &m.bank_ids {
            assert!(!bank_used[b], "bank {b} دوبار مصرف شد");
            bank_used[b] = true;
        }
        for &l in &m.ledger_ids {
            assert!(!ledger_used[l], "ledger {l} دوبار مصرف شد");
            ledger_used[l] = true;
        }
    }
    assert_eq!(
        bank_used.iter().filter(|x| **x).count(),
        ds.bank.len() - result.unmatched_bank.len()
    );
    assert_eq!(
        ledger_used.iter().filter(|x| **x).count(),
        ds.ledger.len() - result.unmatched_ledger.len()
    );
}

#[test]
fn test_aggregate_evidence() {
    let ds = dataset();
    let result = reconcile(&ds.bank, &ds.ledger, &MatchConfig::default());
    let agg = result
        .matches
        .iter()
        .filter(|m| m.kind == mghb_core::models::MatchKind::AggregateBankToLedger)
        .collect::<Vec<_>>();
    assert_eq!(agg.len(), 2);
    // کارمزد: ۱۰ ردیف ۲۵٬۰۰۰ ریالی
    let fee = agg
        .iter()
        .find(|m| m.amount_bank == 250_000)
        .expect("کارمزد تجمیعی");
    assert_eq!(fee.bank_ids.len(), 10);
    assert!(fee
        .evidence
        .iter()
        .any(|e| e.contains("بازه تراکنش‌های بانکی")));
    assert!(fee.evidence.iter().any(|e| e.contains("کارمزد")));
    assert!(fee.confidence >= 72 && fee.confidence <= 90);
    // کارتخوان: ۶ ردیف با جمع ۱۹٬۸۲۰٬۰۰۰
    let pos = agg
        .iter()
        .find(|m| m.amount_bank == 19_820_000)
        .expect("کارتخوان تجمیعی");
    assert_eq!(pos.bank_ids.len(), 6);
    // تجمیعی معکوس: یک تراکنش ↔ سه ثبت
    let rev = result
        .matches
        .iter()
        .find(|m| m.kind == mghb_core::models::MatchKind::AggregateLedgerToBank)
        .expect("تجمیعی معکوس");
    assert_eq!(rev.ledger_ids.len(), 3);
    assert_eq!(rev.amount_bank, 50_000_000);
}

#[test]
fn test_fuzzy_scenario_user_case() {
    // سناریوی کاربر: بانک ۲۳ آذر، دفتر ۲۶ آذر (۳ روز)
    let ds = dataset();
    let result = reconcile(&ds.bank, &ds.ledger, &MatchConfig::default());
    let fz = result
        .matches
        .iter()
        .filter(|m| m.kind == mghb_core::models::MatchKind::Fuzzy)
        .collect::<Vec<_>>();
    assert_eq!(fz.len(), 4);
    let c3 = fz
        .iter()
        .find(|m| m.amount_bank == 6_100_000)
        .expect("سناریوی ۲۳→۲۶");
    assert!(
        c3.evidence.iter().any(|e| e.contains("اختلاف تاریخ 3 روز")),
        "شواهد: {:?}",
        c3.evidence
    );
}

#[test]
fn test_amount_mismatch_suggested_adjustment() {
    let ds = dataset();
    let result = reconcile(&ds.bank, &ds.ledger, &MatchConfig::default());
    let sug = suggest_entries(&result, &default_rules(), &ds.bank, &ds.ledger);
    let exp = expected();
    assert_eq!(sug.len(), exp.suggestions);
    let adjust = sug
        .iter()
        .filter(|s| s.kind == mghb_core::models::SuggestKind::AdjustDiff)
        .count();
    assert_eq!(adjust, 1, "باید یک سند اصلاحی ۵۰٬۰۰۰ ریالی باشد");
    let adj = sug
        .iter()
        .find(|s| s.kind == mghb_core::models::SuggestKind::AdjustDiff)
        .unwrap();
    assert_eq!(adj.amount, 50_000);
    let inv = sug
        .iter()
        .filter(|s| s.kind == mghb_core::models::SuggestKind::InvestigateLedger)
        .count();
    assert_eq!(inv, exp.investigate);
    // ثبت سود سپرده باید قاعده درست را بگیرد
    let interest = sug
        .iter()
        .find(|s| s.amount == 1_250_000)
        .expect("سند سود سپرده");
    assert!(
        interest.credit_account.contains("سود"),
        "got: {}",
        interest.credit_account
    );
    // کارمزد ضمانت‌نامه → کارمزد
    let fee = sug.iter().find(|s| s.amount == 25_000).expect("سند کارمزد");
    assert!(
        fee.debit_account.contains("کارمزد"),
        "got: {}",
        fee.debit_account
    );
}

#[test]
fn test_suggestions_have_full_entry_lines() {
    // «مو به مو»: هر سند باید تاریخ/شرح/دو حساب/مبلغ/منبع/شواهد داشته باشد
    let ds = dataset();
    let result = reconcile(&ds.bank, &ds.ledger, &MatchConfig::default());
    let sug = suggest_entries(&result, &default_rules(), &ds.bank, &ds.ledger);
    for s in &sug {
        assert!(!s.doc_no.is_empty());
        assert!(!s.desc.is_empty());
        assert!(s.amount > 0 || s.kind == mghb_core::models::SuggestKind::InvestigateLedger);
        assert!(!s.source.is_empty());
        assert!(!s.evidence.is_empty());
    }
}

#[test]
fn test_import_bank_csv_with_different_headers() {
    // سرستون‌های متفاوت با نمونه قبلی — استنتاج باید کار کند
    let csv = "تاریخ تراکنش;شرح عملیات;واریزی;برداشتی;مانده\n\
               ۱۴۰۵/۰۹/۰۱;واریز فاکتور شماره ۱۰۱;۱٬۰۰۰٬۰۰۰;۰;۱٬۰۰۰٬۰۰۰\n\
               ۱۴۰۵/۰۹/۰۲;برداشت بابت اجاره;۰;۳۵۰٬۰۰۰;۶۵۰٬۰۰۰\n";
    let parsed = import_bank_bytes(csv.as_bytes(), "bank.csv").expect("واردات بانک");
    assert_eq!(parsed.txns.len(), 2);
    assert_eq!(parsed.mapping.deposit, Some(2));
    assert_eq!(parsed.mapping.withdrawal, Some(3));
    assert_eq!(parsed.mapping.balance, Some(4));
    assert_eq!(parsed.txns[0].deposit, 1_000_000);
    assert_eq!(parsed.txns[1].withdrawal, 350_000);
    // ارقام فارسی تجزیه شده‌اند
    assert_eq!(
        parsed.txns[0].date,
        mghb_core::jalali::JalaliDate::new(1405, 9, 1)
    );
}

#[test]
fn test_import_bank_csv_without_headers() {
    // بدون هیچ سرستونی — فقط از محتوا
    let csv = "1405/09/01,دریافت از مشتری الف,25000000,0\n\
               1405/09/03,برداشت بابت خرید,0,8500000\n\
               1405/09/05,واریز کارتخوان,4200000,0\n";
    let parsed = import_bank_bytes(csv.as_bytes(), "noheader.csv").expect("واردات بدون هدر");
    assert_eq!(parsed.txns.len(), 3);
    assert!(parsed.mapping.header_row.is_none(), "هدر نباید کشف شود");
    assert_eq!(parsed.mapping.date, Some(0));
    assert_eq!(parsed.mapping.deposit, Some(2));
    assert_eq!(parsed.mapping.withdrawal, Some(3));
    assert!(
        parsed
            .mapping
            .rationale
            .iter()
            .any(|r| r.contains("بدون سرستون") || r.contains("محتوا")),
        "دلایل استنتاج باید ثبت شود: {:?}",
        parsed.mapping.rationale
    );
}

#[test]
fn test_import_bank_single_amount_with_direction() {
    let csv = "تاریخ,شرح,مبلغ,نوع\n\
               1405/09/01,واریز مشتری,1500000,بستانکار\n\
               1405/09/02,کارمزد بانکی,25000,بدهکار\n";
    let parsed = import_bank_bytes(csv.as_bytes(), "single.csv").expect("واردات");
    assert_eq!(parsed.txns.len(), 2);
    assert_eq!(parsed.txns[0].deposit, 1_500_000);
    assert_eq!(parsed.txns[1].withdrawal, 25_000);
}

#[test]
fn test_import_cp1256() {
    // فایل با کدگذاری ویندوز-۱۲۵۶ (خروجی رایج نرم‌افزارهای حسابداری ایران).
    // CP1256 ی فارسی ندارد؛ متن واقعی با حروف عربی (ي، ك) نوشته می‌شود.
    let text = "تاريخ,شرح,بستانكار,بدهكار\n1405/09/01,واريز چك,5000000,0\n";
    let (bytes, _, had_err) = encoding_rs::WINDOWS_1256.encode(text);
    assert!(!had_err);
    let parsed = import_bank_bytes(&bytes, "old.csv").expect("واردات CP1256");
    assert_eq!(
        parsed.encoding,
        Some(mghb_core::encoding::Encoding::Windows1256)
    );
    assert_eq!(parsed.txns.len(), 1);
    assert_eq!(parsed.txns[0].deposit, 5_000_000);
    // متن خام با فرم عربی ذخیره می‌شود؛ موتور تطبیق نرمال‌سازی می‌کند
    assert_eq!(parsed.txns[0].desc, "واريز چك");
    assert!(
        parsed
            .warnings
            .iter()
            .any(|w| w.contains("۱۲۵۶") || w.contains("12") || w.contains("1256")),
        "هشدار کدگذاری باید ثبت شود: {:?}",
        parsed.warnings
    );
}

#[test]
fn test_import_ledger_with_doc_numbers() {
    let csv = "تاریخ سند;شماره سند;شرح سند;بدهکار;بستانکار;کد حساب\n\
               1405/09/01;S-100;وصول از مشتری;0;2000000;1101\n\
               1405/09/02;S-101;پرداخت اجاره;450000;0;1101\n";
    let parsed = import_ledger_bytes(csv.as_bytes(), "ledger.csv").expect("واردات دفتر");
    assert_eq!(parsed.entries.len(), 2);
    assert_eq!(parsed.mapping.deposit_or_credit(), Some(4), "ستون بستانکار");
    assert_eq!(parsed.mapping.credit_or_debit(), Some(3), "ستون بدهکار");
    assert_eq!(parsed.entries[0].credit, 2_000_000);
    assert_eq!(parsed.entries[1].debit, 450_000);
    assert_eq!(parsed.entries[0].doc_no.as_deref(), Some("S-100"));
}

#[test]
fn test_xlsx_roundtrip_import() {
    // تولید xlsx با rust_xlsxwriter و واردات با calamine
    use rust_xlsxwriter::Workbook;
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write(0, 0, "تاریخ عملیات").unwrap();
    ws.write(0, 1, "شرح").unwrap();
    ws.write(0, 2, "واریز").unwrap();
    ws.write(0, 3, "برداشت").unwrap();
    ws.write(1, 0, "1405/09/05").unwrap();
    ws.write(1, 1, "واریز شرکت پارس").unwrap();
    ws.write(1, 2, 7_500_000i64).unwrap();
    ws.write(1, 3, 0i64).unwrap();
    ws.write(2, 0, "1405/09/07").unwrap();
    ws.write(2, 1, "کارمزد").unwrap();
    ws.write(2, 2, 0i64).unwrap();
    ws.write(2, 3, 25_000i64).unwrap();
    let buf = wb.save_to_buffer().unwrap();
    let parsed = import_bank_bytes(&buf, "bank.xlsx").expect("واردات xlsx");
    assert_eq!(parsed.txns.len(), 2);
    assert_eq!(parsed.txns[0].deposit, 7_500_000);
    assert_eq!(parsed.txns[1].withdrawal, 25_000);
    assert_eq!(parsed.txns[0].desc, "واریز شرکت پارس");
}

#[test]
fn test_xlsx_date_serial() {
    // سلول تاریخ عددی (سریال اکسل) باید به جلالی تبدیل شود
    use rust_xlsxwriter::Workbook;
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.write(0, 0, "تاریخ").unwrap();
    ws.write(0, 1, "شرح").unwrap();
    ws.write(0, 2, "واریز").unwrap();
    ws.write(0, 3, "برداشت").unwrap();
    // 1405/09/05 = ? سریال معادل 2026-11-26
    let j = mghb_core::jalali::JalaliDate::new(1405, 9, 5);
    let serial = j.to_excel_serial();
    ws.write(1, 0, serial).unwrap();
    ws.write(1, 1, "تست سریال").unwrap();
    ws.write(1, 2, 1000i64).unwrap();
    ws.write(1, 3, 0i64).unwrap();
    let buf = wb.save_to_buffer().unwrap();
    let parsed = import_bank_bytes(&buf, "serial.xlsx").expect("واردات");
    assert_eq!(parsed.txns[0].date, j);
}

#[test]
fn test_similarity_thresholds() {
    assert!(
        similarity(
            "دریافت از مشتری - فاکتور 1000",
            "وصول مطالبات مشتری فاکتور 1000"
        ) >= 0.3
    );
}

#[test]
fn test_kind_source_detection_unused() {
    // اطمینان از اینکه SourceKind فقط در detect استفاده می‌شود و خطا نمی‌سازد
    let _ = SourceKind::Bank;
}

#[test]
fn test_aggregate_with_user_date_gap() {
    // ثبت تجمیعی چند روز بعد از آخرین تراکنش بانکی — خواسته صریح کاربر
    use mghb_core::jalali::JalaliDate;
    use mghb_core::models::{BankTxn, LedgerEntry};
    let bank = vec![
        BankTxn {
            id: 0,
            date: JalaliDate::new(1405, 8, 23),
            desc: "واریز مشتری ۱".into(),
            deposit: 4_000_000,
            withdrawal: 0,
            reference: None,
            balance: None,
            warnings: vec![],
        },
        BankTxn {
            id: 1,
            date: JalaliDate::new(1405, 8, 24),
            desc: "واریز مشتری ۲".into(),
            deposit: 6_500_000,
            withdrawal: 0,
            reference: None,
            balance: None,
            warnings: vec![],
        },
    ];
    let ledger = vec![LedgerEntry {
        id: 0,
        date: JalaliDate::new(1405, 8, 26),
        doc_no: None,
        desc: "وصول تجمیعی مطالبات مشتریان".into(),
        debit: 0,
        credit: 10_500_000,
        account: None,
        warnings: vec![],
    }];
    let cfg = MatchConfig {
        aggregate_back_days: 45,
        ..Default::default()
    };
    let r = reconcile(&bank, &ledger, &cfg);
    assert_eq!(
        r.stats.aggregate_b2l, 1,
        "باید تجمیعی شناسایی شود: {:?}",
        r.matches
    );
    assert!(r.unmatched_bank.is_empty());
    assert!(r.unmatched_ledger.is_empty());
}

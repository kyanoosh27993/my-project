//! داده نمونه واقع‌نما — مبنای تست یکپارچگی و فایل‌های نمونه CLI.
//!
//! سناریو: آذر ۱۴۰۵ — شامل تطبیق دقیق، مرجع‌دار، تقریبی با اختلاف تاریخ
//! (۲۳→۲۶)، ثبت تجمیعی کارمزد ۱۰ روزه، تجمیعی کارتخوان، تجمیعی معکوس،
//! مغایرت مبلغی با مرجع یکسان و اقلام باز دو طرف.

use crate::jalali::JalaliDate;
use crate::models::{BankTxn, LedgerEntry};

pub struct SampleDataset {
    pub bank: Vec<BankTxn>,
    pub ledger: Vec<LedgerEntry>,
}

#[allow(clippy::too_many_arguments)]
fn bank_row(
    id: usize,
    y: i32,
    m: u8,
    d: u8,
    desc: &str,
    deposit: i64,
    withdrawal: i64,
    reference: Option<&str>,
) -> BankTxn {
    BankTxn {
        id,
        date: JalaliDate::new(y, m, d),
        desc: desc.to_string(),
        deposit,
        withdrawal,
        reference: reference.map(String::from),
        balance: None,
        warnings: Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)]
fn ledger_row(
    id: usize,
    y: i32,
    m: u8,
    d: u8,
    doc: Option<&str>,
    desc: &str,
    debit: i64,
    credit: i64,
) -> LedgerEntry {
    LedgerEntry {
        id,
        date: JalaliDate::new(y, m, d),
        doc_no: doc.map(String::from),
        desc: desc.to_string(),
        debit,
        credit,
        account: Some("1101 - حساب بانک".to_string()),
        warnings: Vec::new(),
    }
}

pub fn dataset() -> SampleDataset {
    let mut bank = Vec::new();
    let mut ledger = Vec::new();
    let (y, m) = (1405, 9);

    // A) ۲۰ تطبیق دقیق — مبالغ یکتا
    for i in 0..20u32 {
        let amount = 5_000_000 + (i as i64) * 1_230_000;
        let day = 1 + i as u8;
        if i % 2 == 0 {
            bank.push(bank_row(
                bank.len(),
                y,
                m,
                day,
                &format!("دریافت از مشتری - فاکتور {}", 1000 + i),
                amount,
                0,
                None,
            ));
            ledger.push(ledger_row(
                ledger.len(),
                y,
                m,
                day,
                None,
                &format!("وصول مطالبات مشتری فاکتور {}", 1000 + i),
                0,
                amount,
            ));
        } else {
            bank.push(bank_row(
                bank.len(),
                y,
                m,
                day,
                &format!("برداشت بابت خرید مواد {}", 2000 + i),
                0,
                amount,
                None,
            ));
            ledger.push(ledger_row(
                ledger.len(),
                y,
                m,
                day,
                None,
                &format!("پرداخت به تأمین‌کننده شماره {}", 2000 + i),
                amount,
                0,
            ));
        }
    }

    // B) ۲ تطبیق با شماره مرجع
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        21,
        "انتقال وجه شبا از بانک سامان",
        9_450_000,
        0,
        Some("TRN-77701"),
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        21,
        Some("TRN-77701"),
        "دریافت حواله مشتری",
        0,
        9_450_000,
    ));
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        22,
        "انتقال وجه به حساب جاری",
        0,
        3_300_000,
        Some("TRN-77702"),
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        22,
        Some("TRN-77702"),
        "پرداخت حواله تأمین‌کننده",
        3_300_000,
        0,
    ));

    // C) ۴ تطبیق تقریبی با اختلاف تاریخ ۱ تا ۳ روز
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        23,
        "واریز فروشگاه الف",
        15_750_000,
        0,
        None,
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        24,
        None,
        "وصول فروش فروشگاه الف",
        0,
        15_750_000,
    ));
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        25,
        "واریز از شرکت ب",
        8_200_000,
        0,
        None,
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        27,
        None,
        "دریافت از شرکت ب",
        0,
        8_200_000,
    ));
    // سناریوی کاربر: عملیات بانکی ۲۳، ثبت دفتری ۲۶
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        23,
        "انتقال به بانک ملی",
        0,
        6_100_000,
        None,
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        26,
        None,
        "حواله به بانک ملی",
        6_100_000,
        0,
    ));
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        26,
        "پرداخت حقوق آبان",
        0,
        2_750_000,
        None,
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        28,
        None,
        "پرداخت حقوق کارکنان آبان",
        2_750_000,
        0,
    ));

    // D) مغایرت مبلغی با مرجع یکسان
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        29,
        "واریز فاکتور ۴۴۵۵",
        2_500_000,
        0,
        Some("TRN-9901"),
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        29,
        Some("TRN-9901"),
        "وصول فاکتور ۴۴۵۵",
        0,
        2_450_000,
    ));

    // E) ثبت تجمیعی کارمزد: ۱۰ تراکنش بانکی ۲۵٬۰۰۰ ریالی ↔ یک ثبت ۲۵۰٬۰۰۰ ریالی
    for day in 1..=10u8 {
        bank.push(bank_row(
            bank.len(),
            y,
            m,
            day,
            "کارمزد انتقال وجه",
            0,
            25_000,
            None,
        ));
    }
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        10,
        None,
        "کارمزد بانکی نیمه اول آذر",
        250_000,
        0,
    ));

    // E2) ثبت تجمیعی کارتخوان: ۶ واریز پراکنده ↔ یک ثبت
    for (day, amount) in [
        (3u8, 3_180_000i64),
        (5, 2_450_000),
        (8, 5_120_000),
        (11, 1_870_000),
        (15, 4_260_000),
        (17, 2_940_000),
    ] {
        bank.push(bank_row(
            bank.len(),
            y,
            m,
            day,
            "واریز کارتخوان فروش",
            amount,
            0,
            None,
        ));
    }
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        17,
        None,
        "وصول کارتخوان فروشگاهی",
        0,
        19_820_000,
    ));

    // F) تجمیعی معکوس: یک برداشت بانکی ۵۰ میلیون ↔ سه ثبت دفتری همان روز
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        20,
        "انتقال بابت وجوه قانونی",
        0,
        50_000_000,
        None,
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        20,
        None,
        "پرداخت تأمین اجتماعی",
        20_000_000,
        0,
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        20,
        None,
        "پرداخت مالیات بر ارزش افزوده",
        18_000_000,
        0,
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        20,
        None,
        "پرداخت عوارض شهرداری",
        12_000_000,
        0,
    ));

    // G) ۳ تراکنش بانکی باز (بدون ثبت)
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        25,
        "واریز سود سپرده",
        1_250_000,
        0,
        None,
    ));
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        29,
        "کارمزد صدور ضمانت‌نامه",
        0,
        25_000,
        None,
    ));
    bank.push(bank_row(
        bank.len(),
        y,
        m,
        27,
        "واریز از حساب ناشناس",
        8_000_000,
        0,
        None,
    ));

    // H) ۲ ثبت دفتری بی‌مبنا
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        26,
        None,
        "ثبت دستی بدون مبنای بانکی",
        0,
        15_000_000,
    ));
    ledger.push(ledger_row(
        ledger.len(),
        y,
        m,
        24,
        None,
        "حواله تکراری",
        4_000_000,
        0,
    ));

    SampleDataset { bank, ledger }
}

/// انتظارات تست — هر انحراف یعنی خطای موتور
pub struct ExpectedCounts {
    pub bank: usize,
    pub ledger: usize,
    pub ref_exact: usize,
    pub exact: usize,
    pub fuzzy: usize,
    pub amount_mismatch: usize,
    pub aggregate_b2l: usize,
    pub aggregate_l2b: usize,
    pub unmatched_bank: usize,
    pub unmatched_ledger: usize,
    pub suggestions: usize,
    pub investigate: usize,
}

pub fn expected() -> ExpectedCounts {
    ExpectedCounts {
        bank: 47,
        ledger: 34,
        ref_exact: 2,
        exact: 20,
        fuzzy: 4,
        amount_mismatch: 1,
        aggregate_b2l: 2,
        aggregate_l2b: 1,
        unmatched_bank: 3,
        unmatched_ledger: 2,
        suggestions: 6,
        investigate: 2,
    }
}

/// متن CSV گردش حساب از تراکنش‌ها (برای نمونهٔ «فایل اسکن‌شده» و آزمون‌ها) — ارقام فارسی
pub fn bank_csv(txns: &[crate::models::BankTxn]) -> String {
    use crate::persian::{format_number, to_persian_digits};
    let mut s = String::from("تاریخ,شرح,واریز,برداشت,مانده,شماره مرجع\n");
    for t in txns {
        let d = |v: i64| {
            if v == 0 {
                String::new()
            } else {
                format_number(v, true)
            }
        };
        let date = to_persian_digits(&format!("{:04}/{:02}/{:02}", t.date.y, t.date.m, t.date.d));
        s.push_str(&format!(
            "{},{},{},{},{},{}\n",
            date,
            t.desc,
            d(t.deposit),
            d(t.withdrawal),
            t.balance
                .map(|b| format_number(b, true))
                .unwrap_or_default(),
            t.reference.clone().unwrap_or_default()
        ));
    }
    s
}

/// متن CSV دفتر روزنامه از ثبت‌ها
pub fn ledger_csv(entries: &[crate::models::LedgerEntry]) -> String {
    use crate::persian::{format_number, to_persian_digits};
    let mut s = String::from("تاریخ,شماره سند,شرح,بدهکار,بستانکار,کد حساب\n");
    for e in entries {
        let d = |v: i64| {
            if v == 0 {
                String::new()
            } else {
                format_number(v, true)
            }
        };
        let date = to_persian_digits(&format!("{:04}/{:02}/{:02}", e.date.y, e.date.m, e.date.d));
        s.push_str(&format!(
            "{},{},{},{},{},{}\n",
            date,
            e.doc_no.clone().unwrap_or_default(),
            e.desc,
            d(e.debit),
            d(e.credit),
            e.account.clone().unwrap_or_default()
        ));
    }
    s
}

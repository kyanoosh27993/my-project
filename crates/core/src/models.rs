//! مدل داده اصلی مغایرت‌گیری — مبالغ بر حسب ریال با `i64` (مصوبه D4).

use serde::{Deserialize, Serialize};

use crate::jalali::JalaliDate;

/// یک تراکنش گردش حساب بانکی (پس از نرمال‌سازی).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BankTxn {
    pub id: usize,
    pub date: JalaliDate,
    pub desc: String,
    /// واریز (بستانکار بانک) به ریال
    pub deposit: i64,
    /// برداشت (بدهکار بانک) به ریال
    pub withdrawal: i64,
    pub reference: Option<String>,
    pub balance: Option<i64>,
    pub warnings: Vec<String>,
}

impl BankTxn {
    pub fn amount(&self) -> i64 {
        if self.withdrawal > 0 {
            self.withdrawal
        } else {
            self.deposit
        }
    }
    pub fn side(&self) -> Side {
        if self.withdrawal > 0 {
            Side::Withdrawal
        } else {
            Side::Deposit
        }
    }
}

/// یک ردیف گردش حساب ثبت‌شده در سیستم حسابداری (معین بانک).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LedgerEntry {
    pub id: usize,
    pub date: JalaliDate,
    pub doc_no: Option<String>,
    pub desc: String,
    /// بدهکار به ریال
    pub debit: i64,
    /// بستانکار به ریال
    pub credit: i64,
    pub account: Option<String>,
    pub warnings: Vec<String>,
}

impl LedgerEntry {
    pub fn amount(&self) -> i64 {
        if self.debit > 0 {
            self.debit
        } else {
            self.credit
        }
    }
    pub fn side(&self) -> Side {
        if self.debit > 0 {
            Side::Debit
        } else {
            Side::Credit
        }
    }
}

/// جهت‌گیری مبالغ (بانک/دفتر).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    /// بانک: برداشت / دفتر: بدهکار
    Withdrawal,
    /// بانک: واریز / دفتر: بستانکار
    Deposit,
    Debit,
    Credit,
}

/// نوع تطبیق شناسایی‌شده.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchKind {
    /// مرجع یکسان + مبلغ برابر
    RefExact,
    /// مبلغ برابر + تاریخ برابر
    Exact,
    /// مبلغ برابر + اختلاف تاریخ در پنجره + شباهت شرح
    Fuzzy,
    /// مجموع N تراکنش بانکی ↔ ۱ ثبت دفتری
    AggregateBankToLedger,
    /// ۱ تراکنش بانکی ↔ مجموع N ثبت دفتری
    AggregateLedgerToBank,
    /// مرجع یکسان با مبلغ متفاوت، یا اختلاف جزئی مبلغ
    AmountMismatch,
}

impl MatchKind {
    pub fn label_fa(&self) -> &'static str {
        match self {
            MatchKind::RefExact => "تطبیق دقیق با شماره مرجع",
            MatchKind::Exact => "تطبیق دقیق مبلغ و تاریخ",
            MatchKind::Fuzzy => "تطبیق تقریبی (اختلاف تاریخ/شرح)",
            MatchKind::AggregateBankToLedger => "ثبت تجمیعی (چند تراکنش بانکی ↔ یک ثبت)",
            MatchKind::AggregateLedgerToBank => "ثبت تجمیعی معکوس (یک تراکنش بانکی ↔ چند ثبت)",
            MatchKind::AmountMismatch => "مغایرت مبلغ (نیازمند ثبت اصلاحی)",
        }
    }
}

/// یک تطبیق — با «شواهد» فارسی برای حسابرسی‌پذیری (مصوبه D3).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Match {
    pub kind: MatchKind,
    pub bank_ids: Vec<usize>,
    pub ledger_ids: Vec<usize>,
    /// ۰ تا ۱۰۰
    pub confidence: u8,
    pub evidence: Vec<String>,
    pub amount_bank: i64,
    pub amount_ledger: i64,
    /// اختلاف مبلغ بانک منهای دفتر (در انواع تجمیعی صفر)
    pub amount_diff: i64,
}

/// آمار کل نتیجه.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Stats {
    pub bank_total: usize,
    pub ledger_total: usize,
    pub ref_exact: usize,
    pub exact: usize,
    pub fuzzy: usize,
    pub aggregate_b2l: usize,
    pub aggregate_l2b: usize,
    pub amount_mismatch: usize,
    pub unmatched_bank: usize,
    pub unmatched_ledger: usize,
    pub sum_unmatched_bank_deposit: i64,
    pub sum_unmatched_bank_withdrawal: i64,
    pub sum_unmatched_ledger_debit: i64,
    pub sum_unmatched_ledger_credit: i64,
    /// درصد پوشش تراکنش‌های بانکی
    pub bank_coverage_pct: f32,
}

impl Stats {
    pub fn total_matched_bank(&self) -> usize {
        self.ref_exact + self.exact + self.fuzzy + self.aggregate_b2l + self.amount_mismatch
    }
}

/// نتیجه کامل مغایرت‌گیری.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ReconciliationResult {
    pub matches: Vec<Match>,
    pub unmatched_bank: Vec<BankTxn>,
    pub unmatched_ledger: Vec<LedgerEntry>,
    pub stats: Stats,
}

impl ReconciliationResult {
    pub fn match_kind_count(&self, kind: MatchKind) -> usize {
        self.matches.iter().filter(|m| m.kind == kind).count()
    }
}

/// نوع سند پیشنهادی.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SuggestKind {
    /// ثبت برای تراکنش بانکی بدون ثبت دفتری
    BookBankTxn,
    /// سند اصلاحی اختلاف مبلغ
    AdjustDiff,
    /// توصیه بررسی ثبت بی‌مبنای دفتری
    InvestigateLedger,
}

impl SuggestKind {
    pub fn label_fa(&self) -> &'static str {
        match self {
            SuggestKind::BookBankTxn => "ثبت جدید بانکی",
            SuggestKind::AdjustDiff => "سند اصلاحی اختلاف مبلغ",
            SuggestKind::InvestigateLedger => "بررسی ثبت بی‌مبنا",
        }
    }
}

/// یک سند پیشنهادی کامل و مو‌به‌مو (ثابت ۱۲ پرامپت اصلی).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SuggestedEntry {
    pub date: JalaliDate,
    pub doc_no: String,
    pub desc: String,
    pub debit_account: String,
    pub credit_account: String,
    pub amount: i64,
    /// منبع: کدام قلم مغایرت
    pub source: String,
    pub evidence: Vec<String>,
    pub confidence: u8,
    pub kind: SuggestKind,
}

//! مولد سند پیشنهادی مو‌به‌مو برای مغایرت‌های باز (ثابت ۱۲ پرامپت اصلی).
//!
//! قواعد پیش‌فرض قابل ویرایش؛ برای هر قلم باز بهترین قاعده با بیشترین برخورد کلیدواژه انتخاب می‌شود.

use serde::{Deserialize, Serialize};

use crate::models::{
    BankTxn, LedgerEntry, MatchKind, ReconciliationResult, SuggestKind, SuggestedEntry,
};
use crate::persian::{format_number, normalize_text};

/// یک قاعده پیشنهاد سند
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SuggestRule {
    pub id: String,
    pub keywords: Vec<String>,
    /// حساب‌ها برای تراکنش برداشت بانکی: (بدهکار، بستانکار)
    pub on_withdrawal: (String, String),
    /// حساب‌ها برای تراکنش واریز بانکی: (بدهکار، بستانکار)
    pub on_deposit: (String, String),
}

/// قواعد پیش‌فرض مطابق عرف حسابداری ایران (قابل ویرایش در GUI)
pub fn default_rules() -> Vec<SuggestRule> {
    vec![
        SuggestRule {
            id: "bank_fee".into(),
            keywords: vec![
                "کارمزد".into(),
                "هزینه بانکی".into(),
                "حق البر".into(),
                "حق‌البر".into(),
            ],
            on_withdrawal: ("هزینه کارمزد بانکی".into(), "حساب بانک".into()),
            on_deposit: ("حساب بانک".into(), "هزینه کارمزد بانکی (برگشت)".into()),
        },
        SuggestRule {
            id: "tax_duty".into(),
            keywords: vec![
                "مالیات".into(),
                "عوارض".into(),
                "ارزش افزوده".into(),
                "سوشا".into(),
            ],
            on_withdrawal: ("هزینه مالیات و عوارض پرداختی".into(), "حساب بانک".into()),
            on_deposit: ("حساب بانک".into(), "درآمد مالیات و عوارض".into()),
        },
        SuggestRule {
            id: "interest_income".into(),
            keywords: vec![
                "سود سپرده".into(),
                "سود سرمایه".into(),
                "سود بانکی".into(),
                "سود".into(),
            ],
            on_withdrawal: ("هزینه سود تسهیلات بانکی".into(), "حساب بانک".into()),
            on_deposit: ("حساب بانک".into(), "درآمد سود سپرده بانکی".into()),
        },
        SuggestRule {
            id: "pos".into(),
            keywords: vec![
                "کارتخوان".into(),
                "pos".into(),
                "شاپرک".into(),
                "دربگاه".into(),
            ],
            on_withdrawal: ("هزینه خدمات کارتخوان".into(), "حساب بانک".into()),
            on_deposit: ("حساب بانک".into(), "درآمد فروش کارتخوان".into()),
        },
        SuggestRule {
            id: "transfer".into(),
            keywords: vec![
                "انتقال".into(),
                "حواله".into(),
                "شبا".into(),
                "پایا".into(),
                "ساتنا".into(),
            ],
            on_withdrawal: ("حساب بانک مقصد".into(), "حساب بانک".into()),
            on_deposit: ("حساب بانک".into(), "حساب بانک مبدأ".into()),
        },
        SuggestRule {
            id: "customer".into(),
            keywords: vec![
                "وصول".into(),
                "مشتری".into(),
                "چک".into(),
                "فاکتور".into(),
                "مطالبات".into(),
                "دریافت از".into(),
            ],
            on_withdrawal: ("حساب‌های پرداختنی تأمین‌کنندگان".into(), "حساب بانک".into()),
            on_deposit: ("حساب بانک".into(), "حساب‌های دریافتنی مشتریان".into()),
        },
        SuggestRule {
            id: "salary".into(),
            keywords: vec!["حقوق".into(), "دستمزد".into(), "پرسنل".into()],
            on_withdrawal: ("هزینه حقوق و دستمزد".into(), "حساب بانک".into()),
            on_deposit: ("حساب بانک".into(), "بازپرداخت حقوق".into()),
        },
        SuggestRule {
            id: "cash".into(),
            keywords: vec![
                "برداشت نقدی".into(),
                "صندوق".into(),
                "تنخواه".into(),
                "بانکداری اینترنتی".into(),
            ],
            on_withdrawal: ("تنخواه / صندوق".into(), "حساب بانک".into()),
            on_deposit: ("حساب بانک".into(), "تنخواه / صندوق".into()),
        },
        // قاعده پیش‌فرض (بدون کلیدواژه) — همیشه در دسترس
        SuggestRule {
            id: "suspense".into(),
            keywords: vec![],
            on_withdrawal: ("حساب متفرقه - نیازمند شناسایی".into(), "حساب بانک".into()),
            on_deposit: ("حساب بانک".into(), "حساب متفرقه - نیازمند شناسایی".into()),
        },
    ]
}

fn best_rule<'a>(desc: &str, rules: &'a [SuggestRule]) -> (&'a SuggestRule, usize) {
    let norm = normalize_text(desc).to_lowercase();
    let mut best: Option<(&SuggestRule, usize)> = None;
    for r in rules {
        if r.id == "suspense" {
            continue;
        }
        let hits = r
            .keywords
            .iter()
            .filter(|k| norm.contains(normalize_text(k).to_lowercase().as_str()))
            .count();
        if hits > 0 && best.map(|(_, bh)| hits > bh).unwrap_or(true) {
            best = Some((r, hits));
        }
    }
    match best {
        Some((r, h)) => (r, h),
        None => (
            rules
                .iter()
                .find(|r| r.id == "suspense")
                .expect("قاعده پیش‌فرض وجود دارد"),
            0,
        ),
    }
}

/// تولید سندهای پیشنهادی برای کل نتیجه
pub fn suggest_entries(
    result: &ReconciliationResult,
    rules: &[SuggestRule],
    bank: &[BankTxn],
    _ledger: &[LedgerEntry],
) -> Vec<SuggestedEntry> {
    let mut out = Vec::new();
    let mut counter = 1usize;

    // ۱) تراکنش‌های بانکی بدون ثبت دفتری → ثبت جدید
    for b in &result.unmatched_bank {
        let (rule, hits) = best_rule(&b.desc, rules);
        let (debit, credit) = if b.withdrawal > 0 {
            rule.on_withdrawal.clone()
        } else {
            rule.on_deposit.clone()
        };
        let amount = b.amount();
        let mut evidence = vec![
            format!(
                "تراکنش بانکی بدون هیچ ثبت دفتری معادل: {} ریال مورخ {} «{}»",
                format_number(amount, false),
                b.date.to_string(),
                b.desc
            ),
            format!("قاعده انتخابی «{}» با {} برخورد کلیدواژه", rule.id, hits),
        ];
        evidence.extend(b.warnings.iter().cloned());
        out.push(SuggestedEntry {
            date: b.date,
            doc_no: format!("پیشنهادی-{:03}", counter),
            desc: format!("ثبت مغایرت بانکی: {}", b.desc),
            debit_account: debit,
            credit_account: credit,
            amount,
            source: format!("بانک، ردیف {}", b.id + 1),
            evidence,
            confidence: if hits > 0 { 85 } else { 50 },
            kind: SuggestKind::BookBankTxn,
        });
        counter += 1;
    }

    // ۲) مغایرت‌های مبلغی → سند اصلاحی به مبلغ اختلاف
    for m in &result.matches {
        if m.kind != MatchKind::AmountMismatch || m.amount_diff == 0 {
            continue;
        }
        let b = m.bank_ids.first().and_then(|i| bank.get(*i));
        let Some(b) = b else { continue };
        let (rule, _) = best_rule(&b.desc, rules);
        let diff = m.amount_diff.abs();
        let (debit, credit) = if m.amount_diff > 0 {
            // بانک بیشتر نشان می‌دهد؛ ثبت مکمل لازم است
            if b.deposit > 0 {
                ("حساب بانک".to_string(), rule.on_deposit.1.clone())
            } else {
                (rule.on_withdrawal.0.clone(), "حساب بانک".to_string())
            }
        } else {
            // بانک کمتر نشان می‌دهد؛ ثبت معکوس
            if b.deposit > 0 {
                (rule.on_deposit.1.clone(), "حساب بانک".to_string())
            } else {
                ("حساب بانک".to_string(), rule.on_withdrawal.0.clone())
            }
        };
        out.push(SuggestedEntry {
            date: b.date,
            doc_no: format!("پیشنهادی-{:03}", counter),
            desc: format!("سند اصلاحی اختلاف مبلغ مغایرت: {}", b.desc),
            debit_account: debit,
            credit_account: credit,
            amount: diff,
            source: format!(
                "مغایرت مبلغ بانک ردیف {} ↔ دفتر {}",
                b.id + 1,
                m.ledger_ids.first().map(|i| i + 1).unwrap_or(0)
            ),
            evidence: m.evidence.clone(),
            confidence: 60,
            kind: SuggestKind::AdjustDiff,
        });
        counter += 1;
    }

    // ۳) ثبت‌های دفتری بدون مبنای بانکی → توصیه بررسی
    for l in &result.unmatched_ledger {
        out.push(SuggestedEntry {
            date: l.date,
            doc_no: format!("پیشنهادی-{:03}", counter),
            desc: format!("بررسی ثبت بی‌مبنای بانکی: {}", l.desc),
            debit_account: "—".into(),
            credit_account: "—".into(),
            amount: l.amount(),
            source: format!("دفتر، سند/ردیف {}", l.id + 1),
            evidence: vec![
                format!(
                    "ثبت {} ریال مورخ {} «{}» در دفاتر وجود دارد ولی هیچ تراکنش بانکی معادلی (حتی تجمیعی) یافت نشد",
                    format_number(l.amount(), false),
                    l.date.to_string(),
                    l.desc
                ),
                "توصیه: سند از نظر تاریخ، مبلغ و شماره سند بررسی و در صورت تکرار/اشتباه اصلاح شود".into(),
            ],
            confidence: 40,
            kind: SuggestKind::InvestigateLedger,
        });
        counter += 1;
    }

    out
}

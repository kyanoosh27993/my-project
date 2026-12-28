//! پروژه مغایرت‌گیری: کل وضعیت قابل ذخیره/بارگذاری (مصوبه D11 — آفلاین، JSON).

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::jalali::{today_jalali, JalaliDate};
use crate::matching::MatchConfig;
use crate::models::{BankTxn, LedgerEntry, ReconciliationResult, SuggestedEntry};
use crate::scan::ScannedFile;
use crate::suggest::SuggestRule;

/// نسخهٔ قالب پروژه: ۲ = با فایل‌های اسکن‌شده (بازبینی/ویرایش سلول)
pub const PROJECT_FORMAT_VERSION: u32 = 2;

fn default_format_version() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    /// نسخه قالب پروژه
    #[serde(default = "default_format_version")]
    pub format_version: u32,
    pub name: String,
    pub created: JalaliDate,
    pub bank_source: String,
    pub ledger_source: String,
    pub config: MatchConfig,
    pub rules: Vec<SuggestRule>,
    pub bank_txns: Vec<BankTxn>,
    pub ledger_entries: Vec<LedgerEntry>,
    pub result: Option<ReconciliationResult>,
    pub suggestions: Vec<SuggestedEntry>,
    /// فایل‌های اسکن‌شده با بازبینی و ویرایش (موج ۲ب) — در فایل‌های قدیمی وجود ندارد
    #[serde(default)]
    pub scanned: Vec<ScannedFile>,
}

impl Project {
    pub fn new(name: &str) -> Self {
        Project {
            format_version: PROJECT_FORMAT_VERSION,
            name: name.to_string(),
            created: today_jalali(),
            bank_source: String::new(),
            ledger_source: String::new(),
            config: MatchConfig::default(),
            rules: crate::suggest::default_rules(),
            bank_txns: Vec::new(),
            ledger_entries: Vec::new(),
            result: None,
            suggestions: Vec::new(),
            scanned: Vec::new(),
        }
    }

    /// همهٔ فایل‌های اسکن‌شده → تراکنش‌های بانکی و ثبت‌های دفتر (فقط ردیف‌های آماده).
    /// شماره‌گذاری id از نو انجام می‌شود تا چند فایل با هم تداخل نکنند.
    pub fn sync_from_scanned(&mut self) {
        use crate::scan::{to_bank_txns, to_ledger_entries, SourceKind};
        self.bank_txns.clear();
        self.ledger_entries.clear();
        for f in &self.scanned {
            match f.kind {
                SourceKind::Bank => {
                    for mut t in to_bank_txns(f) {
                        t.id = self.bank_txns.len();
                        self.bank_txns.push(t);
                    }
                }
                SourceKind::Ledger => {
                    for mut e in to_ledger_entries(f) {
                        e.id = self.ledger_entries.len();
                        self.ledger_entries.push(e);
                    }
                }
            }
        }
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    pub fn load_from(path: &Path) -> Result<Project, String> {
        let json = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matching::reconcile;
    use crate::suggest::{default_rules, suggest_entries};

    #[test]
    fn test_project_save_load_roundtrip() {
        let ds = crate::sample::dataset();
        let mut p = Project::new("تست پروژه");
        p.bank_txns = ds.bank;
        p.ledger_entries = ds.ledger;
        let cfg = p.config.clone();
        p.result = Some(reconcile(&p.bank_txns, &p.ledger_entries, &cfg));
        p.suggestions = suggest_entries(
            p.result.as_ref().unwrap(),
            &default_rules(),
            &p.bank_txns,
            &p.ledger_entries,
        );
        let path = std::env::temp_dir().join(format!("mghb-test-{}.json", std::process::id()));
        p.save_to(&path).expect("ذخیره پروژه");
        let loaded = Project::load_from(&path).expect("بارگذاری پروژه");
        assert_eq!(loaded.bank_txns.len(), p.bank_txns.len());
        assert_eq!(loaded.result, p.result);
        assert_eq!(loaded.suggestions.len(), p.suggestions.len());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn old_project_without_scanned_field_loads_and_v1_json_is_upgraded() {
        // پروژهٔ نسخهٔ ۱ (بدون «scanned») باید بدون خطا بارگذاری شود
        let old = r#"{"format_version":1,"name":"قدیمی","created":{"y":1403,"m":1,"d":1},"bank_source":"","ledger_source":"","config":{},"rules":[],"bank_txns":[],"ledger_entries":[],"result":null,"suggestions":[]}"#;
        let dir = std::env::temp_dir();
        let path = dir.join(format!("mghb-old-{}.json", std::process::id()));
        std::fs::write(&path, old).unwrap();
        let p = Project::load_from(&path).expect("بارگذاری پروژهٔ قدیمی");
        assert!(p.scanned.is_empty());
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn sync_from_scanned_builds_txns_with_fresh_ids() {
        use crate::scan::{scan_bytes, SourceKind};
        let csv1 = "تاریخ,شرح,واریز,برداشت\n۱۴۰۳/۰۵/۱۲,الف,۱۰۰۰,,\n۱۴۰۳/۰۵/۱۳,ب,۲۰۰۰,,\n";
        let csv2 = "تاریخ,شرح,واریز,برداشت\n۱۴۰۳/۰۵/۱۴,ج,۳۰۰۰,,\n";
        let mut p = Project::new("p");
        p.scanned
            .push(scan_bytes(SourceKind::Bank, csv1.as_bytes(), "a.csv").unwrap());
        p.scanned
            .push(scan_bytes(SourceKind::Bank, csv2.as_bytes(), "b.csv").unwrap());
        p.sync_from_scanned();
        assert_eq!(p.bank_txns.len(), 3);
        assert_eq!(
            p.bank_txns.iter().map(|t| t.id).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        assert_eq!(p.bank_txns[2].deposit, 3000);
        assert_eq!(p.bank_txns[0].date.to_persian_string(), "۱۴۰۳/۰۵/۱۲");
    }
}

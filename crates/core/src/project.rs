//! پروژه مغایرت‌گیری: کل وضعیت قابل ذخیره/بارگذاری (مصوبه D11 — آفلاین، JSON).

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::jalali::{today_jalali, JalaliDate};
use crate::matching::MatchConfig;
use crate::models::{BankTxn, LedgerEntry, ReconciliationResult, SuggestedEntry};
use crate::suggest::SuggestRule;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    /// نسخه قالب پروژه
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
}

impl Project {
    pub fn new(name: &str) -> Self {
        Project {
            format_version: 1,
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
        p.suggestions = suggest_entries(p.result.as_ref().unwrap(), &default_rules(), &p.bank_txns, &p.ledger_entries);
        let path = std::env::temp_dir().join(format!("mghb-test-{}.json", std::process::id()));
        p.save_to(&path).expect("ذخیره پروژه");
        let loaded = Project::load_from(&path).expect("بارگذاری پروژه");
        assert_eq!(loaded.bank_txns.len(), p.bank_txns.len());
        assert_eq!(loaded.result, p.result);
        assert_eq!(loaded.suggestions.len(), p.suggestions.len());
        std::fs::remove_file(&path).ok();
    }
}

//! موتور تطبیق ۵ گذر با اطمینان و شواهد فارسی (مصوبات D3، D8، D9).
//!
//! گذرها به‌ترتیب: RefExact → Exact → Fuzzy → AmountMismatch → Aggregate (دو جهت).
//! هر قلم فقط یک‌بار مصرف می‌شود؛ هر تطبیق شواهد مستند دارد.

use serde::{Deserialize, Serialize};

use crate::jalali::JalaliDate;
use crate::models::{BankTxn, LedgerEntry, Match, MatchKind, ReconciliationResult, Side, Stats};
use crate::persian::{format_number, similarity};

/// تنظیمات موتور تطبیق — قابل ویرایش از GUI/CLI (مصوبه D9)
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct MatchConfig {
    /// پنجره تاریخ تطبیق دقیق (پیش‌فرض ۰)
    pub date_window_exact: i32,
    /// پنجره تاریخ تطبیق تقریبی (پیش‌فرض ۳ روز — سناریوی «۲۳ آبان بانک، ۲۶ آبان دفتر»)
    pub date_window_fuzzy: i32,
    /// تلورانس مبلغ (ریال) برای مغایرت جزئی؛ ۰ = بدون تلورانس
    pub amount_tolerance: i64,
    /// حداقل شباهت شرح در تطبیق تقریبی
    pub desc_sim_min: f32,
    /// تطبیق تجمیعی: حداکثر روزهای «قبل» از تاریخ قلم تک‌نفره
    pub aggregate_back_days: i32,
    /// تطبیق تجمیعی: حداکثر روزهای «بعد» از تاریخ قلم تک‌نفره
    pub aggregate_fwd_days: i32,
    pub aggregate_min_items: usize,
    pub aggregate_max_items: usize,
    /// سقف اقلام در subset-sum پشتیبان
    pub subset_max_items: usize,
    /// بودجه گره برای جلوگیری از انفجار ترکیبی
    pub subset_node_budget: u64,
}

impl Default for MatchConfig {
    fn default() -> Self {
        MatchConfig {
            date_window_exact: 0,
            date_window_fuzzy: 3,
            amount_tolerance: 0,
            desc_sim_min: 0.55,
            aggregate_back_days: 45,
            aggregate_fwd_days: 5,
            aggregate_min_items: 2,
            aggregate_max_items: 40,
            subset_max_items: 6,
            subset_node_budget: 200_000,
        }
    }
}

struct Working {
    used_bank: Vec<bool>,
    used_ledger: Vec<bool>,
    matches: Vec<Match>,
}

impl Working {
    fn new(bank_len: usize, ledger_len: usize) -> Self {
        Working {
            used_bank: vec![false; bank_len],
            used_ledger: vec![false; ledger_len],
            matches: Vec::new(),
        }
    }
}

/// اجرای کامل مغایرت‌گیری
pub fn reconcile(
    bank: &[BankTxn],
    ledger: &[LedgerEntry],
    cfg: &MatchConfig,
) -> ReconciliationResult {
    let mut w = Working::new(bank.len(), ledger.len());

    pass_ref_exact(bank, ledger, cfg, &mut w);
    pass_exact(bank, ledger, cfg, &mut w);
    pass_fuzzy(bank, ledger, cfg, &mut w);
    pass_amount_mismatch(bank, ledger, cfg, &mut w);
    pass_aggregate(bank, ledger, cfg, &mut w);

    build_result(bank, ledger, w)
}

// ---------- گذر ۱: مرجع یکسان ----------

fn pass_ref_exact(bank: &[BankTxn], ledger: &[LedgerEntry], _cfg: &MatchConfig, w: &mut Working) {
    let mut by_doc: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for l in ledger {
        if let Some(doc) = &l.doc_no {
            let key = doc.trim().to_string();
            by_doc.entry(key).or_insert(l.id);
        }
    }
    for b in bank {
        if w.used_bank[b.id] {
            continue;
        }
        let Some(r) = &b.reference else { continue };
        let Some(&li) = by_doc.get(r.trim()) else {
            continue;
        };
        if w.used_ledger[li] {
            continue;
        }
        let l = &ledger[li];
        let exact = (b.deposit > 0 && b.deposit == l.credit)
            || (b.withdrawal > 0 && b.withdrawal == l.debit);
        if exact {
            w.used_bank[b.id] = true;
            w.used_ledger[li] = true;
            let amount = b.amount();
            w.matches.push(Match {
                kind: MatchKind::RefExact,
                bank_ids: vec![b.id],
                ledger_ids: vec![li],
                confidence: 100,
                evidence: vec![
                    format!("شماره مرجع/سند یکسان: {r}"),
                    format!("مبلغ برابر: {} ریال", format_number(amount, false)),
                ],
                amount_bank: amount,
                amount_ledger: l.amount(),
                amount_diff: 0,
            });
        }
    }
}

// ---------- گذر ۲: دقیق مبلغ و تاریخ ----------

fn pass_exact(bank: &[BankTxn], ledger: &[LedgerEntry], cfg: &MatchConfig, w: &mut Working) {
    for b in bank {
        if w.used_bank[b.id] {
            continue;
        }
        let (amount, side) = match b.side() {
            Side::Deposit => (b.deposit, Side::Credit),
            Side::Withdrawal => (b.withdrawal, Side::Debit),
            _ => continue,
        };
        let mut best: Option<(usize, f32)> = None;
        for l in ledger {
            if w.used_ledger[l.id] {
                continue;
            }
            let ok = match side {
                Side::Credit => l.credit == amount && l.debit == 0,
                Side::Debit => l.debit == amount && l.credit == 0,
                _ => false,
            };
            if !ok {
                continue;
            }
            let dd = l.date.diff_days(&b.date).abs();
            if dd <= cfg.date_window_exact as i64 {
                let sim = similarity(&b.desc, &l.desc);
                if best.map(|(_, bs)| sim > bs).unwrap_or(true) {
                    best = Some((l.id, sim));
                }
            }
        }
        if let Some((li, sim)) = best {
            w.used_bank[b.id] = true;
            w.used_ledger[li] = true;
            let l = &ledger[li];
            w.matches.push(Match {
                kind: MatchKind::Exact,
                bank_ids: vec![b.id],
                ledger_ids: vec![li],
                confidence: 97,
                evidence: vec![
                    format!("مبلغ برابر: {} ریال", format_number(amount, false)),
                    format!(
                        "تاریخ برابر: {} ↔ {}",
                        b.date.to_string(),
                        l.date.to_string()
                    ),
                    format!("شباهت شرح: {:.0}٪", sim * 100.0),
                ],
                amount_bank: amount,
                amount_ledger: l.amount(),
                amount_diff: 0,
            });
        }
    }
}

// ---------- گذر ۳: تقریبی (اختلاف تاریخ + شباهت شرح) ----------

fn pass_fuzzy(bank: &[BankTxn], ledger: &[LedgerEntry], cfg: &MatchConfig, w: &mut Working) {
    // بهترین-اول: همه جفت‌های کاندید نمره می‌گیرند و به‌ترتیب نمره تخصیص می‌یابند
    let mut candidates: Vec<(f32, usize, usize)> = Vec::new();
    for b in bank {
        if w.used_bank[b.id] {
            continue;
        }
        let (amount, side) = match b.side() {
            Side::Deposit => (b.deposit, Side::Credit),
            Side::Withdrawal => (b.withdrawal, Side::Debit),
            _ => continue,
        };
        for l in ledger {
            if w.used_ledger[l.id] {
                continue;
            }
            let ok = match side {
                Side::Credit => l.credit == amount && l.debit == 0,
                Side::Debit => l.debit == amount && l.credit == 0,
                _ => false,
            };
            if !ok {
                continue;
            }
            let dd = l.date.diff_days(&b.date).abs();
            if dd == 0 || dd > cfg.date_window_fuzzy as i64 {
                continue;
            }
            let sim = similarity(&b.desc, &l.desc);
            if sim < cfg.desc_sim_min {
                continue;
            }
            let score = 70.0 + 20.0 * sim + 5.0 * (1.0 - dd as f32 / cfg.date_window_fuzzy as f32);
            candidates.push((score, b.id, l.id));
        }
    }
    candidates.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.1.cmp(&a.1))
            .then(b.2.cmp(&a.2))
    });
    for (score, bi, li) in candidates {
        if w.used_bank[bi] || w.used_ledger[li] {
            continue;
        }
        w.used_bank[bi] = true;
        w.used_ledger[li] = true;
        let b = &bank[bi];
        let l = &ledger[li];
        let dd = l.date.diff_days(&b.date).abs();
        w.matches.push(Match {
            kind: MatchKind::Fuzzy,
            bank_ids: vec![bi],
            ledger_ids: vec![li],
            confidence: score.round().min(92.0) as u8,
            evidence: vec![
                format!("مبلغ برابر: {} ریال", format_number(b.amount(), false)),
                format!(
                    "اختلاف تاریخ {dd} روز: بانک {} ↔ دفتر {}",
                    b.date.to_string(),
                    l.date.to_string()
                ),
                format!(
                    "شباهت شرح: {:.0}٪ (حداقل مجاز {:.0}٪)",
                    similarity(&b.desc, &l.desc) * 100.0,
                    cfg.desc_sim_min * 100.0
                ),
            ],
            amount_bank: b.amount(),
            amount_ledger: l.amount(),
            amount_diff: 0,
        });
    }
}

// ---------- گذر ۴: مغایرت مبلغ ----------

fn pass_amount_mismatch(
    bank: &[BankTxn],
    ledger: &[LedgerEntry],
    cfg: &MatchConfig,
    w: &mut Working,
) {
    // الف) مرجع یکسان اما مبلغ متفاوت
    let mut by_doc: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for l in ledger {
        if let Some(doc) = &l.doc_no {
            by_doc.entry(doc.trim().to_string()).or_insert(l.id);
        }
    }
    for b in bank {
        if w.used_bank[b.id] {
            continue;
        }
        let Some(r) = &b.reference else { continue };
        let Some(&li) = by_doc.get(r.trim()) else {
            continue;
        };
        if w.used_ledger[li] {
            continue;
        }
        let l = &ledger[li];
        let same_side = (b.deposit > 0 && l.credit > 0) || (b.withdrawal > 0 && l.debit > 0);
        if same_side {
            w.used_bank[b.id] = true;
            w.used_ledger[li] = true;
            let diff = b.amount() - l.amount();
            w.matches.push(Match {
                kind: MatchKind::AmountMismatch,
                bank_ids: vec![b.id],
                ledger_ids: vec![li],
                confidence: 60,
                evidence: vec![
                    format!("شماره مرجع یکسان اما مبلغ متفاوت: {r}"),
                    format!(
                        "بانک: {} ریال ({}) ↔ دفتر: {} ریال ({})",
                        format_number(b.amount(), false),
                        b.date.to_string(),
                        format_number(l.amount(), false),
                        l.date.to_string()
                    ),
                    format!(
                        "اختلاف: {} ریال — سند اصلاحی پیشنهاد شد",
                        format_number(diff.abs(), false)
                    ),
                ],
                amount_bank: b.amount(),
                amount_ledger: l.amount(),
                amount_diff: diff,
            });
        }
    }
    // ب) اختلاف مبلغ در حد تلورانس
    if cfg.amount_tolerance > 0 {
        for b in bank {
            if w.used_bank[b.id] {
                continue;
            }
            let (amount, side) = match b.side() {
                Side::Deposit => (b.deposit, Side::Credit),
                Side::Withdrawal => (b.withdrawal, Side::Debit),
                _ => continue,
            };
            let mut best: Option<(usize, f32)> = None;
            for l in ledger {
                if w.used_ledger[l.id] {
                    continue;
                }
                let lamount = match side {
                    Side::Credit => l.credit,
                    Side::Debit => l.debit,
                    _ => 0,
                };
                if lamount == 0 {
                    continue;
                }
                let diff = (amount - lamount).abs();
                if diff == 0 || diff > cfg.amount_tolerance {
                    continue;
                }
                let dd = l.date.diff_days(&b.date).abs();
                if dd > cfg.date_window_fuzzy as i64 {
                    continue;
                }
                let sim = similarity(&b.desc, &l.desc);
                if best.map(|(_, bs)| sim > bs).unwrap_or(true) {
                    best = Some((l.id, sim));
                }
            }
            if let Some((li, sim)) = best {
                w.used_bank[b.id] = true;
                w.used_ledger[li] = true;
                let l = &ledger[li];
                let diff = amount - l.amount();
                w.matches.push(Match {
                    kind: MatchKind::AmountMismatch,
                    bank_ids: vec![b.id],
                    ledger_ids: vec![li],
                    confidence: 60,
                    evidence: vec![
                        format!(
                            "اختلاف مبلغ {} ریال در حد تلورانس {} ریال",
                            format_number(diff.abs(), false),
                            format_number(cfg.amount_tolerance, false)
                        ),
                        format!("شباهت شرح: {:.0}٪", sim * 100.0),
                    ],
                    amount_bank: amount,
                    amount_ledger: l.amount(),
                    amount_diff: diff,
                });
            }
        }
    }
}

// ---------- گذر ۵: تجمیعی ----------

struct AggregateCandidate {
    idx: usize,
    amount: i64,
    date: JalaliDate,
    desc: String,
}

fn uniformity(items: &[&str]) -> f32 {
    if items.len() <= 1 {
        return 1.0;
    }
    // اگر همه شرح‌ها یکسان باشند ۱٫۰
    if items.windows(2).all(|w| w[0] == w[1]) {
        return 1.0;
    }
    let mut sum = 0.0f32;
    let mut n = 0usize;
    for i in 0..items.len() {
        for j in (i + 1)..items.len() {
            sum += similarity(items[i], items[j]);
            n += 1;
        }
    }
    if n == 0 {
        1.0
    } else {
        sum / n as f32
    }
}

/// بازه‌های پیوسته (بر اساس ترتیب تاریخ) با جمع دقیق هدف
fn find_contiguous(
    target: i64,
    cands: &[AggregateCandidate],
    cfg: &MatchConfig,
) -> Option<(Vec<usize>, f32, i64, i64)> {
    // خروجی: (اندیس‌ها، یکنواختی شرح، روز شروع، روز پایان)
    let n = cands.len();
    if n < cfg.aggregate_min_items {
        return None;
    }
    let mut prefix = vec![0i64; n + 1];
    for (i, c) in cands.iter().enumerate() {
        prefix[i + 1] = prefix[i] + c.amount;
    }
    let mut best: Option<(Vec<usize>, f32, i64, i64, usize)> = None;
    for i in 0..n {
        for j in (i + cfg.aggregate_min_items)..=(n.min(i + cfg.aggregate_max_items)) {
            let sum = prefix[j] - prefix[i];
            if sum == target {
                let idxs: Vec<usize> = cands[i..j].iter().map(|c| c.idx).collect();
                let descs: Vec<&str> = cands[i..j].iter().map(|c| c.desc.as_str()).collect();
                let uni = uniformity(&descs);
                let span = cands[j - 1].date.day_number() - cands[i].date.day_number();
                let better = match &best {
                    None => true,
                    Some((_, bu, bs, _, bn)) => {
                        uni > *bu + f32::EPSILON
                            || ((uni - *bu).abs() < 1e-4 && span < *bs)
                            || ((uni - *bu).abs() < 1e-4 && span == *bs && idxs.len() > *bn)
                    }
                };
                if better {
                    let cnt = idxs.len();
                    best = Some((
                        idxs,
                        uni,
                        cands[i].date.day_number(),
                        cands[j - 1].date.day_number(),
                        cnt,
                    ));
                }
            }
        }
    }
    best.map(|(idxs, uni, s, e, _)| (idxs, uni, s, e))
}

/// subset-sum پشتیبان با بودجه گره
fn find_subset_dfs(
    target: i64,
    cands: &[AggregateCandidate],
    cfg: &MatchConfig,
) -> Option<(Vec<usize>, f32)> {
    let mut nodes = 0u64;
    let mut items: Vec<(i64, usize)> = cands
        .iter()
        .enumerate()
        .map(|(i, c)| (c.amount, i))
        .filter(|(a, _)| *a > 0 && *a <= target)
        .collect();
    items.sort_by_key(|a| std::cmp::Reverse(a.0));
    fn dfs(
        items: &[(i64, usize)],
        pos: usize,
        remaining: i64,
        chosen: &mut Vec<usize>,
        k_max: usize,
        nodes: &mut u64,
        budget: u64,
    ) -> Option<Vec<usize>> {
        if remaining == 0 {
            return Some(chosen.clone());
        }
        if chosen.len() >= k_max || pos >= items.len() {
            return None;
        }
        *nodes += 1;
        if *nodes > budget {
            return None;
        }
        // شاخه الف: برداشتن قلم جاری
        if items[pos].0 <= remaining {
            chosen.push(pos);
            if let Some(r) = dfs(
                items,
                pos + 1,
                remaining - items[pos].0,
                chosen,
                k_max,
                nodes,
                budget,
            ) {
                return Some(r);
            }
            chosen.pop();
        }
        // شاخه ب: رد کردن قلم جاری
        dfs(items, pos + 1, remaining, chosen, k_max, nodes, budget)
    }
    let chosen = dfs(
        &items,
        0,
        target,
        &mut Vec::new(),
        cfg.subset_max_items,
        &mut nodes,
        cfg.subset_node_budget,
    )?;
    let descs: Vec<&str> = chosen.iter().map(|&i| cands[i].desc.as_str()).collect();
    Some((
        chosen.iter().map(|&i| cands[i].idx).collect(),
        uniformity(&descs),
    ))
}

fn pass_aggregate(bank: &[BankTxn], ledger: &[LedgerEntry], cfg: &MatchConfig, w: &mut Working) {
    // جهت الف: چند تراکنش بانکی ↔ یک ثبت دفتری
    for l in ledger {
        if w.used_ledger[l.id] {
            continue;
        }
        let (target, bank_side) = if l.debit > 0 && l.credit == 0 {
            (l.debit, Side::Withdrawal)
        } else if l.credit > 0 && l.debit == 0 {
            (l.credit, Side::Deposit)
        } else {
            continue;
        };
        let lo = l.date.add_days(-(cfg.aggregate_back_days as i64));
        let hi = l.date.add_days(cfg.aggregate_fwd_days as i64);
        let mut cands: Vec<AggregateCandidate> = bank
            .iter()
            .filter(|b| {
                !w.used_bank[b.id]
                    && b.side() == bank_side
                    && b.date >= lo
                    && b.date <= hi
                    && b.amount() <= target
            })
            .map(|b| AggregateCandidate {
                idx: b.id,
                amount: b.amount(),
                date: b.date,
                desc: b.desc.clone(),
            })
            .collect();
        cands.sort_by(|a, b| a.date.cmp(&b.date).then(a.idx.cmp(&b.idx)));
        if cands.is_empty() {
            continue;
        }
        let found = match find_contiguous(target, &cands, cfg) {
            Some((idxs, uni, start, end)) => Some((idxs, uni, Some((start, end)))),
            None => find_subset_dfs(target, &cands, cfg).map(|(idxs, uni)| (idxs, uni, None)),
        };
        if let Some((idxs, uni, span)) = found {
            for &bi in &idxs {
                w.used_bank[bi] = true;
            }
            w.used_ledger[l.id] = true;
            let mut evidence = Vec::new();
            evidence.push(format!(
                "مجموع {} تراکنش بانکی ({}) = {} ریال ↔ ثبت دفتری {} ریال مورخ {} «{}»",
                idxs.len(),
                bank_side_label(bank_side),
                format_number(target, false),
                format_number(target, false),
                l.date,
                l.desc
            ));
            if let Some((s, e)) = span {
                evidence.push(format!(
                    "بازه تراکنش‌های بانکی: {} تا {} ({} روز)",
                    JalaliDate::from_day_number(s),
                    JalaliDate::from_day_number(e),
                    e - s
                ));
            }
            evidence.push(format!("یکنواختی شرح اقلام: {:.0}٪", uni * 100.0));
            let conf = (72.0 + uni * 15.0).min(90.0) as u8;
            w.matches.push(Match {
                kind: MatchKind::AggregateBankToLedger,
                bank_ids: idxs,
                ledger_ids: vec![l.id],
                confidence: conf,
                evidence,
                amount_bank: target,
                amount_ledger: target,
                amount_diff: 0,
            });
        }
    }
    // جهت ب: یک تراکنش بانکی ↔ چند ثبت دفتری
    for b in bank {
        if w.used_bank[b.id] {
            continue;
        }
        let (target, ledger_side) = match b.side() {
            Side::Withdrawal => (b.withdrawal, Side::Debit),
            Side::Deposit => (b.deposit, Side::Credit),
            _ => continue,
        };
        let lo = b.date.add_days(-(cfg.aggregate_back_days as i64));
        let hi = b.date.add_days(cfg.aggregate_fwd_days as i64);
        let mut cands: Vec<AggregateCandidate> = ledger
            .iter()
            .filter(|l| {
                !w.used_ledger[l.id]
                    && l.side() == ledger_side
                    && l.date >= lo
                    && l.date <= hi
                    && l.amount() <= target
            })
            .map(|l| AggregateCandidate {
                idx: l.id,
                amount: l.amount(),
                date: l.date,
                desc: l.desc.clone(),
            })
            .collect();
        cands.sort_by(|a, b| a.date.cmp(&b.date).then(a.idx.cmp(&b.idx)));
        if cands.is_empty() {
            continue;
        }
        let found = match find_contiguous(target, &cands, cfg) {
            Some((idxs, uni, start, end)) => Some((idxs, uni, Some((start, end)))),
            None => find_subset_dfs(target, &cands, cfg).map(|(idxs, uni)| (idxs, uni, None)),
        };
        if let Some((idxs, uni, span)) = found {
            for &li in &idxs {
                w.used_ledger[li] = true;
            }
            w.used_bank[b.id] = true;
            let mut evidence = Vec::new();
            evidence.push(format!(
                "تراکنش بانکی {} ریال مورخ {} «{}» ↔ مجموع {} ثبت دفتری ({}) = {} ریال",
                format_number(target, false),
                b.date,
                b.desc,
                idxs.len(),
                ledger_side_label(ledger_side),
                format_number(target, false)
            ));
            if let Some((s, e)) = span {
                evidence.push(format!(
                    "بازه ثبت‌های دفتری: {} تا {} ({} روز)",
                    JalaliDate::from_day_number(s),
                    JalaliDate::from_day_number(e),
                    e - s
                ));
            }
            evidence.push(format!("یکنواختی شرح اقلام: {:.0}٪", uni * 100.0));
            let conf = (72.0 + uni * 15.0).min(90.0) as u8;
            w.matches.push(Match {
                kind: MatchKind::AggregateLedgerToBank,
                bank_ids: vec![b.id],
                ledger_ids: idxs,
                confidence: conf,
                evidence,
                amount_bank: target,
                amount_ledger: target,
                amount_diff: 0,
            });
        }
    }
}

fn bank_side_label(s: Side) -> &'static str {
    match s {
        Side::Withdrawal | Side::Debit => "برداشت/بدهکار",
        Side::Deposit | Side::Credit => "واریز/بستانکار",
    }
}

fn ledger_side_label(s: Side) -> &'static str {
    bank_side_label(s)
}

// ---------- ساخت نتیجه ----------

fn build_result(bank: &[BankTxn], ledger: &[LedgerEntry], w: Working) -> ReconciliationResult {
    let mut stats = Stats {
        bank_total: bank.len(),
        ledger_total: ledger.len(),
        ..Default::default()
    };
    for m in &w.matches {
        match m.kind {
            MatchKind::RefExact => stats.ref_exact += 1,
            MatchKind::Exact => stats.exact += 1,
            MatchKind::Fuzzy => stats.fuzzy += 1,
            MatchKind::AggregateBankToLedger => stats.aggregate_b2l += 1,
            MatchKind::AggregateLedgerToBank => stats.aggregate_l2b += 1,
            MatchKind::AmountMismatch => stats.amount_mismatch += 1,
        }
    }
    let mut unmatched_bank = Vec::new();
    for b in bank {
        if !w.used_bank[b.id] {
            if b.deposit > 0 {
                stats.sum_unmatched_bank_deposit += b.deposit;
            }
            if b.withdrawal > 0 {
                stats.sum_unmatched_bank_withdrawal += b.withdrawal;
            }
            unmatched_bank.push(b.clone());
        }
    }
    let mut unmatched_ledger = Vec::new();
    for l in ledger {
        if !w.used_ledger[l.id] {
            if l.debit > 0 {
                stats.sum_unmatched_ledger_debit += l.debit;
            }
            if l.credit > 0 {
                stats.sum_unmatched_ledger_credit += l.credit;
            }
            unmatched_ledger.push(l.clone());
        }
    }
    stats.unmatched_bank = unmatched_bank.len();
    stats.unmatched_ledger = unmatched_ledger.len();
    // پوشش بر اساس ردیف‌های واقعی بانک داخل تطبیق‌ها (تجمیعی چند ردیف دارد)
    let matched_rows: usize = w.matches.iter().map(|m| m.bank_ids.len()).sum();
    stats.bank_coverage_pct = if bank.is_empty() {
        0.0
    } else {
        matched_rows as f32 / bank.len() as f32 * 100.0
    };
    ReconciliationResult {
        matches: w.matches,
        unmatched_bank,
        unmatched_ledger,
        stats,
    }
}

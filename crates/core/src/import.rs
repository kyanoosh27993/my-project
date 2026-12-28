//! واردات CSV/Excel با کشف کدگذاری و **استنتاج ستون‌ها از سرستون + محتوای سلول‌ها** (مصوبه D7).
//!
//! خروجی هر واردات شامل «دلایل استنتاج» است تا کاربر بتواند نقشه ستون‌ها را ببیند و در GUI اصلاح کند.

use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::encoding::{decode_bytes, detect_delimiter, Encoding};
use crate::jalali::JalaliDate;
use crate::models::{BankTxn, LedgerEntry};
use crate::persian::{normalize_text, parse_amount, persian_ratio, to_english_digits};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceKind {
    Bank,
    Ledger,
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("خطای خواندن فایل: {0}")]
    Io(String),
    #[error("فایل پشتیبانی نمی‌شود: {0}")]
    Unsupported(String),
    #[error("داده قابل بازیابی یافت نشد")]
    NoData,
    /// خطاهای راهنمای PDF (مصوبه D23) — پیام فارسی کامل بدون پیشوند اضافه
    #[error("{0}")]
    Pdf(String),
}

impl From<std::io::Error> for ImportError {
    fn from(e: std::io::Error) -> Self {
        ImportError::Io(e.to_string())
    }
}

/// جدول خام متنی (مشترک بین CSV و Excel)
#[derive(Clone, Debug, Default)]
pub struct RawTable {
    pub rows: Vec<Vec<String>>,
}

impl RawTable {
    fn width(&self) -> usize {
        self.rows.iter().map(|r| r.len()).max().unwrap_or(0)
    }
    fn cell(&self, row: usize, col: usize) -> &str {
        self.rows
            .get(row)
            .and_then(|r| r.get(col))
            .map(|s| s.as_str())
            .unwrap_or("")
    }
}

/// نقشه استنتاج‌شده ستون‌ها (اندیس ستون‌ها صفر-محور)
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ColumnMapping {
    pub date: Option<usize>,
    pub desc: Option<usize>,
    pub deposit: Option<usize>,
    pub withdrawal: Option<usize>,
    pub single_amount: Option<usize>,
    pub direction: Option<usize>,
    pub reference: Option<usize>,
    pub balance: Option<usize>,
    pub doc_no: Option<usize>,
    pub account: Option<usize>,
    pub header_row: Option<usize>,
    /// ۰..۱ — کیفیت کل استنتاج
    pub confidence: f32,
    pub rationale: Vec<String>,
}

/// نتیجه واردات بانک
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParsedBank {
    pub txns: Vec<BankTxn>,
    pub mapping: ColumnMapping,
    pub warnings: Vec<String>,
    pub skipped_rows: usize,
    pub encoding: Option<Encoding>,
    pub delimiter: Option<char>,
    pub source_file: String,
}

/// نتیجه واردات دفتر
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParsedLedger {
    pub entries: Vec<LedgerEntry>,
    pub mapping: ColumnMapping,
    pub warnings: Vec<String>,
    pub skipped_rows: usize,
    pub encoding: Option<Encoding>,
    pub delimiter: Option<char>,
    pub source_file: String,
}

// ---------- فرهنگ مترادف سرستون‌ها ----------

const SYN_DATE: &[&str] = &[
    "تاریخ",
    "تاریخ تراکنش",
    "تاریخ عملیات",
    "تاریخ سند",
    "تاریخ مبادله",
    "تاریخ ثبت",
    "تاریخ صورت",
    "date",
];
const SYN_DESC: &[&str] = &[
    "شرح",
    "بابت",
    "توضیحات",
    "شرح تراکنش",
    "شرح سند",
    "شرح عملیات",
    "description",
    "desc",
    "narration",
];
const SYN_DEPOSIT: &[&str] = &[
    "بستانکار",
    "واریز",
    "اعتبار",
    "واریزی",
    "مبلغ واریز",
    "credit",
    "deposit",
];
const SYN_WITHDRAWAL: &[&str] = &[
    "بدهکار",
    "برداشت",
    "بدهی",
    "برداشتی",
    "مبلغ برداشت",
    "debit",
    "withdrawal",
];
const SYN_AMOUNT: &[&str] = &[
    "مبلغ",
    "مبلغ تراکنش",
    "مبلغ سند",
    "مبلغ ریال",
    "amount",
    "value",
];
const SYN_DIRECTION: &[&str] = &["نوع", "نوع تراکنش", "نوع سند", "نوع عملیات", "جهت", "type"];
const SYN_REF: &[&str] = &[
    "شماره پیگیری",
    "پیگیری",
    "شماره مرجع",
    "مرجع",
    "شماره ارجاع",
    "شماره چک",
    "reference",
    "ref",
    "trace",
];
const SYN_DOC: &[&str] = &["شماره سند", "سند", "voucher", "ش سند", "شماره سند حسابداری"];
const SYN_BALANCE: &[&str] = &["مانده", "بالانس", "balance"];
const SYN_ACCOUNT: &[&str] = &["کد حساب", "حساب", "کد معین", "معین", "account"];

fn header_match(header: &str, syns: &[&str]) -> bool {
    let h = normalize_text(header).to_lowercase();
    if h.is_empty() || h.chars().count() > 40 {
        return false;
    }
    syns.iter().any(|s| {
        let sn = normalize_text(s).to_lowercase();
        h.contains(&sn) || (sn.contains(&h) && h.chars().count() >= 3)
    })
}

/// شمار سلول‌های منطبق با کلیدواژه‌های مالی — تشخیص خط سرستون (مشترک با استخراج PDF)
pub(crate) fn header_line_hits(cells: &[String]) -> usize {
    const ALL: [&[&str]; 10] = [
        SYN_DATE,
        SYN_DESC,
        SYN_DEPOSIT,
        SYN_WITHDRAWAL,
        SYN_AMOUNT,
        SYN_DIRECTION,
        SYN_REF,
        SYN_DOC,
        SYN_BALANCE,
        SYN_ACCOUNT,
    ];
    cells
        .iter()
        .filter(|c| {
            let c = c.trim();
            !c.is_empty() && c.chars().count() <= 40 && ALL.iter().any(|syns| header_match(c, syns))
        })
        .count()
}

// ---------- خواندن خام ----------

use calamine::{Data, Reader};

fn cell_to_string(c: &Data) -> String {
    match c {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        Data::Float(f) => fmt_float(*f),
        Data::DateTime(dt) => fmt_float(dt.as_f64()),
        Data::Bool(b) => {
            if *b {
                "TRUE".into()
            } else {
                "FALSE".into()
            }
        }
        Data::Error(_) => String::new(),
        _ => String::new(),
    }
}

fn fmt_float(f: f64) -> String {
    if f.fract() == 0.0 && f.abs() < 1e15 {
        format!("{}", f as i64)
    } else {
        let s = format!("{f:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn read_raw_from_bytes(
    bytes: &[u8],
    filename: &str,
) -> Result<(RawTable, Option<Encoding>, Option<char>, Vec<String>), ImportError> {
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "pdf" => {
            // استخراج جدول از PDF (مصوبات D13/D14) — همان قرارداد RawTable CSV/Excel
            let ex = crate::pdf::extract::extract_tables(bytes)
                .map_err(|e| ImportError::Pdf(e.to_string()))?;
            let t = crate::pdf::extract::best_table(&ex).ok_or(ImportError::NoData)?;
            let mut rows = Vec::new();
            if let Some(h) = &t.header {
                rows.push(h.clone());
            }
            rows.extend(t.rows.iter().cloned());
            if rows.is_empty() {
                return Err(ImportError::NoData);
            }
            Ok((RawTable { rows }, None, None, ex.evidence))
        }
        "xlsx" | "xls" | "xlsm" | "xlsb" | "ods" => {
            let mut wb = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(bytes))
                .map_err(|e| ImportError::Unsupported(format!("باز کردن Excel: {e}")))?;
            let sheet = wb
                .sheet_names()
                .first()
                .cloned()
                .ok_or(ImportError::NoData)?;
            let range = wb
                .worksheet_range(&sheet)
                .map_err(|e| ImportError::Unsupported(format!("خواندن برگه: {e}")))?;
            let mut rows = Vec::new();
            for row in range.rows() {
                let r: Vec<String> = row.iter().map(cell_to_string).collect();
                if r.iter().all(|c| c.trim().is_empty()) {
                    continue;
                }
                rows.push(r);
            }
            if rows.is_empty() {
                return Err(ImportError::NoData);
            }
            Ok((RawTable { rows }, None, None, vec![]))
        }
        _ => {
            // CSV و متن
            let (text, enc, evidence) = decode_bytes(bytes);
            let delim = detect_delimiter(&text);
            let mut rdr = csv::ReaderBuilder::new()
                .delimiter(delim as u8)
                .has_headers(false)
                .flexible(true)
                .from_reader(text.as_bytes());
            let mut rows = Vec::new();
            for rec in rdr.records() {
                let rec = rec.map_err(|e| ImportError::Io(format!("CSV: {e}")))?;
                let r: Vec<String> = rec.iter().map(|s| s.to_string()).collect();
                if r.iter().all(|c| c.trim().is_empty()) {
                    continue;
                }
                rows.push(r);
            }
            if rows.is_empty() {
                return Err(ImportError::NoData);
            }
            Ok((RawTable { rows }, Some(enc), Some(delim), evidence))
        }
    }
}

pub fn read_raw_bytes(
    bytes: &[u8],
    filename: &str,
) -> Result<(RawTable, Option<Encoding>, Option<char>, Vec<String>), ImportError> {
    read_raw_from_bytes(bytes, filename)
}

pub fn read_raw(
    path: &Path,
) -> Result<(RawTable, Option<Encoding>, Option<char>, Vec<String>), ImportError> {
    let bytes = std::fs::read(path)?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown");
    read_raw_from_bytes(&bytes, name)
}

// ---------- نمره‌دهی محتوایی ستون‌ها ----------

#[derive(Clone, Debug, Default)]
struct ContentScores {
    date_like: f32,
    amount_like: f32,
    persian_text: f32,
    ref_like: f32,
}

fn content_scores(table: &RawTable, start_row: usize, col: usize) -> ContentScores {
    let mut date_hits = 0usize;
    let mut date_hits_f = 0f32;
    let mut amount_hits = 0usize;
    let mut text_len_sum = 0usize;
    let mut persian_sum = 0.0f32;
    let mut ref_hits = 0usize;
    let mut checked = 0usize;
    for r in start_row..table.rows.len().min(start_row + 80) {
        let c = table.cell(r, col).trim();
        if c.is_empty() {
            continue;
        }
        checked += 1;
        // پارسرهای هوشمند (موج ۲): همهٔ فرمت‌ها؛ عدد خالصِ سریال‌مانند فقط با وزن نیم‌شمار
        match crate::dates::parse_one(c) {
            p if p.date.is_some() => {
                if p.style == Some(crate::dates::DateStyle::ExcelSerial) {
                    date_hits_f += 0.4;
                } else {
                    date_hits += 1;
                }
            }
            _ => {}
        }
        if crate::amounts::parse_one(c).value.is_some() {
            amount_hits += 1;
        }
        if !c.chars().any(|ch| ch.is_ascii_digit()) && persian_ratio(c) > 0.5 {
            text_len_sum += c.chars().count();
        }
        persian_sum += persian_ratio(c);
        let has_digit = c.chars().any(|ch| ch.is_ascii_digit());
        let has_alpha = c.chars().any(|ch| ch.is_alphabetic());
        if has_digit && has_alpha && c.chars().count() >= 4 && c.chars().count() <= 25 {
            ref_hits += 1;
        }
    }
    if checked == 0 {
        return ContentScores::default();
    }
    let checked_f = checked as f32;
    ContentScores {
        date_like: (date_hits as f32 + date_hits_f) / checked_f,
        amount_like: amount_hits as f32 / checked_f,
        persian_text: {
            let avg_len = text_len_sum as f32 / checked_f;
            (persian_sum / checked_f * 0.6 + (avg_len / 30.0).min(1.0) * 0.4)
                * (1.0 - amount_hits as f32 / checked_f)
        },
        ref_like: ref_hits as f32 / checked_f,
    }
}

fn find_header_row(table: &RawTable) -> Option<(usize, Vec<String>)> {
    let mut best: Option<(usize, usize)> = None;
    for r in 0..table.rows.len().min(15) {
        let width = table.width();
        let hits: usize = (0..width)
            .filter(|c| {
                let cell = table.cell(r, *c);
                SYN_DATE
                    .iter()
                    .chain(SYN_DESC.iter())
                    .chain(SYN_DEPOSIT.iter())
                    .chain(SYN_WITHDRAWAL.iter())
                    .chain(SYN_AMOUNT.iter())
                    .chain(SYN_DIRECTION.iter())
                    .chain(SYN_REF.iter())
                    .chain(SYN_DOC.iter())
                    .chain(SYN_BALANCE.iter())
                    .chain(SYN_ACCOUNT.iter())
                    .any(|s| header_match(cell, &[*s]))
            })
            .count();
        if hits >= 2 && best.map(|(_, bh)| hits > bh).unwrap_or(true) {
            best = Some((r, hits));
        }
    }
    best.map(|(r, _)| {
        let headers: Vec<String> = (0..table.width())
            .map(|c| table.cell(r, c).trim().to_string())
            .collect();
        (r, headers)
    })
}

fn header_col_for(headers: &[String], syns: &[&str], taken: &[bool]) -> Option<usize> {
    headers
        .iter()
        .enumerate()
        .position(|(i, h)| !taken[i] && header_match(h, syns))
}

/// استنتاج نقشه ستون‌ها — ترکیب نام سرستون + محتوا (ثابت ۹ پرامپت اصلی)
pub fn detect_mapping(table: &RawTable, kind: SourceKind) -> ColumnMapping {
    let mut map = ColumnMapping::default();
    let width = table.width();
    if width == 0 {
        return map;
    }
    let (header_row, headers) = match find_header_row(table) {
        Some((r, h)) => (Some(r), h),
        None => (None, Vec::new()),
    };
    map.header_row = header_row;
    let data_start = header_row.map(|r| r + 1).unwrap_or(0);
    let mut taken = vec![false; width];

    // نمره‌های محتوایی همه ستون‌ها
    let scores: Vec<ContentScores> = (0..width)
        .map(|c| content_scores(table, data_start, c))
        .collect();

    let argmax = |taken: &[bool], f: &dyn Fn(&ContentScores) -> f32, min: f32| -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for c in 0..width {
            if taken[c] {
                continue;
            }
            let v = f(&scores[c]);
            if v >= min && best.map(|(_, bv)| v > bv).unwrap_or(true) {
                best = Some((c, v));
            }
        }
        best.map(|(c, _)| c)
    };

    let note = |map: &mut ColumnMapping, msg: String| {
        map.rationale.push(msg);
    };

    // ۱) تاریخ
    map.date = header_col_for(&headers, SYN_DATE, &taken);
    match map.date {
        Some(c) => {
            taken[c] = true;
            note(
                &mut map,
                format!(
                    "ستون {} ← «تاریخ» از سرستون «{}» (تاریخ‌گونه: {:.0}٪)",
                    c + 1,
                    headers.get(c).cloned().unwrap_or_default(),
                    scores[c].date_like * 100.0
                ),
            );
        }
        None => {
            if let Some(c) = argmax(&taken, &|s| s.date_like, 0.5) {
                map.date = Some(c);
                taken[c] = true;
                note(
                    &mut map,
                    format!(
                        "ستون {} ← «تاریخ» فقط از محتوا ({:.0}٪ مقادیر تاریخ‌گونه، بدون سرستون معتبر)",
                        c + 1,
                        scores[c].date_like * 100.0
                    ),
                );
            }
        }
    }

    // ۲) شرح
    map.desc = header_col_for(&headers, SYN_DESC, &taken);
    match map.desc {
        Some(c) => taken[c] = true,
        None => {
            if let Some(c) = argmax(&taken, &|s| s.persian_text, 0.2) {
                map.desc = Some(c);
                taken[c] = true;
                note(
                    &mut map,
                    format!("ستون {} ← «شرح» از محتوا (بیشترین متن فارسی)", c + 1),
                );
            }
        }
    }

    // ۳) مانده (قبل از مبالغ، تا اشتباه نشود)
    map.balance = header_col_for(&headers, SYN_BALANCE, &taken);
    if let Some(c) = map.balance {
        taken[c] = true;
        note(
            &mut map,
            format!(
                "ستون {} ← «مانده» از سرستون «{}»",
                c + 1,
                headers.get(c).cloned().unwrap_or_default()
            ),
        );
    }

    // ۴) شماره مرجع/سند
    map.reference = header_col_for(&headers, SYN_REF, &taken);
    if let Some(c) = map.reference {
        taken[c] = true;
    }
    map.doc_no = header_col_for(&headers, SYN_DOC, &taken);
    if let Some(c) = map.doc_no {
        taken[c] = true;
    }
    if map.reference.is_none() && kind == SourceKind::Bank {
        if let Some(c) = argmax(&taken, &|s| s.ref_like, 0.6) {
            map.reference = Some(c);
            taken[c] = true;
            note(
                &mut map,
                format!("ستون {} ← «شماره مرجع» از محتوا (الگوی کد حرف-رقم)", c + 1),
            );
        }
    }
    if map.doc_no.is_none() && kind == SourceKind::Ledger {
        if let Some(c) = argmax(&taken, &|s| s.ref_like, 0.6) {
            map.doc_no = Some(c);
            taken[c] = true;
            note(&mut map, format!("ستون {} ← «شماره سند» از محتوا", c + 1));
        }
    }

    // ۵) نوع تراکنش (ستون بدهکار/بستانکار متنی)
    map.direction = header_col_for(&headers, SYN_DIRECTION, &taken);
    if map.direction.is_none() {
        // کشف محتوایی: ستونی که مقادیرش بدهکار/بستانکار/د/ب/Dr/Cr است
        for c in 0..width {
            if taken[c] || c == map.date.unwrap_or(usize::MAX) {
                continue;
            }
            let mut hits = 0usize;
            let mut nonempty = 0usize;
            for r in data_start..table.rows.len() {
                let v = normalize_text(table.cell(r, c)).to_lowercase();
                if v.is_empty() {
                    continue;
                }
                nonempty += 1;
                if [
                    "بدهکار",
                    "بستانکار",
                    "د",
                    "ب",
                    "dr",
                    "cr",
                    "برداشت",
                    "واریز",
                    "debet",
                    "credit",
                ]
                .iter()
                .any(|k| v == *k)
                {
                    hits += 1;
                }
            }
            if nonempty > 0 && hits as f32 / nonempty as f32 >= 0.8 {
                map.direction = Some(c);
                taken[c] = true;
                note(
                    &mut map,
                    format!("ستون {} ← «نوع تراکنش (بدهکار/بستانکار)» از محتوا", c + 1),
                );
                break;
            }
        }
    }
    if let Some(c) = map.direction {
        taken[c] = true;
    }

    // ۶) مبالغ: دو ستون (بستانکار/واریز + بدهکار/برداشت) یا ستون واحد + جهت
    let dep_h = header_col_for(&headers, SYN_DEPOSIT, &taken);
    let wdr_h = header_col_for(&headers, SYN_WITHDRAWAL, &taken);
    let amt_h = header_col_for(&headers, SYN_AMOUNT, &taken);
    if dep_h.is_some() && wdr_h.is_some() && dep_h != wdr_h {
        map.deposit = dep_h;
        map.withdrawal = wdr_h;
        taken[dep_h.unwrap()] = true;
        taken[wdr_h.unwrap()] = true;
        note(
            &mut map,
            format!(
                "ستون‌های مبلغ دوگانه از سرستون: واریز={}، برداشت={}",
                dep_h.unwrap() + 1,
                wdr_h.unwrap() + 1
            ),
        );
    } else {
        // مبلغ دوگانه از محتوا: دو ستون مبلغ‌گونه باقیمانده
        let mut amount_cols: Vec<usize> = (0..width)
            .filter(|c| !taken[*c] && scores[*c].amount_like >= 0.6)
            .collect();
        if amount_cols.len() >= 2 {
            // تفکیک با تست تفاضل مانده
            let (a, b) = (amount_cols[0], amount_cols[1]);
            if let Some(bal) = map.balance {
                let mut vote_a_deposit = 0i32;
                let mut vote_a_withdrawal = 0i32;
                let mut prev_bal: Option<i64> = None;
                for r in data_start..table.rows.len() {
                    let bal = parse_amount(table.cell(r, bal)).map(|(v, _)| v);
                    let va = parse_amount(table.cell(r, a)).map(|(v, _)| v).unwrap_or(0);
                    let vb = parse_amount(table.cell(r, b)).map(|(v, _)| v).unwrap_or(0);
                    if let (Some(cur), Some(prev)) = (bal, prev_bal) {
                        let delta = cur - prev;
                        if va > 0 && vb == 0 {
                            if delta > 0 {
                                vote_a_deposit += 1;
                            } else if delta < 0 {
                                vote_a_withdrawal += 1;
                            }
                        }
                    }
                    prev_bal = bal;
                }
                if vote_a_deposit > vote_a_withdrawal {
                    map.deposit = Some(a);
                    map.withdrawal = Some(b);
                } else if vote_a_withdrawal > vote_a_deposit {
                    map.deposit = Some(b);
                    map.withdrawal = Some(a);
                }
                if map.deposit.is_some() {
                    let msg = format!(
                        "ستون‌های مبلغ از تست تفاضل مانده تعیین شدند: واریز={}، برداشت={} (رأی‌ها: {vote_a_deposit}/{vote_a_withdrawal})",
                        map.deposit.unwrap() + 1,
                        map.withdrawal.unwrap() + 1
                    );
                    note(&mut map, msg);
                }
            }
            if map.deposit.is_none() {
                // بدون مانده: رأی‌گیری کلیدواژه‌ای از شرح‌ها (استنتاج از محتوا)
                const DEP_HINTS: [&str; 4] = ["واریز", "دریافت", "وصول", "بستانکار"];
                const WDR_HINTS: [&str; 6] =
                    ["برداشت", "پرداخت", "بدهکار", "خرید", "هزینه", "کارمزد"];
                let mut score_a_dep = 0i32;
                let mut score_b_dep = 0i32;
                for r in data_start..table.rows.len() {
                    let d = normalize_text(table.cell(r, map.desc.unwrap_or(0))).to_lowercase();
                    let va = parse_amount(table.cell(r, a)).map(|(v, _)| v).unwrap_or(0);
                    let vb = parse_amount(table.cell(r, b)).map(|(v, _)| v).unwrap_or(0);
                    let dep_hit = DEP_HINTS.iter().any(|k| d.contains(k)) as i32;
                    let wdr_hit = WDR_HINTS.iter().any(|k| d.contains(k)) as i32;
                    if va > 0 && vb == 0 {
                        score_a_dep += dep_hit - wdr_hit;
                    }
                    if vb > 0 && va == 0 {
                        score_b_dep += dep_hit - wdr_hit;
                    }
                }
                if score_a_dep >= score_b_dep {
                    map.deposit = Some(a);
                    map.withdrawal = Some(b);
                } else {
                    map.deposit = Some(b);
                    map.withdrawal = Some(a);
                }
                note(
                    &mut map,
                    format!(
                        "دو ستون مبلغ‌گونه بدون هدر؛ تفکیک واریز/برداشت با رأی کلیدواژه‌های شرح انجام شد (نمره ستون {}: {score_a_dep}، ستون {}: {score_b_dep})",
                        a + 1,
                        b + 1
                    ),
                );
                map.confidence -= 0.05;
            }
            taken[a] = true;
            taken[b] = true;
            amount_cols.drain(..2);
        } else if let Some(c) = amt_h.or_else(|| argmax(&taken, &|s| s.amount_like, 0.6)) {
            // ستون مبلغ واحد
            map.single_amount = Some(c);
            taken[c] = true;
            if map.direction.is_some() {
                let msg = format!(
                    "ستون {} ← «مبلغ واحد» + ستون {} برای جهت (بدهکار/بستانکار)",
                    c + 1,
                    map.direction.unwrap() + 1
                );
                note(&mut map, msg);
            } else {
                // جهت از علامت عدد
                map.confidence -= 0.1;
                note(
                    &mut map,
                    format!(
                        "ستون {} ← «مبلغ واحد» بدون ستون جهت؛ جهت از علامت عدد استخراج می‌شود (مثبت=واریز/بستانکار، منفی=برداشت/بدهکار)",
                        c + 1
                    ),
                );
            }
        }
    }

    // ۷) کد حساب
    map.account = header_col_for(&headers, SYN_ACCOUNT, &taken);
    if let Some(c) = map.account {
        taken[c] = true;
    }

    // اطمینان کل
    let mut parts = 0f32;
    let mut sum = 0f32;
    let mut add = |cond: bool, q: f32| {
        parts += 1.0;
        if cond {
            sum += q;
        }
    };
    add(map.date.is_some(), 0.9);
    add(map.desc.is_some(), 0.6);
    add(
        map.deposit.is_some() || map.withdrawal.is_some() || map.single_amount.is_some(),
        0.9,
    );
    add(!(map.deposit.is_some() ^ map.withdrawal.is_some()), 0.7);
    map.confidence = map.confidence.clamp(-1.0, 0.0) + (sum / parts.max(1.0)).min(1.0);
    map.confidence = map.confidence.clamp(0.0, 1.0);
    map
}

// ---------- تجزیه ردیف‌ها ----------

fn norm_ref(s: &str) -> Option<String> {
    let t = to_english_digits(s).trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

/// واردات گردش حساب بانکی از بایت‌ها (نام فایل تعیین‌کننده فرمت است)
pub fn import_bank_bytes(bytes: &[u8], filename: &str) -> Result<ParsedBank, ImportError> {
    let (table, encoding, delimiter, enc_evidence) = read_raw_from_bytes(bytes, filename)?;
    let mut warnings = enc_evidence;
    let mapping = detect_mapping(&table, SourceKind::Bank);
    if mapping.date.is_none() {
        return Err(ImportError::NoData);
    }
    let mut txns = Vec::new();
    let mut skipped = 0usize;
    let data_start = mapping.header_row.map(|r| r + 1).unwrap_or(0);
    for r in data_start..table.rows.len() {
        let get = |c: Option<usize>| -> String {
            c.map(|c| table.cell(r, c).trim().to_string())
                .unwrap_or_default()
        };
        let date = get(mapping.date);
        let Some(date) = JalaliDate::parse_any(&date) else {
            if !table.cell(r, 0).trim().is_empty() || !table.cell(r, 1).trim().is_empty() {
                skipped += 1;
                warnings.push(format!("ردیف {} بدون تاریخ معتبر نادیده گرفته شد", r + 1));
            }
            continue;
        };
        let desc = get(mapping.desc);
        let mut deposit = 0i64;
        let mut withdrawal = 0i64;
        let mut row_warnings = Vec::new();
        if let (Some(d), Some(w)) = (mapping.deposit, mapping.withdrawal) {
            deposit = parse_amount(&get(Some(d)))
                .map(|(v, w)| {
                    row_warnings.extend(w);
                    v
                })
                .unwrap_or(0);
            withdrawal = parse_amount(&get(Some(w)))
                .map(|(v, w)| {
                    row_warnings.extend(w);
                    v
                })
                .unwrap_or(0);
        } else if let (Some(a), Some(dir)) = (mapping.single_amount, mapping.direction) {
            let amount = parse_amount(&get(Some(a)))
                .map(|(v, w)| {
                    row_warnings.extend(w);
                    v
                })
                .unwrap_or(0);
            let d = normalize_text(&get(Some(dir))).to_lowercase();
            if ["بدهکار", "د", "برداشت", "dr", "debet", "withdrawal"]
                .iter()
                .any(|k| d == *k)
            {
                withdrawal = amount.max(0);
            } else if ["بستانکار", "ب", "واریز", "cr", "credit", "deposit"]
                .iter()
                .any(|k| d == *k)
            {
                deposit = amount.max(0);
            } else if amount < 0 {
                withdrawal = -amount;
            } else {
                deposit = amount;
            }
        } else if let Some(a) = mapping.single_amount {
            let amount = parse_amount(&get(Some(a)))
                .map(|(v, w)| {
                    row_warnings.extend(w);
                    v
                })
                .unwrap_or(0);
            if amount < 0 {
                withdrawal = -amount;
            } else {
                deposit = amount;
            }
        }
        if deposit == 0 && withdrawal == 0 {
            skipped += 1;
            continue;
        }
        let balance = mapping
            .balance
            .and_then(|c| parse_amount(&get(Some(c))).map(|(v, _)| v));
        txns.push(BankTxn {
            id: txns.len(),
            date,
            desc,
            deposit,
            withdrawal,
            reference: norm_ref(&get(mapping.reference)),
            balance,
            warnings: row_warnings,
        });
    }
    // راستی‌آزمایی مانده (مصوبه D21 — الگوی DocuClipper/Documentric):
    // مانده ردیف قبل + واریز − برداشت باید با مانده این ردیف برابر باشد.
    if mapping.balance.is_some() {
        for w in txns.windows(2) {
            if let (Some(prev), Some(cur)) = (w[0].balance, w[1].balance) {
                let expected = prev + w[1].deposit - w[1].withdrawal;
                if expected != cur {
                    warnings.push(format!(
                        "کنترل مانده ردیف {}: محاسبه {} ولی اعلام‌شده {} (اختلاف {} ریال) — احتمال خطای استخراج یا ثبت",
                        crate::persian::to_persian_digits(&(w[1].id + 1).to_string()),
                        crate::persian::format_number(expected, true),
                        crate::persian::format_number(cur, true),
                        crate::persian::format_number((expected - cur).abs(), true),
                    ));
                }
            }
        }
    }
    if txns.is_empty() {
        return Err(ImportError::NoData);
    }
    Ok(ParsedBank {
        txns,
        mapping,
        warnings,
        skipped_rows: skipped,
        encoding,
        delimiter,
        source_file: filename.to_string(),
    })
}

/// واردات گردش دفتر حسابداری از بایت‌ها
pub fn import_ledger_bytes(bytes: &[u8], filename: &str) -> Result<ParsedLedger, ImportError> {
    let (table, encoding, delimiter, enc_evidence) = read_raw_from_bytes(bytes, filename)?;
    let mut warnings = enc_evidence;
    let mapping = detect_mapping(&table, SourceKind::Ledger);
    if mapping.date.is_none() {
        return Err(ImportError::NoData);
    }
    let mut entries = Vec::new();
    let mut skipped = 0usize;
    let data_start = mapping.header_row.map(|r| r + 1).unwrap_or(0);
    for r in data_start..table.rows.len() {
        let get = |c: Option<usize>| -> String {
            c.map(|c| table.cell(r, c).trim().to_string())
                .unwrap_or_default()
        };
        let date = get(mapping.date);
        let Some(date) = JalaliDate::parse_any(&date) else {
            if !table.cell(r, 0).trim().is_empty() || !table.cell(r, 1).trim().is_empty() {
                skipped += 1;
                warnings.push(format!("ردیف {} بدون تاریخ معتبر نادیده گرفته شد", r + 1));
            }
            continue;
        };
        let desc = get(mapping.desc);
        let mut debit = 0i64;
        let mut credit = 0i64;
        let mut row_warnings = Vec::new();
        let mut parse_amt = |c: Option<usize>| -> i64 {
            c.and_then(|c| {
                parse_amount(&get(Some(c))).map(|(v, w)| {
                    row_warnings.extend(w);
                    v
                })
            })
            .unwrap_or(0)
        };
        if let Some(d) = mapping.credit_or_debit() {
            // ستون «بدهکار» (در دفتر، همان نقش برداشت بانک را دارد)
            debit = parse_amt(Some(d));
        }
        if let Some(c) = mapping.deposit_or_credit() {
            // ستون «بستانکار»
            credit = parse_amt(Some(c));
        }
        if debit == 0 && credit == 0 {
            if let (Some(a), Some(dir)) = (mapping.single_amount, mapping.direction) {
                let amount = parse_amt(Some(a));
                let d = normalize_text(&get(Some(dir))).to_lowercase();
                if ["بدهکار", "د", "dr", "debet"].iter().any(|k| d == *k) {
                    debit = amount.max(0);
                } else if ["بستانکار", "ب", "cr", "credit"].iter().any(|k| d == *k) {
                    credit = amount.max(0);
                } else if amount < 0 {
                    debit = -amount;
                } else {
                    credit = amount;
                }
            } else if let Some(a) = mapping.single_amount {
                let amount = parse_amt(Some(a));
                if amount < 0 {
                    debit = -amount;
                } else {
                    credit = amount;
                }
            }
        }
        if debit == 0 && credit == 0 {
            skipped += 1;
            continue;
        }
        entries.push(LedgerEntry {
            id: entries.len(),
            date,
            doc_no: norm_ref(&get(mapping.doc_no)),
            desc,
            debit,
            credit,
            account: {
                let a = get(mapping.account);
                if a.is_empty() {
                    None
                } else {
                    Some(a)
                }
            },
            warnings: row_warnings,
        });
    }
    if entries.is_empty() {
        return Err(ImportError::NoData);
    }
    Ok(ParsedLedger {
        entries,
        mapping,
        warnings,
        skipped_rows: skipped,
        encoding,
        delimiter,
        source_file: filename.to_string(),
    })
}

impl ColumnMapping {
    /// برای بانک: ستون واریز؛ برای دفتر: ستون بستانکار — نام‌ها یکسان نگه داشته شده‌اند
    pub fn deposit_or_credit(&self) -> Option<usize> {
        self.deposit
    }
    pub fn credit_or_debit(&self) -> Option<usize> {
        self.withdrawal
    }
}

pub fn import_bank(path: &Path) -> Result<ParsedBank, ImportError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("bank.csv")
        .to_string();
    let bytes = std::fs::read(path)?;
    import_bank_bytes(&bytes, &name)
}

pub fn import_ledger(path: &Path) -> Result<ParsedLedger, ImportError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("ledger.csv")
        .to_string();
    let bytes = std::fs::read(path)?;
    import_ledger_bytes(&bytes, &name)
}

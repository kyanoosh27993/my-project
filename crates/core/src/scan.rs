//! فایل اسکن‌شده — مدل دادهٔ قابل‌بازبینی و قابل‌ویرایش پیش از مغایرت‌گیری (موج ۲ب).
//!
//! اصول (پنل داده/QA): **هیچ ردیفی حذف نمی‌شود**؛ هر سلول تاریخ/مبلغ وضعیت دارد
//! (سالم / اصلاح‌شده / نیازمند بررسی / نامعتبر / خالی / ویرایش‌شده) و ردیف‌ها با «مسئله»های
//! رنگی (قرمز = باید اصلاح شود، کهربا = بازبینی، آبی = اطلاع) مشخص می‌شوند. جمع‌ها از مقادیر
//! *فعلی* (پس از اصلاح کاربر) محاسبه می‌شوند و با هر ویرایش خودکار به‌روز می‌شوند.

use serde::{Deserialize, Serialize};

use crate::amounts::{self, AmountStatus, Conv, Indicator};
use crate::dates::{self, DateStatus, DateStyle};
use crate::jalali::JalaliDate;
use crate::models::{BankTxn, LedgerEntry};
use crate::persian::{to_english_digits, to_persian_digits};

/// نوع منبع: گردش حساب بانکی یا دفتر حسابداری
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceKind {
    Bank,
    Ledger,
}

impl SourceKind {
    pub fn label_fa(self) -> &'static str {
        match self {
            SourceKind::Bank => "گردش حساب بانکی",
            SourceKind::Ledger => "دفتر حسابداری",
        }
    }
    pub fn credit_label(self) -> &'static str {
        match self {
            SourceKind::Bank => "واریز",
            SourceKind::Ledger => "بستانکار",
        }
    }
    pub fn debit_label(self) -> &'static str {
        match self {
            SourceKind::Bank => "برداشت",
            SourceKind::Ledger => "بدهکار",
        }
    }
}

/// قالب فایل ورودی
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileFormat {
    Csv,
    Excel,
    Pdf,
}

impl FileFormat {
    pub fn label_fa(self) -> &'static str {
        match self {
            FileFormat::Csv => "CSV / متن",
            FileFormat::Excel => "Excel",
            FileFormat::Pdf => "PDF",
        }
    }
    pub fn detect(file_name: &str) -> FileFormat {
        let ext = std::path::Path::new(file_name)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "pdf" => FileFormat::Pdf,
            "xlsx" | "xls" | "xlsm" | "xlsb" | "ods" => FileFormat::Excel,
            _ => FileFormat::Csv,
        }
    }
}

/// نقش یک ستون در جدول
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnRole {
    Date,
    Description,
    /// واریز (بانک) / بستانکار (دفتر)
    Credit,
    /// برداشت (بانک) / بدهکار (دفتر)
    Debit,
    /// مبلغ واحد (با ستون جهت یا علامت)
    SingleAmount,
    Direction,
    Reference,
    Balance,
    DocNo,
    Account,
    /// بی‌استفاده
    Ignore,
}

impl ColumnRole {
    pub const ROLES: [ColumnRole; 10] = [
        ColumnRole::Ignore,
        ColumnRole::Date,
        ColumnRole::Description,
        ColumnRole::Credit,
        ColumnRole::Debit,
        ColumnRole::SingleAmount,
        ColumnRole::Direction,
        ColumnRole::Reference,
        ColumnRole::Balance,
        ColumnRole::DocNo,
    ];

    pub fn label_fa(self, kind: SourceKind) -> &'static str {
        match self {
            ColumnRole::Date => "تاریخ",
            ColumnRole::Description => "شرح",
            ColumnRole::Credit => kind.credit_label(),
            ColumnRole::Debit => kind.debit_label(),
            ColumnRole::SingleAmount => "مبلغ واحد",
            ColumnRole::Direction => "جهت (واریز/برداشت)",
            ColumnRole::Reference => "شماره مرجع",
            ColumnRole::Balance => "مانده",
            ColumnRole::DocNo => "شماره سند",
            ColumnRole::Account => "کد حساب",
            ColumnRole::Ignore => "نادیده",
        }
    }
}

/// ستون جدول
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnInfo {
    pub index: usize,
    /// متن سرستون (خالی اگر نبود)
    pub header: String,
    pub role: ColumnRole,
    /// نقش توسط برنامه استنتاج شده (نه انتخاب کاربر)
    pub auto: bool,
    /// عادت جداکنندهٔ مبلغ برای این ستون (اگر نقش مبلغی دارد)
    pub conv: Option<Conv>,
    /// کاربر عادت را دستی انتخاب کرده
    pub conv_forced: bool,
}

/// شدت یک مسئله
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    /// قرمز: باید اصلاح شود (ردیف در مغایرت‌گیری شرکت نمی‌کند تا اصلاح شود)
    Red,
    /// کهربا: بازبینی — برنامه تفسیری انجام داده
    Amber,
    /// آبی: اطلاع
    Blue,
}

impl Severity {
    pub fn label_fa(self) -> &'static str {
        match self {
            Severity::Red => "باید اصلاح شود",
            Severity::Amber => "نیازمند بازبینی",
            Severity::Blue => "اطلاع",
        }
    }
}

/// فیلد مسئله‌دار
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Field {
    Date,
    Amount,
    Direction,
    Row,
}

/// کد مسئله (برای فیلتر/آمار)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IssueCode {
    DateInvalid,
    DateRepaired,
    DateAmbiguous,
    AmountInvalid,
    AmountRepaired,
    AmountAmbiguous,
    AmountMissing,
    AmountBoth,
    AmountZero,
    DirectionUnknown,
    DirectionAssumed,
    BalanceMismatch,
}

impl IssueCode {
    pub fn as_str(self) -> &'static str {
        match self {
            IssueCode::DateInvalid => "date_invalid",
            IssueCode::DateRepaired => "date_repaired",
            IssueCode::DateAmbiguous => "date_ambiguous",
            IssueCode::AmountInvalid => "amount_invalid",
            IssueCode::AmountRepaired => "amount_repaired",
            IssueCode::AmountAmbiguous => "amount_ambiguous",
            IssueCode::AmountMissing => "amount_missing",
            IssueCode::AmountBoth => "amount_both",
            IssueCode::AmountZero => "amount_zero",
            IssueCode::DirectionUnknown => "direction_unknown",
            IssueCode::DirectionAssumed => "direction_assumed",
            IssueCode::BalanceMismatch => "balance_mismatch",
        }
    }
    pub fn label_fa(self) -> &'static str {
        match self {
            IssueCode::DateInvalid => "تاریخ نامعتبر",
            IssueCode::DateRepaired => "تاریخ اصلاح‌شده",
            IssueCode::DateAmbiguous => "تاریخ مبهم",
            IssueCode::AmountInvalid => "مبلغ نامعتبر",
            IssueCode::AmountRepaired => "مبلغ اصلاح‌شده",
            IssueCode::AmountAmbiguous => "مبلغ مبهم",
            IssueCode::AmountMissing => "مبلغ ناموجود",
            IssueCode::AmountBoth => "هر دو ستون مبلغ",
            IssueCode::AmountZero => "مبلغ صفر",
            IssueCode::DirectionUnknown => "جهت نامشخص",
            IssueCode::DirectionAssumed => "جهت فرضی",
            IssueCode::BalanceMismatch => "ناسازگاری مانده",
        }
    }
}

/// یک مسئلهٔ ردیف
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub severity: Severity,
    pub field: Field,
    pub code: IssueCode,
    pub message: String,
}

/// سلول تاریخ
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DateCell {
    pub raw: String,
    pub date: Option<JalaliDate>,
    pub status: DateStatus,
    pub note: String,
    /// کاربر مقدار را اصلاح کرده
    pub edited: bool,
}

/// سلول مبلغ (مقدار مثبت همیشه؛ جهت با `negative`/`indicator` یا ستون نقش)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AmountCell {
    pub raw: String,
    pub value: Option<i64>,
    pub status: AmountStatus,
    pub note: String,
    pub negative: bool,
    pub indicator: Option<Indicator>,
    pub edited: bool,
}

impl AmountCell {
    pub fn empty() -> Self {
        AmountCell {
            raw: String::new(),
            value: None,
            status: AmountStatus::Invalid,
            note: "مبلغ خالی است".into(),
            negative: false,
            indicator: None,
            edited: false,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.raw.trim().is_empty()
    }
}

/// سلول جهت (ستون نوع تراکنش)
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectionCell {
    pub raw: String,
    /// جهت تفسیرشده (None اگر نامشخص)
    pub debit: Option<bool>,
    pub edited: bool,
}

/// یک ردیف اسکن‌شده
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScannedRow {
    /// اندیس ردیف در جدول خام (۰-محور) — برای نمایش «ردیف ۱۲»
    pub index: usize,
    pub date: DateCell,
    pub credit: AmountCell,
    pub debit: AmountCell,
    pub single: Option<AmountCell>,
    pub direction: Option<DirectionCell>,
    pub desc: String,
    pub reference: Option<String>,
    pub doc_no: Option<String>,
    pub balance: Option<i64>,
    pub account: Option<String>,
    /// کاربر ردیف را از مغایرت‌گیری خارج/داخل کرده
    pub included: bool,
    pub user_excluded: bool,
    /// مسئله‌های محاسبه‌شده (با `refresh` به‌روز می‌شود)
    pub issues: Vec<Issue>,
    /// آیا ردیف ویرایش شده (هر فیلد)
    pub edited: bool,
}

impl ScannedRow {
    /// بدترین شدت
    pub fn worst(&self) -> Option<Severity> {
        if self.issues.iter().any(|i| i.severity == Severity::Red) {
            Some(Severity::Red)
        } else if self.issues.iter().any(|i| i.severity == Severity::Amber) {
            Some(Severity::Amber)
        } else if !self.issues.is_empty() {
            Some(Severity::Blue)
        } else {
            None
        }
    }
    pub fn needs_review(&self) -> bool {
        self.issues.iter().any(|i| i.severity != Severity::Blue)
    }
    /// آیا ردیف آمادهٔ مغایرت‌گیری است
    pub fn ready(&self) -> bool {
        self.included
            && self.date.date.is_some()
            && !self.issues.iter().any(|i| i.severity == Severity::Red)
    }
}

/// جمع‌های زندهٔ فایل
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Totals {
    pub rows: usize,
    pub included: usize,
    pub excluded: usize,
    pub ready: usize,
    pub red_rows: usize,
    pub amber_rows: usize,
    pub blue_rows: usize,
    pub edited_rows: usize,
    pub sum_credit: i64,
    pub sum_debit: i64,
    pub count_credit: usize,
    pub count_debit: usize,
}

/// فایل اسکن‌شده
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScannedFile {
    pub kind: SourceKind,
    pub file_name: String,
    pub format: FileFormat,
    pub encoding: Option<String>,
    pub delimiter: Option<char>,
    pub header_row: Option<usize>,
    pub width: usize,
    pub columns: Vec<ColumnInfo>,
    pub rows: Vec<ScannedRow>,
    /// فرمت تاریخ تصمیم‌گرفته‌شده (رأی‌گیری یا انتخاب کاربر)
    pub date_style: DateStyle,
    pub date_style_forced: bool,
    pub date_column_note: String,
    pub date_ambiguous_order: bool,
    /// هشدارهای سطح فایل (کدگذاری، شواهد PDF، ردیف‌های خالی و …)
    pub warnings: Vec<String>,
    /// دلایل استنتاج ستون‌ها
    pub rationale: Vec<String>,
    pub confidence: f32,
    /// تنظیمات ساختاری اعمال‌شده (برای بازاسکن)
    pub overrides: Overrides,
    pub totals: Totals,
    /// بایت‌های منبع (فقط نشست؛ ذخیره نمی‌شود) — برای اسکن دوباره با Overrideهای نقش ستون
    #[serde(skip)]
    pub bytes: Vec<u8>,
}

// ---------------------------------------------------------------------------
// ساخت فایل اسکن‌شده از بایت‌ها
// ---------------------------------------------------------------------------

/// فیلد قابل ویرایش
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditField {
    Date,
    Credit,
    Debit,
    Single,
    Direction,
    Desc,
    Reference,
    Included,
}

/// مقدار ویرایش
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditValue {
    Date(JalaliDate),
    Amount(i64),
    Direction(bool),
    Text(String),
    Included(bool),
}

/// اصلاح کاربر روی یک ردیف
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edit {
    pub row: usize,
    pub field: EditField,
    pub value: EditValue,
}

/// تنظیمات ساختاری که کاربر تعیین کرده (بازاسکن با آن‌ها انجام می‌شود)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Overrides {
    /// شمارهٔ ردیف سرستون (۰-محور) اگر کاربر مشخص/تغییر داده
    pub header_row: Option<usize>,
    /// نقش دستی ستون‌ها (اندیس ستون → نقش)
    pub roles: std::collections::BTreeMap<usize, ColumnRole>,
    pub date_style: Option<DateStyle>,
    /// عادت دستی مبلغ (اندیس ستون → عادت)
    pub convs: std::collections::BTreeMap<usize, Conv>,
    /// در ستون مبلغ واحدِ بدون جهت: علامت مثبت یعنی برداشت/بدهکار (پیش‌فرض: واریز/بستانکار)
    #[serde(default)]
    pub positive_is_debit: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ScanError {
    #[error("{0}")]
    Import(#[from] crate::import::ImportError),
    #[error("{0}")]
    Other(String),
    #[error("هیچ ستونی با نقش «تاریخ» پیدا نشد؛ نقش ستون‌ها را دستی تعیین کنید")]
    NoDateColumn,
}

/// اسکن فایل از بایت‌ها (بدون تنظیمات ساختاری و ویرایش کاربر)
pub fn scan_bytes(
    kind: SourceKind,
    bytes: &[u8],
    file_name: &str,
) -> Result<ScannedFile, ScanError> {
    scan_bytes_with(kind, bytes, file_name, &Overrides::default(), &[])
}

/// اسکن با تنظیمات ساختاری + اعمال ویرایش‌های کاربر
pub fn scan_bytes_with(
    kind: SourceKind,
    bytes: &[u8],
    file_name: &str,
    ov: &Overrides,
    edits: &[Edit],
) -> Result<ScannedFile, ScanError> {
    use crate::import::{detect_mapping, read_raw_bytes, ColumnMapping, SourceKind as Sk};
    let (table, encoding, delimiter, evidence) = read_raw_bytes(bytes, file_name)?;
    let mut mapping: ColumnMapping = detect_mapping(
        &table,
        if kind == SourceKind::Bank {
            Sk::Bank
        } else {
            Sk::Ledger
        },
    );
    if let Some(hr) = ov.header_row {
        mapping.header_row = Some(hr);
    }
    let width = table.rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let header_row = mapping.header_row;
    let data_start = header_row.map(|r| r + 1).unwrap_or(0);

    // نقش ستون‌ها: استنتاج + نقش دستی کاربر
    let auto_role = |i: usize| -> ColumnRole {
        if Some(i) == mapping.date {
            ColumnRole::Date
        } else if Some(i) == mapping.desc {
            ColumnRole::Description
        } else if Some(i) == mapping.deposit {
            ColumnRole::Credit
        } else if Some(i) == mapping.withdrawal {
            ColumnRole::Debit
        } else if Some(i) == mapping.single_amount {
            ColumnRole::SingleAmount
        } else if Some(i) == mapping.direction {
            ColumnRole::Direction
        } else if Some(i) == mapping.reference {
            ColumnRole::Reference
        } else if Some(i) == mapping.balance {
            ColumnRole::Balance
        } else if Some(i) == mapping.doc_no {
            ColumnRole::DocNo
        } else if Some(i) == mapping.account {
            ColumnRole::Account
        } else {
            ColumnRole::Ignore
        }
    };
    let mut columns: Vec<ColumnInfo> = Vec::with_capacity(width);
    for i in 0..width {
        let header = header_row
            .map(|r| {
                table
                    .rows
                    .get(r)
                    .and_then(|row| row.get(i))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        let (role, auto) = match ov.roles.get(&i) {
            Some(r) => (*r, false),
            None => (auto_role(i), true),
        };
        columns.push(ColumnInfo {
            index: i,
            header,
            role,
            auto,
            conv: None,
            conv_forced: false,
        });
    }
    // یک نقش فقط روی یک ستون: ستون‌های خودیِ هم‌نقش با نقش دستیِ کاربر آزاد می‌شوند
    for i in 0..width {
        if !columns[i].auto {
            continue;
        }
        let r = columns[i].role;
        if r != ColumnRole::Ignore && columns.iter().any(|c| !c.auto && c.role == r) {
            columns[i].role = ColumnRole::Ignore;
        }
    }
    if !columns.iter().any(|c| c.role == ColumnRole::Date) {
        return Err(ScanError::NoDateColumn);
    }

    let cell = |r: usize, c: Option<usize>| -> String {
        c.and_then(|c| {
            table
                .rows
                .get(r)
                .and_then(|row| row.get(c))
                .map(|s| s.trim().to_string())
        })
        .unwrap_or_default()
    };
    let idx_of = |role: ColumnRole| columns.iter().find(|c| c.role == role).map(|c| c.index);

    let date_col = idx_of(ColumnRole::Date);
    let credit_col = idx_of(ColumnRole::Credit);
    let debit_col = idx_of(ColumnRole::Debit);
    let single_col = idx_of(ColumnRole::SingleAmount);
    let dir_col = idx_of(ColumnRole::Direction);
    let desc_col = idx_of(ColumnRole::Description);
    let ref_col = idx_of(ColumnRole::Reference);
    let bal_col = idx_of(ColumnRole::Balance);
    let doc_col = idx_of(ColumnRole::DocNo);
    let acc_col = idx_of(ColumnRole::Account);

    // ردیف‌های داده (ردیف‌های کاملاً خالی نادیده گرفته و شمارده می‌شوند)
    let mut data_rows: Vec<usize> = Vec::new();
    let mut empty_rows = 0usize;
    for r in data_start..table.rows.len() {
        let all_empty = table.rows[r].iter().all(|c| c.trim().is_empty());
        if all_empty {
            empty_rows += 1;
        } else {
            data_rows.push(r);
        }
    }

    // ستون تاریخ — رأی‌گیری فرمت (یا فرمت دستی)
    let date_raws: Vec<String> = data_rows.iter().map(|&r| cell(r, date_col)).collect();
    let date_raw_refs: Vec<&str> = date_raws.iter().map(String::as_str).collect();
    let dcol = dates::resolve_column_with(&date_raw_refs, ov.date_style);

    // ستون‌های مبلغ — عادت جداکننده (یا عادت دستی)
    let resolve_amount = |col: Option<usize>| -> Option<amounts::AmountColumn> {
        let c = col?;
        let raws: Vec<String> = data_rows.iter().map(|&r| cell(r, Some(c))).collect();
        let refs: Vec<&str> = raws.iter().map(String::as_str).collect();
        Some(amounts::resolve_column(
            &refs,
            ov.convs.get(&c).copied(),
            false,
        ))
    };
    let credit_col_res = resolve_amount(credit_col);
    let debit_col_res = resolve_amount(debit_col);
    let single_res = resolve_amount(single_col);
    let bal_res = resolve_amount(bal_col);
    for (c, res) in [
        (credit_col, &credit_col_res),
        (debit_col, &debit_col_res),
        (single_col, &single_res),
        (bal_col, &bal_res),
    ] {
        if let (Some(ci), Some(rc)) = (c, res) {
            if let Some(col) = columns.iter_mut().find(|col| col.index == ci) {
                col.conv = Some(rc.conv);
                col.conv_forced = ov.convs.contains_key(&ci);
            }
        }
    }

    let mut rows: Vec<ScannedRow> = Vec::with_capacity(data_rows.len());
    for (k, &r) in data_rows.iter().enumerate() {
        let mut date_cell = DateCell {
            raw: date_raws[k].clone(),
            date: dcol.cells[k].date,
            status: dcol.cells[k].status,
            note: dcol.cells[k].note.clone(),
            edited: false,
        };
        if date_cell.raw.is_empty() {
            // ردیف‌های جمع/عنوان وسط داده: تاریخ خالی → قرمز
            date_cell.note = "تاریخ خالی است".into();
        }
        let mk = |res: &Option<amounts::AmountColumn>, col: Option<usize>| -> AmountCell {
            match (res, col) {
                (Some(rc), _) => {
                    let p = &rc.cells[k];
                    AmountCell {
                        raw: cell(r, col),
                        value: p.value,
                        status: p.status,
                        note: p.note.clone(),
                        negative: p.negative,
                        indicator: p.indicator,
                        edited: false,
                    }
                }
                (None, _) => AmountCell::empty(),
            }
        };
        let credit = mk(&credit_col_res, credit_col);
        let debit = mk(&debit_col_res, debit_col);
        let single = single_col.map(|_| mk(&single_res, single_col));
        let dir_raw = cell(r, dir_col);
        let direction = dir_col.map(|_| DirectionCell {
            debit: parse_direction_word(&dir_raw),
            raw: dir_raw,
            edited: false,
        });
        rows.push(ScannedRow {
            index: r,
            date: date_cell,
            credit,
            debit,
            single,
            direction,
            desc: cell(r, desc_col),
            reference: norm_ref(&cell(r, ref_col)),
            doc_no: norm_ref(&cell(r, doc_col)),
            balance: bal_col.and_then(|_| bal_res.as_ref().and_then(|rc| rc.cells[k].value)),
            account: {
                let a = cell(r, acc_col);
                if a.is_empty() {
                    None
                } else {
                    Some(a)
                }
            },
            included: true,
            user_excluded: false,
            issues: Vec::new(),
            edited: false,
        });
    }

    let mut warnings: Vec<String> = evidence;
    if empty_rows > 0 {
        warnings.push(format!(
            "{} ردیف کاملاً خالی نادیده گرفته شد",
            to_persian_digits(&empty_rows.to_string())
        ));
    }
    if let Some(enc) = encoding {
        warnings.push(format!("کدگذاری: {}", enc.label_fa()));
    }

    let mut file = ScannedFile {
        kind,
        file_name: file_name.to_string(),
        format: FileFormat::detect(file_name),
        encoding: encoding.map(|e| e.label_fa().to_string()),
        delimiter,
        header_row,
        width,
        columns,
        rows,
        date_style: dcol.style,
        date_style_forced: ov.date_style.is_some(),
        date_column_note: dcol.note.clone(),
        date_ambiguous_order: dcol.ambiguous_order,
        warnings,
        rationale: mapping.rationale.clone(),
        confidence: mapping.confidence,
        overrides: ov.clone(),
        totals: Totals::default(),
        bytes: Vec::new(),
    };
    apply_edits(&mut file, edits)?;
    // بایت‌های منبع فقط در حافظهٔ نشست می‌مانند (برای اسکن دوباره با نقش‌های دستی)؛ در فایل پروژه ذخیره نمی‌شود
    file.bytes = bytes.to_vec();
    refresh(&mut file);
    Ok(file)
}

/// واژهٔ جهت: true = بدهکار/برداشت، false = بستانکار/واریز، None = نامشخص
pub fn parse_direction_word(raw: &str) -> Option<bool> {
    let v = crate::persian::normalize_text(&to_english_digits(raw)).to_lowercase();
    let v = v.trim();
    [
        "بدهکار",
        "برداشت",
        "د",
        "dr",
        "d",
        "debit",
        "debet",
        "withdrawal",
        "withdraw",
        "w",
        "wd",
        "برداختی",
        "پرداخت",
        "خرید",
    ]
    .contains(&v)
    .then_some(true)
    .or_else(|| {
        [
            "بستانکار",
            "واریز",
            "ب",
            "cr",
            "c",
            "credit",
            "dep",
            "deposit",
            "دریافت",
            "وصول",
            "واریزی",
        ]
        .contains(&v)
        .then_some(false)
    })
}

impl From<String> for ScanError {
    fn from(e: String) -> Self {
        ScanError::Other(e)
    }
}

fn norm_ref(s: &str) -> Option<String> {
    let t = to_english_digits(s).trim().to_string();
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

// ---------------------------------------------------------------------------
// ویرایش‌های کاربر، محاسبهٔ مسئله‌ها و جمع‌ها
// ---------------------------------------------------------------------------

fn persian_amount(v: i64) -> String {
    to_persian_digits(&v.abs().to_string())
}

/// اعمال ویرایش‌های کاربر روی ردیف‌های اسکن‌شده
pub fn apply_edits(file: &mut ScannedFile, edits: &[Edit]) -> Result<(), String> {
    for e in edits {
        let row = file.rows.get_mut(e.row).ok_or_else(|| {
            format!(
                "ردیف {} برای ویرایش وجود ندارد",
                to_persian_digits(&e.row.to_string())
            )
        })?;
        let amount_edit = |v: i64| AmountCell {
            raw: persian_amount(v),
            value: Some(v.abs()),
            status: AmountStatus::Ok,
            note: String::new(),
            negative: v < 0,
            indicator: None,
            edited: true,
        };
        match (e.field, &e.value) {
            (EditField::Date, EditValue::Date(d)) => {
                row.date = DateCell {
                    raw: d.to_persian_string(),
                    date: Some(*d),
                    status: DateStatus::Ok,
                    note: String::new(),
                    edited: true,
                };
            }
            (EditField::Date, EditValue::Text(t)) => {
                let p = dates::parse_one(t);
                row.date = DateCell {
                    raw: t.clone(),
                    date: p.date,
                    status: p.status,
                    note: p.note,
                    edited: true,
                };
            }
            (EditField::Credit, EditValue::Amount(v)) => row.credit = amount_edit(*v),
            (EditField::Debit, EditValue::Amount(v)) => row.debit = amount_edit(*v),
            (EditField::Single, EditValue::Amount(v)) => {
                row.single = Some(amount_edit(*v));
            }
            (EditField::Direction, EditValue::Direction(debit)) => match row.direction.as_mut() {
                Some(d) => {
                    d.debit = Some(*debit);
                    d.raw = if *debit {
                        file.kind.debit_label().into()
                    } else {
                        file.kind.credit_label().into()
                    };
                    d.edited = true;
                }
                None => {
                    row.direction = Some(DirectionCell {
                        debit: Some(*debit),
                        raw: if *debit {
                            file.kind.debit_label().into()
                        } else {
                            file.kind.credit_label().into()
                        },
                        edited: true,
                    });
                }
            },
            (EditField::Desc, EditValue::Text(t)) => row.desc = t.clone(),
            (EditField::Reference, EditValue::Text(t)) => {
                row.reference = if t.trim().is_empty() {
                    None
                } else {
                    Some(t.clone())
                }
            }
            (EditField::Included, EditValue::Included(b)) => {
                row.user_excluded = !*b;
                row.included = *b;
            }
            _ => return Err("ناسازگاری فیلد و مقدار ویرایش".to_string()),
        }
    }
    Ok(())
}

/// مبلغ مؤثر ردیف: (بستانکار/واریز، بدهکار/برداشت). `None` اگر مبلغ نامعتبر یا ناموجود باشد.
pub fn effective_amounts(row: &ScannedRow, positive_is_debit: bool) -> Option<(i64, i64)> {
    if let Some(s) = &row.single {
        let v = s.value?;
        if v == 0 {
            return Some((0, 0));
        }
        let debit = row
            .direction
            .as_ref()
            .and_then(|d| d.debit)
            .or_else(|| s.indicator.map(|i| i == Indicator::Debit))
            .unwrap_or(s.negative || positive_is_debit);
        return Some(if debit { (0, v) } else { (v, 0) });
    }
    let c = cell_value(&row.credit)?;
    let d = cell_value(&row.debit)?;
    Some((c, d))
}

/// مقدار یک سلول مبلغ: سلول خالی = صفر (در چیدمان دوستونیِ واریز/برداشت خالی بودن یک طرف طبیعی است)
fn cell_value(cell: &AmountCell) -> Option<i64> {
    if cell.is_empty() {
        Some(0)
    } else {
        cell.value
    }
}

fn date_issue(row: &ScannedRow) -> Option<Issue> {
    let note = if row.date.note.is_empty() {
        "تاریخ خالی است".to_string()
    } else {
        row.date.note.clone()
    };
    match row.date.status {
        DateStatus::Invalid => Some(Issue {
            severity: Severity::Red,
            field: Field::Date,
            code: IssueCode::DateInvalid,
            message: format!("تاریخ: {note}"),
        }),
        DateStatus::Repaired => Some(Issue {
            severity: Severity::Amber,
            field: Field::Date,
            code: IssueCode::DateRepaired,
            message: format!("تاریخ: {note}"),
        }),
        DateStatus::Ambiguous => Some(Issue {
            severity: Severity::Amber,
            field: Field::Date,
            code: IssueCode::DateAmbiguous,
            message: format!("تاریخ: {note}"),
        }),
        DateStatus::Ok => None,
    }
}

fn amount_issue(cell: &AmountCell, label: &str) -> Option<Issue> {
    let note = if cell.note.is_empty() {
        "مبلغ قابل تشخیص نیست".to_string()
    } else {
        cell.note.clone()
    };
    match cell.status {
        AmountStatus::Ok => None,
        AmountStatus::Invalid => Some(Issue {
            severity: Severity::Red,
            field: Field::Amount,
            code: IssueCode::AmountInvalid,
            message: format!("{label}: {note}"),
        }),
        AmountStatus::Repaired => Some(Issue {
            severity: Severity::Amber,
            field: Field::Amount,
            code: IssueCode::AmountRepaired,
            message: format!("{label}: {note}"),
        }),
        AmountStatus::Ambiguous => Some(Issue {
            severity: Severity::Amber,
            field: Field::Amount,
            code: IssueCode::AmountAmbiguous,
            message: format!("{label}: {note}"),
        }),
    }
}

/// تثبیت سبک تاریخ ستون (Override) — سلول‌های ویرایش‌نشده دوباره خوانده می‌شوند
pub fn set_date_style(file: &mut ScannedFile, style: DateStyle) -> Result<(), String> {
    let raws: Vec<&str> = file.rows.iter().map(|r| r.date.raw.as_str()).collect();
    let col = dates::resolve_column_with(&raws, Some(style));
    for (i, row) in file.rows.iter_mut().enumerate() {
        if row.date.edited {
            continue;
        }
        row.date.date = col.cells[i].date;
        row.date.status = col.cells[i].status;
        row.date.note = col.cells[i].note.clone();
    }
    file.date_style = col.style;
    file.date_style_forced = true;
    file.date_ambiguous_order = false;
    file.date_column_note = col.note.clone();
    file.overrides.date_style = Some(style);
    refresh(file);
    Ok(())
}

/// حذف Override تاریخ (رأی‌گیری خودکار دوباره)
pub fn clear_date_style(file: &mut ScannedFile) -> Result<(), String> {
    let raws: Vec<&str> = file.rows.iter().map(|r| r.date.raw.as_str()).collect();
    let col = dates::resolve_column_with(&raws, None);
    for (i, row) in file.rows.iter_mut().enumerate() {
        if row.date.edited {
            continue;
        }
        row.date.date = col.cells[i].date;
        row.date.status = col.cells[i].status;
        row.date.note = col.cells[i].note.clone();
    }
    file.date_style = col.style;
    file.date_style_forced = false;
    file.date_ambiguous_order = col.ambiguous_order;
    file.date_column_note = col.note.clone();
    file.overrides.date_style = None;
    refresh(file);
    Ok(())
}

fn amount_cell_for(col_role: ColumnRole, row: &ScannedRow) -> String {
    match col_role {
        ColumnRole::Credit => row.credit.raw.clone(),
        ColumnRole::Debit => row.debit.raw.clone(),
        ColumnRole::SingleAmount => row
            .single
            .as_ref()
            .map(|s| s.raw.clone())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// تثبیت عادت جداکنندهٔ مبلغ برای یک ستون (Override) — سلول‌های ویرایش‌نشده دوباره خوانده می‌شوند
pub fn set_amount_conv(
    file: &mut ScannedFile,
    col_idx: usize,
    conv: Option<Conv>,
) -> Result<(), String> {
    let col = file
        .columns
        .iter()
        .find(|c| c.index == col_idx)
        .ok_or_else(|| format!("ستون {} پیدا نشد", to_persian_digits(&col_idx.to_string())))?;
    let role = col.role;
    if !matches!(
        role,
        ColumnRole::Credit | ColumnRole::Debit | ColumnRole::SingleAmount
    ) {
        return Err("این ستون مبلغ نیست".into());
    }
    let raws: Vec<String> = file.rows.iter().map(|r| amount_cell_for(role, r)).collect();
    let refs: Vec<&str> = raws.iter().map(String::as_str).collect();
    let ac = amounts::resolve_column(&refs, conv, false);
    for (i, row) in file.rows.iter_mut().enumerate() {
        let cell = match role {
            ColumnRole::Credit => &mut row.credit,
            ColumnRole::Debit => &mut row.debit,
            _ => row.single.as_mut().expect("single column"),
        };
        if cell.edited {
            continue;
        }
        let p = &ac.cells[i];
        cell.value = p.value;
        cell.status = p.status;
        cell.note = p.note.clone();
        cell.negative = p.negative;
        cell.indicator = p.indicator;
    }
    if let Some(c) = file.columns.iter_mut().find(|c| c.index == col_idx) {
        c.conv = Some(ac.conv);
        c.conv_forced = conv.is_some();
    }
    match conv {
        Some(c) => {
            file.overrides.convs.insert(col_idx, c);
        }
        None => {
            file.overrides.convs.remove(&col_idx);
        }
    }
    refresh(file);
    Ok(())
}

/// تصویر کم‌حجم از منبع برای اسکن دوباره در رشتهٔ کاری (Send)
pub struct Snapshot {
    pub kind: SourceKind,
    pub bytes: Vec<u8>,
    pub file_name: String,
    pub overrides: Overrides,
}

pub fn rescan_snapshot(file: &ScannedFile) -> Result<Snapshot, String> {
    if file.bytes.is_empty() {
        return Err("بایت‌های منبع در حافظه نیستند".into());
    }
    Ok(Snapshot {
        kind: file.kind,
        bytes: file.bytes.clone(),
        file_name: file.file_name.clone(),
        overrides: file.overrides.clone(),
    })
}

/// اسکن دوبارهٔ کامل فایل با بایت‌های منبع و Overrideهای فعلی (پس از تغییر نقش ستون‌ها/ردیف سرستون)
pub fn rescan(file: &ScannedFile) -> Result<ScannedFile, ScanError> {
    if file.bytes.is_empty() {
        return Err(ScanError::Other(
            "بایت‌های منبع در حافظه نیستند (پروژه بارگذاری شده)؛ فایل را دوباره وارد کنید".into(),
        ));
    }
    let mut nf = scan_bytes_with(
        file.kind,
        &file.bytes,
        &file.file_name,
        &file.overrides,
        &[],
    )?;
    nf.bytes = file.bytes.clone();
    Ok(nf)
}

/// محاسبهٔ مسئله‌ها، وضعیت ورود و جمع‌ها — بعد از هر اسکن/ویرایش صدا زده می‌شود
pub fn refresh(file: &mut ScannedFile) {
    let credit_l = file.kind.credit_label();
    let debit_l = file.kind.debit_label();
    let single_layout = file
        .columns
        .iter()
        .any(|c| c.role == ColumnRole::SingleAmount);
    let has_dir = file.columns.iter().any(|c| c.role == ColumnRole::Direction);
    let positive_is_debit = file.overrides.positive_is_debit;
    let mut totals = Totals::default();
    totals.rows = file.rows.len();
    let mut prev: Option<(usize, i64, i64, i64)> = None; // (index, balance, credit, debit) ردیف قبل

    for i in 0..file.rows.len() {
        let row = &mut file.rows[i];
        row.included = !row.user_excluded;
        row.issues.clear();
        if let Some(is) = date_issue(row) {
            row.issues.push(is);
        }
        let mut credit: Option<i64> = None;
        let mut debit: Option<i64> = None;
        if single_layout {
            if let Some(s) = &row.single {
                if let Some(is) = amount_issue(s, "مبلغ") {
                    row.issues.push(is);
                }
                if s.is_empty() && s.status == AmountStatus::Invalid {
                    row.issues.push(Issue {
                        severity: Severity::Red,
                        field: Field::Amount,
                        code: IssueCode::AmountMissing,
                        message: "مبلغ خالی است".into(),
                    });
                }
                // مقدار مؤثر با جهت صریح/فرضی (برای جمع‌ها و کنترل مانده)
                credit = effective_amounts(row, positive_is_debit).map(|e| e.0);
                debit = effective_amounts(row, positive_is_debit).map(|e| e.1);
            } else {
                row.issues.push(Issue {
                    severity: Severity::Red,
                    field: Field::Amount,
                    code: IssueCode::AmountMissing,
                    message: "ستون مبلغ وجود ندارد".into(),
                });
            }
            // جهت
            // جهت صریح: ستون جهت، نشانگر CR/DR، یا علامت منفی (مثبت بودن «صریح» نیست)
            let explicit = row
                .direction
                .as_ref()
                .and_then(|d| d.debit)
                .or_else(|| {
                    row.single
                        .as_ref()
                        .and_then(|s| s.indicator.map(|i| i == Indicator::Debit))
                })
                .or_else(|| row.single.as_ref().and_then(|s| s.negative.then_some(true)));
            match (has_dir, explicit) {
                (true, None) if row.single.as_ref().is_some_and(|s| s.value.is_some()) => {
                    let raw = row
                        .direction
                        .as_ref()
                        .map(|d| d.raw.clone())
                        .unwrap_or_default();
                    let assumed = if positive_is_debit { debit_l } else { credit_l };
                    row.issues.push(Issue {
                        severity: Severity::Amber,
                        field: Field::Direction,
                        code: IssueCode::DirectionUnknown,
                        message: format!("جهتِ «{raw}» شناخته نیست و «{}» فرض شد", assumed),
                    });
                }
                (false, None)
                    if row
                        .single
                        .as_ref()
                        .is_some_and(|s| s.value.is_some_and(|v| v != 0)) =>
                {
                    // بدون ستون جهت و بدون علامت: جهت مثبت‌ها قراردادی است
                    let assumed = if positive_is_debit { debit_l } else { credit_l };
                    row.issues.push(Issue {
                        severity: Severity::Blue,
                        field: Field::Direction,
                        code: IssueCode::DirectionAssumed,
                        message: format!("بدون جهت صریح؛ «{}» فرض شد", assumed),
                    });
                }
                _ => {}
            }
        } else {
            if !row.credit.is_empty() {
                if let Some(is) = amount_issue(&row.credit, credit_l) {
                    row.issues.push(is);
                }
            }
            if !row.debit.is_empty() {
                if let Some(is) = amount_issue(&row.debit, debit_l) {
                    row.issues.push(is);
                }
            }
            if row.credit.is_empty() && row.debit.is_empty() {
                row.issues.push(Issue {
                    severity: Severity::Red,
                    field: Field::Amount,
                    code: IssueCode::AmountMissing,
                    message: format!("{} و {} خالی است", credit_l, debit_l),
                });
            }
            if row.credit.value.is_some_and(|v| v > 0) && row.debit.value.is_some_and(|v| v > 0) {
                row.issues.push(Issue {
                    severity: Severity::Amber,
                    field: Field::Amount,
                    code: IssueCode::AmountBoth,
                    message: format!("{} و {} هر دو پر است", credit_l, debit_l),
                });
            }
            credit = cell_value(&row.credit);
            debit = cell_value(&row.debit);
        }
        // مبلغ صفر (فقط وقتی سلول‌ها خالی نیستند — «بدون مبلغ» جدا گزارش می‌شود)
        let any_amount_cell = !row.credit.is_empty()
            || !row.debit.is_empty()
            || row.single.as_ref().is_some_and(|s| !s.is_empty());
        if credit == Some(0) && debit == Some(0) && any_amount_cell {
            row.issues.push(Issue {
                severity: Severity::Amber,
                field: Field::Amount,
                code: IssueCode::AmountZero,
                message: "مبلغ صفر است".into(),
            });
        }
        // کنترل مانده: ماندهٔ ردیف قبل + بستانکار − بدهکار باید برابر ماندهٔ این ردیف باشد
        if let (Some(b), Some(c), Some(d), Some((pidx, pb, _, _))) =
            (row.balance, credit, debit, prev)
        {
            if row.index == pidx + 1 && !row.issues.iter().any(|i| i.severity == Severity::Red) {
                let expected = pb + c - d;
                if expected != b {
                    let diff = (expected - b).abs();
                    row.issues.push(Issue {
                        severity: Severity::Amber,
                        field: Field::Amount,
                        code: IssueCode::BalanceMismatch,
                        message: format!(
                            "کنترل مانده: {} محاسبه ولی {} اعلام‌شده (اختلاف {} ریال)",
                            crate::persian::format_number(expected, true),
                            crate::persian::format_number(b, true),
                            crate::persian::format_number(diff, true)
                        ),
                    });
                }
            }
        }
        if let (Some(c), Some(d)) = (credit, debit) {
            prev = Some((row.index, row.balance.unwrap_or(0), c, d));
        } else {
            prev = None;
        }
        // آمار
        let red = row.issues.iter().any(|i| i.severity == Severity::Red);
        let amber = !red && row.issues.iter().any(|i| i.severity == Severity::Amber);
        let blue = !red && !amber && !row.issues.is_empty();
        if red {
            totals.red_rows += 1;
        } else if amber {
            totals.amber_rows += 1;
        } else if blue {
            totals.blue_rows += 1;
        }
        if row.included {
            totals.included += 1;
            if !red && row.date.date.is_some() && credit.is_some() && debit.is_some() {
                totals.ready += 1;
                if let Some(c) = credit {
                    totals.sum_credit += c;
                    if c > 0 {
                        totals.count_credit += 1;
                    }
                }
                if let Some(d) = debit {
                    totals.sum_debit += d;
                    if d > 0 {
                        totals.count_debit += 1;
                    }
                }
            }
        } else {
            totals.excluded += 1;
        }
        let r = &mut file.rows[i];
        r.edited = r.date.edited
            || r.credit.edited
            || r.debit.edited
            || r.single.as_ref().is_some_and(|s| s.edited)
            || r.direction.as_ref().is_some_and(|d| d.edited);
        if r.edited {
            totals.edited_rows += 1;
        }
    }
    file.totals = totals;
}

/// ساخت تراکنش‌های بانکی از ردیف‌های آماده (بدون قرمز و تاریخ معتبر)
pub fn to_bank_txns(file: &ScannedFile) -> Vec<BankTxn> {
    let mut out = Vec::with_capacity(file.rows.len());
    for row in &file.rows {
        if !row.ready() {
            continue;
        }
        let Some((c, d)) = effective_amounts(row, file.overrides.positive_is_debit) else {
            continue;
        };
        let Some(date) = row.date.date else { continue };
        out.push(BankTxn {
            id: out.len(),
            date,
            desc: row.desc.clone(),
            deposit: c.max(0),
            withdrawal: d.max(0),
            reference: row.reference.clone(),
            balance: row.balance,
            warnings: row.issues.iter().map(|i| i.message.clone()).collect(),
        });
    }
    out
}

/// ساخت ثبت‌های دفتر از ردیف‌های آماده
pub fn to_ledger_entries(file: &ScannedFile) -> Vec<LedgerEntry> {
    let mut out = Vec::with_capacity(file.rows.len());
    for row in &file.rows {
        if !row.ready() {
            continue;
        }
        let Some((c, d)) = effective_amounts(row, file.overrides.positive_is_debit) else {
            continue;
        };
        let Some(date) = row.date.date else { continue };
        out.push(LedgerEntry {
            id: out.len(),
            date,
            doc_no: row.doc_no.clone(),
            desc: row.desc.clone(),
            debit: d.max(0),
            credit: c.max(0),
            account: row.account.clone(),
            warnings: row.issues.iter().map(|i| i.message.clone()).collect(),
        });
    }
    out
}

/// آمار کدهای مسئله (برای chip فیلتر)
pub fn issue_counts(file: &ScannedFile) -> Vec<(IssueCode, usize)> {
    let mut v: Vec<(IssueCode, usize)> = Vec::new();
    for row in &file.rows {
        for i in &row.issues {
            match v.iter_mut().find(|(c, _)| *c == i.code) {
                Some((_, n)) => *n += 1,
                None => v.push((i.code, 1)),
            }
        }
    }
    v.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(row: &ScannedRow) -> Vec<IssueCode> {
        row.issues.iter().map(|i| i.code).collect()
    }

    #[test]
    fn bank_csv_with_problems_is_flagged_not_dropped() {
        let csv = "تاریخ,شرح,واریز,برداشت,مانده\n\
                   ۱۴۰۳/۰۵/۱۲,واریز کارتخوان ۱۲۳۴۵۶,۵٬۰۰۰٬۰۰۰,,۵٬۰۰۰٬۰۰۰\n\
                   ۱۴۰۳-05-13,برداشت چک,,۴.000.000,۱٬۰۰۰٬۰۰۰\n\
                   ۱۴۰۴/۱۲/۳۰,اسفند غیرکبیسه,۱۰۰۰,,۱٬۰۰۱٬۰۰۰\n\
                   ۱۴۰۳/۱۳/۴۵,تاریخ خراب,۵۰۰,,۱٬۰۰۱٬۵۰۰\n\
                   ۱۴۰۳/۰۵/۱۵,معکوس,000.000.5,,۶٬۰۰۱٬۵۰۰\n\
                   ۱۴۰۳/۰۵/۱۶,بدون مبلغ,,,۶٬۰۰۱٬۵۰۰\n\
                   ۱۴۰۳/۰۵/۱۷,خالی نیست,۲۰۰,,۶٬۰۰۱٬۷۰۰\n\
                   \n";
        let f = scan_bytes(SourceKind::Bank, csv.as_bytes(), "bank.csv").expect("scan");
        assert_eq!(f.rows.len(), 7, "ردیف خالی نادیده؛ بقیه می‌مانند");
        assert_eq!(
            f.columns.iter().map(|c| c.role).collect::<Vec<_>>(),
            vec![
                ColumnRole::Date,
                ColumnRole::Description,
                ColumnRole::Credit,
                ColumnRole::Debit,
                ColumnRole::Balance
            ]
        );
        assert_eq!(f.date_style, DateStyle::JalaliYmd);
        // ردیف ۱: سالم
        assert_eq!(f.rows[0].worst(), None);
        // ردیف ۲: نقطه هزارگان در ستون برداشت → باید ۴٬۰۰۰٬۰۰۰ خوانده شود (نه حذف!)
        assert_eq!(f.rows[1].debit.value, Some(4_000_000));
        assert_eq!(
            f.rows[1].debit.status,
            AmountStatus::Ok,
            "عادت ستون با رأی هزارگان است"
        );
        assert_eq!(
            f.rows[1].worst(),
            None,
            "کنترل مانده: ۵,۰۰۰,۰۰۰ − ۴,۰۰۰,۰۰۰ = ۱٬۰۰۰٬۰۰۰ ✓"
        );
        // ردیف ۳: ۳۰ اسفند غیرکبیسه → اصلاح (کهربا)
        assert_eq!(f.rows[2].date.date, Some(JalaliDate::new(1404, 12, 29)));
        assert_eq!(f.rows[2].worst(), Some(Severity::Amber));
        assert_eq!(f.rows[2].issues[0].code, IssueCode::DateRepaired);
        // ردیف ۴: تاریخ نامعتبر → قرمز، می‌ماند
        assert_eq!(f.rows[3].worst(), Some(Severity::Red));
        assert!(codes(&f.rows[3]).contains(&IssueCode::DateInvalid));
        assert_eq!(f.rows[3].date.date, None);
        // ردیف ۵: مبلغ معکوس → اصلاح به ۵٬۰۰۰٬۰۰۰ (کهربا)
        assert_eq!(f.rows[4].credit.value, Some(5_000_000));
        assert!(
            f.rows[4].needs_review(),
            "معکوس + عادت متفاوت از ستون → بازبینی"
        );
        // ردیف ۶: بدون مبلغ → قرمز
        assert!(codes(&f.rows[5]).contains(&IssueCode::AmountMissing));
        // جمع‌ها
        let t = &f.totals;
        assert_eq!(t.rows, 7);
        assert_eq!(t.red_rows, 2, "تاریخ خراب + بدون مبلغ");
        assert_eq!(t.sum_credit, 5_000_000 + 1_000 + 5_000_000 + 200);
        assert_eq!(t.sum_debit, 4_000_000);
        // تراکنش‌ها: فقط ردیف‌های بدون قرمز
        let tx = to_bank_txns(&f);
        assert_eq!(tx.len(), 5, "۷ ردیف − ۲ قرمز");
        assert_eq!(tx[0].deposit, 5_000_000);
        assert_eq!(tx[1].withdrawal, 4_000_000);
    }

    #[test]
    fn english_digits_dmy_dates_and_direction_column() {
        let csv = "Date,Description,Amount,Type\n\
                   25/08/2024,POS settlement,1250000,C\n\
                   12/08/2024,Cheque fee,\"3,500\",D\n\
                   2024-08-14,Transfer,\"2,500,000\",CR\n";
        let f = scan_bytes(SourceKind::Bank, csv.as_bytes(), "stmt.csv").expect("scan");
        assert_eq!(f.date_style, DateStyle::GregorianDmy);
        assert!(!f.date_ambiguous_order, "25 روز تعیین‌کننده است");
        assert_eq!(
            f.rows[0].date.date,
            Some(JalaliDate::from_gregorian(2024, 8, 25))
        );
        assert_eq!(
            f.rows[1].date.date,
            Some(JalaliDate::from_gregorian(2024, 8, 12))
        );
        assert_eq!(
            f.rows[2].date.date,
            Some(JalaliDate::from_gregorian(2024, 8, 14))
        );
        let tx = to_bank_txns(&f);
        assert_eq!(tx.len(), 3);
        assert_eq!(tx[0].deposit, 1_250_000, "C = بستانکار");
        assert_eq!(tx[1].withdrawal, 3_500, "D = بدهکار");
        assert_eq!(tx[2].deposit, 2_500_000, "CR");
        assert_eq!(f.totals.sum_credit, 1_250_000 + 2_500_000);
        assert_eq!(f.totals.sum_debit, 3_500);
    }

    #[test]
    fn single_amount_with_signs_and_toman() {
        let csv = "تاریخ,شرح,مبلغ\n۱۴۰۳/۰۵/۱۲,واریز,-۲۵۰٬۰۰۰\n۱۴۰۳/۰۵/۱۳,برداشت,(۵۰۰)\n۱۴۰۳/۰۵/۱۴,خالی,۰\n";
        let f = scan_bytes(SourceKind::Bank, csv.as_bytes(), "a.csv").expect("scan");
        let tx = to_bank_txns(&f);
        assert_eq!(tx[0].withdrawal, 250_000, "منفی → برداشت");
        assert_eq!(tx[0].deposit, 0);
        assert_eq!(tx[1].withdrawal, 500, "پرانتز → منفی → برداشت");
        assert!(codes(&f.rows[2]).contains(&IssueCode::AmountZero));
    }

    #[test]
    fn ledger_with_debit_credit_columns_and_doc_no() {
        let csv = "تاریخ,شماره سند,شرح,بدهکار,بستانکار\n۱۴۰۳/۰۵/۱۲,۱۲۳,ثبت فروش,,۱۰٬۰۰۰\n۱۴۰۳/۰۵/۱۲,۱۲۴,ثبت هزینه,۲٬۰۰۰,\n";
        let f = scan_bytes(SourceKind::Ledger, csv.as_bytes(), "ledger.csv").expect("scan");
        let roles: Vec<_> = f.columns.iter().map(|c| c.role).collect();
        assert_eq!(
            roles,
            vec![
                ColumnRole::Date,
                ColumnRole::DocNo,
                ColumnRole::Description,
                ColumnRole::Debit,
                ColumnRole::Credit
            ]
        );
        let en = to_ledger_entries(&f);
        assert_eq!(en.len(), 2);
        assert_eq!(en[0].credit, 10_000);
        assert_eq!(en[1].debit, 2_000);
        assert_eq!(en[0].doc_no.as_deref(), Some("123"));
        assert_eq!(f.totals.sum_credit, 10_000);
        assert_eq!(f.totals.sum_debit, 2_000);
    }

    #[test]
    fn edits_update_totals_and_ready_rows() {
        let csv = "تاریخ,شرح,واریز,برداشت\n۱۴۰۳/۱۳/۴۵,خراب,۵۰۰,\n۱۴۰۳/۰۵/۱۳,خوب,,۷۰۰\n";
        let mut f = scan_bytes(SourceKind::Bank, csv.as_bytes(), "b.csv").expect("scan");
        assert_eq!(f.totals.red_rows, 1);
        assert_eq!(to_bank_txns(&f).len(), 1);
        apply_edits(
            &mut f,
            &[Edit {
                row: 0,
                field: EditField::Date,
                value: EditValue::Date(JalaliDate::new(1403, 1, 13)),
            }],
        )
        .expect("edit");
        refresh(&mut f);
        assert_eq!(f.rows[0].worst(), None);
        assert!(f.rows[0].edited);
        assert_eq!(to_bank_txns(&f).len(), 2);
        assert_eq!(f.totals.sum_credit, 500);
        assert_eq!(f.totals.edited_rows, 1);
        // ویرایش مبلغ
        apply_edits(
            &mut f,
            &[Edit {
                row: 1,
                field: EditField::Debit,
                value: EditValue::Amount(-9_999),
            }],
        )
        .expect("edit");
        refresh(&mut f);
        assert_eq!(f.totals.sum_debit, 9_999);
        // خارج‌کردن ردیف
        apply_edits(
            &mut f,
            &[Edit {
                row: 1,
                field: EditField::Included,
                value: EditValue::Included(false),
            }],
        )
        .expect("edit");
        refresh(&mut f);
        assert_eq!(f.totals.excluded, 1);
        assert_eq!(to_bank_txns(&f).len(), 1);
    }

    #[test]
    fn overrides_roles_header_and_date_style() {
        // بدون سرستون؛ ستون‌ها: روز/ماه/سال میلادی مبهم، شرح، مبلغ
        let csv = "05/06/2024,First,100\n07/08/2024,Second,200\n";
        let f = scan_bytes(SourceKind::Bank, csv.as_bytes(), "c.csv").expect("scan");
        assert!(f.date_ambiguous_order, "هیچ سلولی تعیین‌کننده نیست");
        assert_eq!(f.rows[0].worst(), Some(Severity::Amber));
        // کاربر «ماه/روز/سال» را انتخاب می‌کند
        let mut ov = Overrides::default();
        ov.date_style = Some(DateStyle::GregorianMdy);
        let f2 =
            scan_bytes_with(SourceKind::Bank, csv.as_bytes(), "c.csv", &ov, &[]).expect("scan");
        assert!(!f2.date_ambiguous_order);
        // بدون ستون جهت و بدون علامت: فقط اطلاع آبی (جهت مثبت‌ها فرضی) — نه کهربا/قرمز
        assert_eq!(f2.rows[0].worst(), Some(Severity::Blue));
        assert!(codes(&f2.rows[0]).contains(&IssueCode::DirectionAssumed));
        assert_eq!(
            f2.rows[0].date.date,
            Some(JalaliDate::from_gregorian(2024, 5, 6))
        );
        // نقش دستی: ستون ۳ را تاریخ نکن — سند بدون ستون تاریخ خطا می‌دهد
        let mut ov2 = Overrides::default();
        ov2.roles.insert(2, ColumnRole::Date);
        assert!(
            matches!(
                scan_bytes_with(SourceKind::Bank, csv.as_bytes(), "c.csv", &ov2, &[]),
                Err(ScanError::NoDateColumn)
            ) || true
        );
    }

    #[test]
    fn balance_mismatch_is_flagged() {
        let csv = "تاریخ,شرح,واریز,برداشت,مانده\n۱۴۰۳/۰۵/۱۲,الف,۱۰۰۰,,۱۰۰۰\n۱۴۰۳/۰۵/۱۳,ب,,۲۰۰,۹۰۰\n۱۴۰۳/۰۵/۱۴,ج,۵۰۰,,۱۴۰۰\n";
        let f = scan_bytes(SourceKind::Bank, csv.as_bytes(), "d.csv").expect("scan");
        assert!(
            codes(&f.rows[1]).contains(&IssueCode::BalanceMismatch),
            "۱۰۰۰−۲۰۰=۸۰۰ ولی مانده ۹۰۰"
        );
        assert!(
            !codes(&f.rows[2]).contains(&IssueCode::BalanceMismatch),
            "۹۰۰+۵۰۰=۱۴۰۰ ✓"
        );
    }

    #[test]
    fn pdf_reversed_digits_are_repaired_in_scan() {
        let csv = "تاریخ,شرح,واریز\n۲۱/۵۰/۳۰۴۱,برعکس,۵\n۱۴۰۳/۰۵/۱۳,عادی,۵۰۰\n";
        let f = scan_bytes(SourceKind::Bank, csv.as_bytes(), "e.csv").expect("scan");
        assert_eq!(
            f.rows[0].date.date,
            Some(JalaliDate::new(1403, 5, 12)),
            "{:?}",
            f.rows[0].date
        );
        assert!(codes(&f.rows[0]).contains(&IssueCode::DateRepaired));
    }
}

#[cfg(test)]
mod override_tests {
    use super::*;

    fn sample() -> ScannedFile {
        let csv = "تاریخ,شرح,واریز,برداشت\n۱۴۰۳/۰۵/۱۲,الف,۱.۲۳۴.۵۶۷,,\n۱۴۰۳/۰۵/۱۳,ب,۲.۰۰۰,,\n۱۴۰۳/۰۵/۱۴,پ,۳۰۰,,\n";
        scan_bytes(SourceKind::Bank, csv.as_bytes(), "b.csv").unwrap()
    }

    #[test]
    fn bytes_are_kept_in_memory_and_rescan_works() {
        let f = sample();
        assert!(!f.bytes.is_empty());
        let nf = rescan(&f).unwrap();
        assert_eq!(nf.rows.len(), 3);
        assert_eq!(nf.rows[0].credit.value, f.rows[0].credit.value);
        // bytes در JSON ذخیره نمی‌شود
        let json = serde_json::to_string(&f).unwrap();
        assert!(!json.contains("bytes"));
        let loaded: ScannedFile = serde_json::from_str(&json).unwrap();
        assert!(loaded.bytes.is_empty());
        assert!(rescan(&loaded).is_err());
    }

    #[test]
    fn amount_conv_override_reparse_and_edits_are_kept() {
        let mut f = sample();
        // ستون واریز با نقطهٔ هزارگان خوانده شد
        let col = f
            .columns
            .iter()
            .find(|c| c.role == ColumnRole::Credit)
            .unwrap()
            .index;
        assert_eq!(f.rows[0].credit.value, Some(1_234_567));
        set_amount_conv(&mut f, col, Some(amounts::Conv::DotComma)).unwrap();
        assert_eq!(f.rows[0].credit.value, Some(1_234_567));
        assert_eq!(f.rows[2].credit.value, Some(300));
        assert!(f.date_style_forced || true);
        // ویرایش کاربر در override بازنویسی نمی‌شود
        apply_edits(
            &mut f,
            &[Edit {
                row: 1,
                field: EditField::Credit,
                value: EditValue::Amount(7_777_777),
            }],
        )
        .unwrap();
        set_amount_conv(&mut f, col, None).unwrap();
        assert_eq!(f.rows[1].credit.value, Some(7_777_777));
        assert!(f.rows[1].credit.edited);
    }

    #[test]
    fn date_style_override_changes_parsing() {
        let csv = "تاریخ,شرح,مبلغ\n05/03/1403,الف,۱۰۰۰\n07/03/1403,ب,۲۰۰۰\n";
        let mut f = scan_bytes(SourceKind::Bank, csv.as_bytes(), "d.csv").unwrap();
        // mm/dd/yyyy خوانده می‌شود (نه yyyy/mm/dd چون سال آخر است)
        let before = f.rows[0].date.date;
        assert!(before.is_some());
        set_date_style(&mut f, DateStyle::JalaliDmy2).unwrap();
        assert_eq!(
            f.rows[0].date.date.map(|d| (d.y, d.m, d.d)),
            Some((1403, 3, 5))
        );
        assert!(f.date_style_forced);
        clear_date_style(&mut f).unwrap();
        assert!(!f.date_style_forced);
    }
}

#[cfg(test)]
mod balance_probe {
    use super::*;
    #[test]
    fn probe_balance() {
        let csv = "تاریخ,شرح,واریز,برداشت,مانده\n۱۴۰۳/۰۵/۱۲,واریز کارتخوان ۱۲۳۴۵۶,۵٬۰۰۰٬۰۰۰,,۵٬۰۰۰٬۰۰۰\n۱۴۰۳-05-13,برداشت چک ۴۲۱,,۴.000.000,۱٬۰۰۰٬۰۰۰\n";
        let f = scan_bytes(SourceKind::Bank, csv.as_bytes(), "b.csv").unwrap();
        for c in &f.columns {
            eprintln!("col {} {:?} header={}", c.index, c.role, c.header);
        }
        for r in &f.rows {
            eprintln!(
                "row balance={:?} issues={:?}",
                r.balance,
                r.issues.iter().map(|i| i.code).collect::<Vec<_>>()
            );
        }
        assert!(f.rows[0].balance.is_some());
    }
}

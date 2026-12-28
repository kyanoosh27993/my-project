//! تجزیهٔ هوشمند تاریخ — همهٔ فرمت‌های رایج فارسی/انگلیسی با **رأی‌گیری در سطح ستون** (موج ۲).
//!
//! اصول:
//! - هیچ ردیفی به‌خاطر تاریخ نامفهوم بی‌صدا حذف نمی‌شود؛ وضعیت هر سلول با [`DateStatus`] برمی‌گردد
//!   تا در رابط رنگی و قابل ویرایش باشد.
//! - فرمت در **سطح ستون** تصمیم می‌گیرد (رأی‌گیری بین [`DateStyle`]ها) تا یک ستون با دو تفسیر
//!   متفاوت خوانده نشود؛ سلولی که با فرمت ستون نمی‌خواند پرچم می‌خورد.
//! - تاریخ میلادی به جلالی تبدیل می‌شود تا مغایرت‌گیری روی یک تقویم انجام شود.
//! - الگوهای خرابِ استخراج از PDF (ارقام معکوس، روز/ماه جابه‌جا، ۳۰ اسفند غیرکبیسه) در حد امن
//!   «اصلاح» و با هشدار گزارش می‌شوند.

use serde::{Deserialize, Serialize};

use crate::jalali::JalaliDate;

/// فرمت‌های شناخته‌شده
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DateStyle {
    Unknown,
    /// جلالی سال/ماه/روز با سال کامل: «۱۴۰۳/۰۵/۱۲»، «1403-5-12»، «۱۴۰۳ ۵ ۱۲»
    JalaliYmd,
    /// جلالی روز/ماه/سال با سال کامل: «۱۲/۰۵/۱۴۰۳»
    JalaliDmy,
    /// جلالی سال دومرقمی در ابتدا: «۰۳/۰۵/۱۲»، «03-05-12»
    JalaliYmd2,
    /// جلالی سال دومرقمی در انتها: «۱۲/۰۵/۰۳»
    JalaliDmy2,
    /// جلالی فشرده بدون جداکننده: «۱۴۰۳۰۵۱۲»
    JalaliCompact,
    /// جلالی با نام ماه: «۱۲ مرداد ۱۴۰۳»، «۱۲مرداد۱۴۰۳»
    JalaliNamed,
    /// میلادی سال/ماه/روز: «2024-08-12»، «2024/08/12»
    GregorianYmd,
    /// میلادی روز/ماه/سال: «12/08/2024»، «12-08-2024»، «12/08/24»
    GregorianDmy,
    /// میلادی ماه/روز/سال (آمریکایی): «08/12/2024»
    GregorianMdy,
    /// میلادی با نام ماه: «12 Aug 2024»، «Aug 12, 2024»
    GregorianNamed,
    /// سریال اکسل (عدد خالص): «45861»، «45861.5»
    ExcelSerial,
}

impl DateStyle {
    pub const ALL: [DateStyle; 11] = [
        DateStyle::JalaliYmd,
        DateStyle::JalaliDmy,
        DateStyle::JalaliYmd2,
        DateStyle::JalaliDmy2,
        DateStyle::JalaliCompact,
        DateStyle::JalaliNamed,
        DateStyle::GregorianYmd,
        DateStyle::GregorianDmy,
        DateStyle::GregorianMdy,
        DateStyle::GregorianNamed,
        DateStyle::ExcelSerial,
    ];

    pub fn label_fa(self) -> &'static str {
        match self {
            DateStyle::Unknown => "نامشخص",
            DateStyle::JalaliYmd => "شمسی سال/ماه/روز",
            DateStyle::JalaliDmy => "شمسی روز/ماه/سال",
            DateStyle::JalaliYmd2 => "شمسی سال/ماه/روز با سال دومرقمی",
            DateStyle::JalaliDmy2 => "شمسی روز/ماه/سال با سال دومرقمی",
            DateStyle::JalaliCompact => "شمسی بدون جداکننده",
            DateStyle::JalaliNamed => "شمسی با نام ماه",
            DateStyle::GregorianYmd => "میلادی سال/ماه/روز",
            DateStyle::GregorianDmy => "میلادی روز/ماه/سال",
            DateStyle::GregorianMdy => "میلادی ماه/روز/سال",
            DateStyle::GregorianNamed => "میلادی با نام ماه",
            DateStyle::ExcelSerial => "تاریخ اکسل (سریال)",
        }
    }

    pub fn is_gregorian(self) -> bool {
        matches!(
            self,
            DateStyle::GregorianYmd
                | DateStyle::GregorianDmy
                | DateStyle::GregorianMdy
                | DateStyle::GregorianNamed
        )
    }

    /// اولویت هنگام تساوی رأی‌ها (کوچک‌تر = محتمل‌تر در اسناد ایرانی)
    fn priority(self) -> u8 {
        match self {
            DateStyle::JalaliYmd => 0,
            DateStyle::JalaliCompact => 1,
            DateStyle::GregorianYmd => 2,
            DateStyle::ExcelSerial => 3,
            DateStyle::JalaliNamed => 4,
            DateStyle::GregorianNamed => 5,
            DateStyle::JalaliYmd2 => 6,
            DateStyle::JalaliDmy => 7,
            DateStyle::JalaliDmy2 => 7,
            DateStyle::GregorianDmy => 8,
            DateStyle::GregorianMdy => 9,
            DateStyle::Unknown => 10,
        }
    }
}

/// وضعیت یک سلول تاریخ
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateStatus {
    /// بدون مشکل
    Ok,
    /// برنامه خودش اصلاح کرد (روز ۳۰ اسفند غیرکبیسه → ۲۹، ارقام معکوس، روز/ماه جابه‌جا)
    Repaired,
    /// تفسیر جایگزین هم ممکن است و کاربر باید نگاهی بیندازد
    Ambiguous,
    /// تاریخ نامعتبر است و باید اصلاح شود
    Invalid,
}

impl DateStatus {
    pub fn label_fa(self) -> &'static str {
        match self {
            DateStatus::Ok => "سالم",
            DateStatus::Repaired => "اصلاح‌شده",
            DateStatus::Ambiguous => "نیازمند بررسی",
            DateStatus::Invalid => "نامعتبر",
        }
    }
}

/// نتیجهٔ تجزیهٔ یک سلول تاریخ
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedDate {
    pub date: Option<JalaliDate>,
    pub status: DateStatus,
    /// فرمتی که با آن خوانده شد (برای سلول نامعتبر: None)
    pub style: Option<DateStyle>,
    /// توضیح فارسی برای کاربر (خالی اگر مشکلی نیست)
    pub note: String,
}

impl ParsedDate {
    fn ok(date: JalaliDate, style: DateStyle) -> Self {
        ParsedDate {
            date: Some(date),
            status: DateStatus::Ok,
            style: Some(style),
            note: String::new(),
        }
    }
    fn flagged(date: JalaliDate, style: DateStyle, status: DateStatus, note: String) -> Self {
        ParsedDate {
            date: Some(date),
            status,
            style: Some(style),
            note,
        }
    }
    pub fn invalid(note: String) -> Self {
        ParsedDate {
            date: None,
            status: DateStatus::Invalid,
            style: None,
            note,
        }
    }
    pub fn needs_review(&self) -> bool {
        self.status != DateStatus::Ok
    }
}

/// یک تفسیر ممکن از سلول (برای رأی‌گیری در سطح ستون)
#[derive(Clone, Debug, PartialEq, Eq)]
struct Candidate {
    style: DateStyle,
    date: JalaliDate,
    /// بدون اصلاح و بدون ابهام است؟
    clean: bool,
    note: String,
}

/// نتیجهٔ تصمیم در سطح ستون
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DateColumn {
    /// فرمت برنده (یا نامشخص)
    pub style: DateStyle,
    /// هر سلول (همان تعداد ورودی)
    pub cells: Vec<ParsedDate>,
    /// کل ستونِ روز/ماه/سال یا ماه/روز/سال مبهم است (هیچ سلولی تعیین‌کننده نیست)
    pub ambiguous_order: bool,
    /// تعداد سلول‌هایی که با فرمت دیگری خوانده شدند
    pub mixed_cells: usize,
    /// تعداد سلول‌های نامعتبر (شامل خالی)
    pub invalid_cells: usize,
    pub note: String,
}

// ---------------------------------------------------------------------------
// ابزار
// ---------------------------------------------------------------------------

const SEPARATORS: &[char] = &[
    '/', '\\', '-', '.', '_', ',', '|', '٬', '،', ':', '*', '#', '؛',
];

const PERSIAN_MONTHS: [(&str, u8); 12] = [
    ("فروردین", 1),
    ("اردیبهشت", 2),
    ("خرداد", 3),
    ("تیر", 4),
    ("مرداد", 5),
    ("شهریور", 6),
    ("مهر", 7),
    ("آبان", 8),
    ("آذر", 9),
    ("دی", 10),
    ("بهمن", 11),
    ("اسفند", 12),
];

const ENGLISH_MONTHS: [(&str, u8); 24] = [
    ("january", 1),
    ("jan", 1),
    ("february", 2),
    ("feb", 2),
    ("march", 3),
    ("mar", 3),
    ("april", 4),
    ("apr", 4),
    ("may", 5),
    ("june", 6),
    ("jun", 6),
    ("july", 7),
    ("jul", 7),
    ("august", 8),
    ("aug", 8),
    ("september", 9),
    ("sep", 9),
    ("sept", 9),
    ("october", 10),
    ("oct", 10),
    ("november", 11),
    ("nov", 11),
    ("december", 12),
    ("dec", 12),
];

const PERSIAN_WEEKDAYS: [&str; 10] = [
    "شنبه",
    "یکشنبه",
    "یک‌شنبه",
    "دوشنبه",
    "سه‌شنبه",
    "سهشنبه",
    "چهارشنبه",
    "چهارشنبه",
    "پنجشنبه",
    "جمعه",
];

const ENGLISH_WEEKDAYS: [&str; 15] = [
    "saturday",
    "sat",
    "sunday",
    "sun",
    "monday",
    "mon",
    "tuesday",
    "tue",
    "tues",
    "wednesday",
    "wed",
    "thursday",
    "thu",
    "friday",
    "fri",
];

fn is_gregorian_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn gregorian_days_in_month(y: i32, m: u8) -> u8 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_gregorian_leap(y) => 29,
        2 => 28,
        _ => 0,
    }
}

fn fa(n: i64) -> String {
    crate::persian::to_persian_digits(&n.to_string())
}

fn month_name_fa(m: u8) -> &'static str {
    PERSIAN_MONTHS
        .iter()
        .find(|(_, i)| *i == m)
        .map(|(n, _)| *n)
        .unwrap_or("")
}

fn is_persian_letter(c: char) -> bool {
    ('\u{0600}'..='\u{06FF}').contains(&c) && c.is_alphabetic()
}

/// ارقام فارسی/عربی → ASCII، حذف نویسه‌های کنترلی، یکسان‌سازی حروف و فشرده‌سازی فاصله‌ها
pub fn normalize(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut last_space = true;
    let chars: Vec<char> = raw.trim().chars().collect();
    for (i, ch) in chars.iter().enumerate() {
        let mut c = *ch;
        if c == '\u{200C}' {
            // نیم‌فاصله فقط بین دو رقم حذف می‌شود؛ در کلمات (سه‌شنبه) حفظ می‌شود
            let prev_digit = i > 0 && chars[i - 1].is_numeric();
            let next_digit = chars.get(i + 1).is_some_and(|n| n.is_numeric());
            if prev_digit && next_digit {
                // جداکننده تلقی می‌شود تا گروه‌ها در هم نیفتند
                if !last_space {
                    out.push(' ');
                    last_space = true;
                }
                continue;
            }
            out.push(c);
            last_space = false;
            continue;
        }
        c = match c {
            '\u{06F0}'..='\u{06F9}' => {
                char::from_u32('0' as u32 + (c as u32 - 0x06F0)).unwrap_or(c)
            }
            '\u{0660}'..='\u{0669}' => {
                char::from_u32('0' as u32 + (c as u32 - 0x0660)).unwrap_or(c)
            }
            '\u{066C}' | '\u{066B}' | '\u{2019}' => '.',
            'ي' => 'ی',
            'ك' => 'ک',
            '\u{200D}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
            | '\u{0640}' => continue,
            '\u{064B}'..='\u{065F}' => continue,
            '\u{00A0}' | '\u{2007}' | '\u{202F}' => ' ',
            _ => c,
        };
        if c.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out.trim().to_string()
}

/// حذف زمان (« ۱۴:۳۰:۰۰»، «T10:30:00Z») و روز هفته («شنبه ۱۴۰۳/...»، «Sat 2024-...»)
fn strip_time_and_weekday(s: &str) -> String {
    let mut t = s.to_string();
    if let Some(pos) = t.find([' ', 'T', 't']) {
        let rest = &t[pos..];
        let rest_t = rest.trim_start_matches([' ', 'T', 't']);
        let b = rest_t.as_bytes();
        if b.len() >= 5 && b[0].is_ascii_digit() && b[1].is_ascii_digit() && b[2] == b':' {
            t.truncate(pos);
        }
    }
    let lower = t.to_lowercase();
    for w in PERSIAN_WEEKDAYS.iter().chain(ENGLISH_WEEKDAYS.iter()) {
        if lower.len() > w.len() && lower.starts_with(w) {
            let after = &t[w.len()..];
            if after.starts_with([' ', '-', '/', ',', '.']) {
                t = after
                    .trim_start_matches([' ', '-', '/', ',', '.'])
                    .to_string();
                break;
            }
        }
    }
    t.trim().to_string()
}

fn is_sep(c: char) -> bool {
    SEPARATORS.contains(&c) || c == ' '
}

/// توکن‌های عددی — فقط اگر *همه* توکن‌ها عددی باشند
fn split_numeric_tokens(t: &str) -> Option<Vec<i64>> {
    let mut out = Vec::new();
    for p in t.split(is_sep).filter(|p| !p.is_empty()) {
        if p.is_empty() || p.len() > 8 || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out.push(p.parse().ok()?);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn is_numeric_only(t: &str) -> bool {
    t.chars().any(|c| c.is_ascii_digit()) && t.chars().all(|c| c.is_ascii_digit() || is_sep(c))
}

fn validate_jalali(y: i32, m: u8, d: u8) -> Option<(JalaliDate, Option<String>)> {
    if !(1200..=1500).contains(&y) || !(1..=12).contains(&m) || d == 0 {
        return None;
    }
    let dim = JalaliDate::days_in_month(y, m);
    if d <= dim {
        return Some((JalaliDate::new(y, m, d), None));
    }
    // روزِ یکی بیشتر از پایان ماه (خطای رایج نرم‌افزارها) → بستن با هشدار
    if d == dim + 1 {
        return Some((
            JalaliDate::new(y, m, dim),
            Some(format!(
                "روز {} برای {} {} وجود ندارد و به آخر ماه ({}) اصلاح شد",
                fa(d as i64),
                month_name_fa(m),
                fa(y as i64),
                fa(dim as i64)
            )),
        ));
    }
    None
}

fn validate_gregorian(y: i32, m: u8, d: u8) -> Option<JalaliDate> {
    if !(1800..=2200).contains(&y)
        || !(1..=12).contains(&m)
        || d == 0
        || d > gregorian_days_in_month(y, m)
    {
        return None;
    }
    Some(JalaliDate::from_gregorian(y, m, d))
}

fn expand_jalali_year2(y2: i32) -> i32 {
    if y2 < 60 {
        1400 + y2
    } else {
        1300 + y2
    }
}

/// پنجرهٔ قابل‌قبول برای سال دومرقمیِ گسترش‌یافته (سال جاری ± چند سال)
fn plausible_jalali_year(y: i32) -> bool {
    let today = crate::jalali::today_jalali().y;
    (1378..=today + 2).contains(&y)
}

fn plausible_gregorian_year(y: i32) -> bool {
    (1990..=2035).contains(&y)
}

fn expand_gregorian_year2(y2: i32) -> i32 {
    if y2 < 70 {
        2000 + y2
    } else {
        1900 + y2
    }
}

fn push_jalali(
    out: &mut Vec<Candidate>,
    r: Option<(JalaliDate, Option<String>)>,
    style: DateStyle,
    extra_note: &str,
) {
    if let Some((date, note)) = r {
        let clean = note.is_none() && extra_note.is_empty();
        let note = match (note, extra_note.is_empty()) {
            (Some(n), true) => n,
            (Some(n), false) => format!("{extra_note}؛ {n}"),
            (None, false) => extra_note.to_string(),
            (None, true) => String::new(),
        };
        out.push(Candidate {
            style,
            date,
            clean,
            note,
        });
    }
}

/// «۱۲مرداد۱۴۰۳»، «۱۲ مرداد ۱۴۰۳»، «12 Aug 2024»، «Aug 12, 2024» → (روز، ماه، سال، جلالی؟)
fn parse_named(t: &str) -> Option<(u8, u8, i32, bool)> {
    let lower = t.to_lowercase();
    let mut found: Option<(u8, bool)> = None;
    let mut best_len = 0;
    for (name, m) in PERSIAN_MONTHS.iter() {
        if let Some(p) = lower.find(*name) {
            let before_ok =
                p == 0 || !is_persian_letter(lower[..p].chars().next_back().unwrap_or(' '));
            let after_idx = p + name.len();
            let after_ok = after_idx >= lower.len()
                || !is_persian_letter(lower[after_idx..].chars().next().unwrap_or(' '));
            if (before_ok || *name != "دی") && after_ok && name.len() > best_len {
                found = Some((*m, true));
                best_len = name.len();
            }
        }
    }
    for (name, m) in ENGLISH_MONTHS.iter() {
        if let Some(p) = lower.find(*name) {
            let before_ok = p == 0
                || !lower[..p]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphabetic());
            let after_idx = p + name.len();
            let after_ok = after_idx >= lower.len()
                || !lower[after_idx..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic());
            if before_ok && after_ok && name.len() > best_len {
                found = Some((*m, false));
                best_len = name.len();
            }
        }
    }
    let (m, jalali) = found?;
    // توکن‌های عددی (طول، مقدار) به ترتیب ظهور
    let mut nums: Vec<(usize, i64)> = Vec::new();
    for p in t
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
    {
        if let Ok(v) = p.parse::<i64>() {
            nums.push((p.len(), v));
        }
    }
    // سال: اولین توکن ۴ رقمی؛ اگر نبود آخرین توکن ۲ رقمی
    let year_idx = nums
        .iter()
        .position(|(l, _)| *l == 4)
        .or_else(|| nums.iter().rposition(|(l, _)| *l == 2))?;
    let (yl, yv) = nums[year_idx];
    // روز: توکن ۱ یا ۲ رقمی غیر از سال
    let dayv = nums
        .iter()
        .enumerate()
        .find(|(i, (l, v))| *i != year_idx && *l <= 2 && (1..=31).contains(v))
        .map(|(_, (_, v))| *v)?;
    let y = if yl == 2 {
        if jalali {
            expand_jalali_year2(yv as i32)
        } else {
            expand_gregorian_year2(yv as i32)
        }
    } else {
        yv as i32
    };
    Some((dayv as u8, m, y, jalali))
}

// ---------------------------------------------------------------------------
// تفسیرهای ممکن یک سلول
// ---------------------------------------------------------------------------

/// سال‌محور: (a سال، b، c) → جلالی یا میلادی
fn year_first(
    a: i64,
    b: i64,
    c: i64,
) -> Option<(
    DateStyle,
    Option<(JalaliDate, Option<String>)>,
    Option<JalaliDate>,
)> {
    if (1200..=1500).contains(&a) {
        return Some((
            DateStyle::JalaliYmd,
            validate_jalali(a as i32, b as u8, c as u8),
            None,
        ));
    }
    if (1900..=2200).contains(&a) {
        return Some((
            DateStyle::GregorianYmd,
            None,
            validate_gregorian(a as i32, b as u8, c as u8),
        ));
    }
    None
}

fn candidates_for(t: &str) -> Vec<Candidate> {
    let mut out: Vec<Candidate> = Vec::new();
    if t.is_empty() {
        return out;
    }
    // سریال اکسل (با یا بدون اعشار) — قبل از توکن‌بندی، چون «45861.5» دو توکن می‌شود
    let raw = t.trim();
    if !raw.is_empty()
        && raw.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && raw.bytes().any(|b| b.is_ascii_digit())
        && raw.len() <= 8
    {
        if let Ok(serial) = raw.parse::<f64>() {
            if (20_000.0..=80_000.0).contains(&serial) {
                out.push(Candidate {
                    style: DateStyle::ExcelSerial,
                    date: JalaliDate::from_excel_serial(serial),
                    clean: true,
                    note: String::new(),
                });
            }
        }
    }
    let toks = split_numeric_tokens(t);
    if let Some(tk) = &toks {
        if tk.len() == 3 {
            let (a, b, c) = (tk[0], tk[1], tk[2]);
            // ----- جلالی، سال کامل در ابتدا
            if (1200..=1500).contains(&a) {
                push_jalali(
                    &mut out,
                    validate_jalali(a as i32, b as u8, c as u8),
                    DateStyle::JalaliYmd,
                    "",
                );
                // روز/ماه جابه‌جا: «۱۴۰۳/۲۵/۰۵» → ۱۴۰۳/۰۵/۲۵
                if (out.is_empty() || !out[0].clean) && b > 12 && (1..=12).contains(&c) {
                    let mut tmp = Vec::new();
                    push_jalali(
                        &mut tmp,
                        validate_jalali(a as i32, c as u8, b as u8),
                        DateStyle::JalaliYmd,
                        "روز و ماه جابه‌جا بود و اصلاح شد",
                    );
                    out.extend(tmp);
                }
                // ماهِ سرریز: «۱۴۰۴/۱۳/۰۵» → سال بعد، ماه ۱ (خطای رایج نرم‌افزار)
                if b > 12 && b <= 14 && (1..=31).contains(&c) {
                    let mut tmp = Vec::new();
                    push_jalali(
                        &mut tmp,
                        validate_jalali(a as i32 + 1, b as u8 - 12, c as u8),
                        DateStyle::JalaliYmd,
                        "شمارهٔ ماه بیش از ۱۲ بود (ماه سرریز) و به سال بعد منتقل شد",
                    );
                    out.extend(tmp);
                }
            }
            // ----- جلالی، سال کامل در انتها (روز/ماه/سال)
            if (1200..=1500).contains(&c) && (1..=31).contains(&a) {
                push_jalali(
                    &mut out,
                    validate_jalali(c as i32, b as u8, a as u8),
                    DateStyle::JalaliDmy,
                    "",
                );
            }
            // ----- جلالی، سال دومرقمی در ابتدا (فقط با سال قابل‌قبول)
            if (1..=99).contains(&a) {
                let y = expand_jalali_year2(a as i32);
                if plausible_jalali_year(y) {
                    push_jalali(
                        &mut out,
                        validate_jalali(y, b as u8, c as u8),
                        DateStyle::JalaliYmd2,
                        "",
                    );
                    if b > 12 && (1..=12).contains(&c) {
                        push_jalali(
                            &mut out,
                            validate_jalali(y, c as u8, b as u8),
                            DateStyle::JalaliYmd2,
                            "روز و ماه جابه‌جا بود و اصلاح شد",
                        );
                    }
                }
            }
            // ----- جلالی، سال دومرقمی در انتها (روز/ماه/سال)
            if (1..=99).contains(&c) && (1..=31).contains(&a) {
                let y = expand_jalali_year2(c as i32);
                if plausible_jalali_year(y) {
                    push_jalali(
                        &mut out,
                        validate_jalali(y, b as u8, a as u8),
                        DateStyle::JalaliDmy2,
                        "",
                    );
                }
            }
            // ----- میلادی، سال کامل در ابتدا
            if (1900..=2200).contains(&a) && (1..=31).contains(&c) {
                if let Some(d) = validate_gregorian(a as i32, b as u8, c as u8) {
                    out.push(Candidate {
                        style: DateStyle::GregorianYmd,
                        date: d,
                        clean: true,
                        note: String::new(),
                    });
                }
            }
            // ----- میلادی، سال در انتها (کامل یا دومرقمی)
            if (1..=31).contains(&a) && ((1900..=2200).contains(&c) || (1..=99).contains(&c)) {
                let y = if c < 100 {
                    expand_gregorian_year2(c as i32)
                } else {
                    c as i32
                };
                if !plausible_gregorian_year(y) {
                    // سال دومرقمیِ دور از امروز → این تفسیر کنار گذاشته می‌شود
                } else if let Some(d) = validate_gregorian(y, b as u8, a as u8) {
                    out.push(Candidate {
                        style: DateStyle::GregorianDmy,
                        date: d,
                        clean: true,
                        note: String::new(),
                    });
                }
                if let Some(d) = validate_gregorian(y, a as u8, b as u8) {
                    out.push(Candidate {
                        style: DateStyle::GregorianMdy,
                        date: d,
                        clean: true,
                        note: String::new(),
                    });
                }
            }
        }
        if tk.len() == 1 {
            let raw = t.trim();
            if raw.len() == 8 && raw.bytes().all(|b| b.is_ascii_digit()) {
                let y: i32 = raw[..4].parse().unwrap_or(0);
                let m: u8 = raw[4..6].parse().unwrap_or(0);
                let d: u8 = raw[6..8].parse().unwrap_or(0);
                if (1200..=1500).contains(&y) {
                    push_jalali(
                        &mut out,
                        validate_jalali(y, m, d),
                        DateStyle::JalaliCompact,
                        "",
                    );
                } else if (1900..=2200).contains(&y) {
                    if let Some(dd) = validate_gregorian(y, m, d) {
                        out.push(Candidate {
                            style: DateStyle::GregorianYmd,
                            date: dd,
                            clean: true,
                            note: String::new(),
                        });
                    }
                }
            }
        }
    }
    // ----- نام ماه
    if let Some((d, m, y, jalali)) = parse_named(t) {
        if jalali {
            push_jalali(
                &mut out,
                validate_jalali(y, m, d),
                DateStyle::JalaliNamed,
                "",
            );
        } else if let Some(dd) = validate_gregorian(y, m, d) {
            out.push(Candidate {
                style: DateStyle::GregorianNamed,
                date: dd,
                clean: true,
                note: String::new(),
            });
        }
    }
    // ----- اصلاح ارقام معکوس (الگوی استخراج از PDF): فقط وقتی هیچ تفسیر مستقیمی نیست
    if out.is_empty() && is_numeric_only(t) {
        let parts: Vec<&str> = t.split(is_sep).filter(|p| !p.is_empty()).collect();
        if parts.len() == 3 {
            let rev_parts: Vec<String> = parts
                .iter()
                .map(|p| p.chars().rev().collect::<String>())
                .collect();
            let joined = rev_parts.join("/");
            let joined_rev = rev_parts
                .iter()
                .rev()
                .cloned()
                .collect::<Vec<_>>()
                .join("/");
            for txt in [joined, joined_rev] {
                if let Some(tk) = split_numeric_tokens(&txt) {
                    if tk.len() == 3 {
                        if let Some((style, j, g)) = year_first(tk[0], tk[1], tk[2]) {
                            let note = "ارقام تاریخ معکوس استخراج شده بود و اصلاح شد";
                            match (j, g) {
                                (Some((date, n)), _) => out.push(Candidate {
                                    style,
                                    date,
                                    clean: false,
                                    note: match n {
                                        Some(nn) => format!("{note}؛ {nn}"),
                                        None => note.to_string(),
                                    },
                                }),
                                (None, Some(date)) => out.push(Candidate {
                                    style,
                                    date,
                                    clean: false,
                                    note: note.to_string(),
                                }),
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// انتخاب
// ---------------------------------------------------------------------------

fn sort_key(c: &Candidate) -> (bool, u8) {
    (!c.clean, c.style.priority())
}

fn pick(cands: Vec<Candidate>, prefer: Option<DateStyle>, t: &str) -> ParsedDate {
    if cands.is_empty() {
        return ParsedDate::invalid(format!(
            "تاریخ قابل تشخیص نیست («{}»)",
            crate::persian::to_persian_digits(t)
        ));
    }
    if let Some(ps) = prefer {
        if let Some(c) = cands.iter().find(|c| c.style == ps) {
            return ParsedDate::flagged(
                c.date,
                c.style,
                if c.clean {
                    DateStatus::Ok
                } else {
                    DateStatus::Repaired
                },
                c.note.clone(),
            );
        }
    }
    let mut sorted = cands;
    sorted.sort_by_key(sort_key);
    let chosen = &sorted[0];
    // ابهام: تفسیر تمیز دیگری با «تاریخ متفاوت» وجود دارد؟
    let alt: Vec<String> = sorted
        .iter()
        .filter(|c| c.date != chosen.date)
        .map(|c| format!("{} {}", c.date.to_persian_string(), c.style.label_fa()))
        .collect();
    if chosen.clean {
        if alt.is_empty() {
            ParsedDate::ok(chosen.date, chosen.style)
        } else {
            ParsedDate::flagged(
                chosen.date,
                chosen.style,
                DateStatus::Ambiguous,
                format!("تفسیر دیگری هم ممکن است: {}", alt.join(" / ")),
            )
        }
    } else {
        ParsedDate::flagged(
            chosen.date,
            chosen.style,
            DateStatus::Repaired,
            chosen.note.clone(),
        )
    }
}

/// بهترین تلاش برای یک سلول تنها (بدون زمینهٔ ستون) — برای ورودی دستی کاربر
pub fn parse_one(raw: &str) -> ParsedDate {
    let t = strip_time_and_weekday(&normalize(raw));
    pick(candidates_for(&t), None, &t)
}

/// خواندن یک سلول با فرمت مشخص
pub fn parse_with_style(raw: &str, style: DateStyle) -> ParsedDate {
    let t = strip_time_and_weekday(&normalize(raw));
    pick(candidates_for(&t), Some(style), &t)
}

// ---------------------------------------------------------------------------
// سطح ستون
// ---------------------------------------------------------------------------

fn decisive(cands: &[Candidate]) -> bool {
    let has_dmy = cands.iter().any(|c| c.style == DateStyle::GregorianDmy);
    let has_mdy = cands.iter().any(|c| c.style == DateStyle::GregorianMdy);
    has_dmy != has_mdy
}

/// همهٔ سلول‌های ستون تاریخ را بخوان: رأی‌گیری فرمت، سپس خواندن هر سلول با فرمت برنده
pub fn resolve_column(raw_cells: &[&str]) -> DateColumn {
    resolve_column_with(raw_cells, None)
}

/// مثل [`resolve_column`] اما فرمت ستون را کاربر تعیین کرده است
pub fn resolve_column_with(raw_cells: &[&str], forced: Option<DateStyle>) -> DateColumn {
    let norm: Vec<String> = raw_cells
        .iter()
        .map(|c| strip_time_and_weekday(&normalize(c)))
        .collect();
    let mut per_cell: Vec<Vec<Candidate>> = norm.iter().map(|t| candidates_for(t)).collect();
    let mut votes: Vec<(DateStyle, u32)> = DateStyle::ALL.iter().map(|s| (*s, 0u32)).collect();
    for cands in &per_cell {
        let mut seen: Vec<DateStyle> = Vec::new();
        for c in cands {
            if !seen.contains(&c.style) {
                seen.push(c.style);
                if let Some(v) = votes.iter_mut().find(|(s, _)| *s == c.style) {
                    v.1 += 1;
                }
            }
        }
    }
    let best = forced.unwrap_or_else(|| {
        votes
            .iter()
            .filter(|(_, n)| *n > 0)
            .min_by_key(|(s, n)| (u32::MAX - *n, s.priority()))
            .map(|(s, _)| *s)
            .unwrap_or(DateStyle::Unknown)
    });
    // ابهام ترتیب روز/ماه: وقتی کاربر خودش فرمت را انتخاب کرده، ابهامی نیست
    let order_ambiguous = forced.is_none()
        && matches!(best, DateStyle::GregorianDmy | DateStyle::GregorianMdy)
        && !per_cell.iter().any(|c| !c.is_empty() && decisive(c));
    let mut cells = Vec::with_capacity(norm.len());
    let mut mixed = 0usize;
    let mut invalid = 0usize;
    for (i, t) in norm.iter().enumerate() {
        let cands = std::mem::take(&mut per_cell[i]);
        let parsed = resolve_cell(cands, t, best, order_ambiguous);
        match parsed.status {
            DateStatus::Invalid => invalid += 1,
            DateStatus::Ok => {}
            _ => {
                if parsed.style != Some(best) {
                    mixed += 1;
                }
            }
        }
        cells.push(parsed);
    }
    let mut note = if best == DateStyle::Unknown {
        "فرمت تاریخ ستون شناسایی نشد".to_string()
    } else {
        format!("فرمت تاریخ ستون: {}", best.label_fa())
    };
    if mixed > 0 {
        note.push_str(&format!(
            "؛ {} سلول با فرمت متفاوت خوانده شد",
            fa(mixed as i64)
        ));
    }
    if invalid > 0 {
        note.push_str(&format!("؛ {} سلول نامعتبر", fa(invalid as i64)));
    }
    DateColumn {
        style: best,
        cells,
        ambiguous_order: order_ambiguous,
        mixed_cells: mixed,
        invalid_cells: invalid,
        note,
    }
}

fn resolve_cell(
    cands: Vec<Candidate>,
    t: &str,
    best: DateStyle,
    order_ambiguous: bool,
) -> ParsedDate {
    if t.is_empty() {
        return ParsedDate::invalid("تاریخ خالی است".into());
    }
    if best != DateStyle::Unknown {
        if let Some(c) = cands.iter().find(|c| c.style == best) {
            let status = if !c.clean {
                DateStatus::Repaired
            } else if order_ambiguous {
                DateStatus::Ambiguous
            } else {
                DateStatus::Ok
            };
            let note = if !c.note.is_empty() {
                c.note.clone()
            } else if order_ambiguous {
                "ترتیب روز و ماه در این ستون قطعی نیست؛ در صورت نیاز «تغییر ترتیب روز/ماه» را بزنید"
                    .to_string()
            } else {
                String::new()
            };
            return ParsedDate::flagged(c.date, c.style, status, note);
        }
    }
    // فرمت دیگری (متفاوت از ستون) → پرچم
    let mut sorted = cands;
    sorted.sort_by_key(sort_key);
    if let Some(c) = sorted.first() {
        let status = if !c.clean {
            DateStatus::Repaired
        } else {
            DateStatus::Ambiguous
        };
        let note = if !c.note.is_empty() {
            c.note.clone()
        } else if best != DateStyle::Unknown && c.style.is_gregorian() != best.is_gregorian() {
            format!(
                "این تاریخ با فرمت «{}» خوانده شد و به {} تبدیل شد؛ با بقیهٔ ستون هم‌شکل نیست",
                c.style.label_fa(),
                c.date.to_persian_string()
            )
        } else {
            format!(
                "این تاریخ با فرمت «{}» خوانده شد (متفاوت از فرمت ستون)",
                c.style.label_fa()
            )
        };
        return ParsedDate::flagged(c.date, c.style, status, note);
    }
    ParsedDate::invalid(format!(
        "تاریخ قابل تشخیص نیست («{}»)",
        crate::persian::to_persian_digits(t)
    ))
}

/// امروز (برای پیش‌فرض‌های رابط)
pub fn today() -> JalaliDate {
    crate::jalali::today_jalali()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u8, d: u8) -> Option<JalaliDate> {
        Some(JalaliDate::new(y, m, d))
    }

    #[test]
    fn jalali_full_year_separators_and_digits() {
        for s in [
            "۱۴۰۳/۰۵/۱۲",
            "1403-5-12",
            "1403.05.12",
            "۱۴۰۳ ۵ ۱۲",
            "1403/5/12",
            "۱۴۰۳٬۰۵٬۱۲",
            "۱۴۰۳,۰۵,۱۲",
            "۱٤۰۳/۰۵/۱۲",
        ] {
            let p = parse_one(s);
            assert_eq!(p.date, d(1403, 5, 12), "{s} → {p:?}");
            assert_eq!(p.status, DateStatus::Ok, "{s} → {p:?}");
            assert_eq!(p.style, Some(DateStyle::JalaliYmd), "{s}");
        }
    }

    #[test]
    fn jalali_with_time_and_weekday() {
        for s in [
            "۱۴۰۳/۰۵/۱۲ ۱۴:۳۵",
            "۱۴۰۳/۰۵/۱۲ 14:35:00",
            "1403-05-12T10:30:00Z",
            "۱۴۰۳/۰۵/۱۲ ۰۰:۰۰:۰۰",
        ] {
            let p = parse_one(s);
            assert_eq!(p.date, d(1403, 5, 12), "{s} → {p:?}");
            assert_eq!(p.status, DateStatus::Ok, "{s} → {p:?}");
        }
        for s in [
            "شنبه ۱۴۰۳/۰۵/۱۲",
            "سه‌شنبه ۱۴۰۳/۰۵/۱۲",
            "Saturday 2024-08-12",
            "Sun 08/25/2024",
        ] {
            let p = parse_one(s);
            assert!(p.date.is_some(), "{s} → {p:?}");
        }
    }

    #[test]
    fn jalali_compact_and_named() {
        assert_eq!(parse_one("۱۴۰۳۰۵۱۲").date, d(1403, 5, 12));
        assert_eq!(parse_one("۱۴۰۳۰۵۱۲").style, Some(DateStyle::JalaliCompact));
        for s in [
            "۱۲ مرداد ۱۴۰۳",
            "۱۲مرداد۱۴۰۳",
            "۱۲ مرداد ۱۴۰۳",
            "مرداد ۱۲، ۱۴۰۳",
            "۲۹ اسفند ۱۴۰۳",
            "۱ فروردین ۱۴۰۴",
        ] {
            let p = parse_one(s);
            assert_eq!(p.style, Some(DateStyle::JalaliNamed), "{s} → {p:?}");
            assert!(p.date.is_some(), "{s} → {p:?}");
        }
        assert_eq!(parse_one("۱۲ مرداد ۱۴۰۳").date, d(1403, 5, 12));
        assert_eq!(parse_one("۱ فروردین ۱۴۰۴").date, d(1404, 1, 1));
    }

    #[test]
    fn gregorian_converts_to_jalali() {
        // ۲۰۲۴-۰۸-۱۲ = ۱۴۰۳/۰۵/۲۲
        for s in ["2024-08-12", "2024/08/12", "2024.08.12"] {
            let p = parse_one(s);
            assert_eq!(p.date, d(1403, 5, 22), "{s} → {p:?}");
            assert_eq!(p.style, Some(DateStyle::GregorianYmd), "{s}");
            assert_eq!(p.status, DateStatus::Ok, "{s} → {p:?}");
        }
        assert_eq!(parse_one("20240812").date, d(1403, 5, 22));
        for s in [
            "12 Aug 2024",
            "Aug 12, 2024",
            "August 12 2024",
            "12 August, 2024",
        ] {
            let p = parse_one(s);
            assert_eq!(p.date, d(1403, 5, 22), "{s} → {p:?}");
            assert_eq!(p.style, Some(DateStyle::GregorianNamed), "{s} → {p:?}");
        }
    }

    #[test]
    fn gregorian_dmy_mdy_and_two_digit_years() {
        let col = resolve_column(&["25/08/2024", "12/08/2024", "03/09/2024", "01/01/2025"]);
        assert_eq!(col.style, DateStyle::GregorianDmy);
        assert!(!col.ambiguous_order, "25 روز تعیین‌کننده است");
        assert_eq!(col.cells[0].date, d(1403, 6, 4), "25 Aug 2024 = 1403/06/04");
        assert_eq!(
            col.cells[1].date,
            d(1403, 5, 22),
            "12 Aug 2024 = 1403/05/22"
        );
        assert_eq!(col.cells[1].status, DateStatus::Ok);
        // ستون کاملاً مبهم
        let amb = resolve_column(&["05/06/2024", "07/08/2024", "09/10/2024"]);
        assert_eq!(amb.style, DateStyle::GregorianDmy);
        assert!(amb.ambiguous_order);
        assert_eq!(amb.cells[0].status, DateStatus::Ambiguous);
        // آمریکایی
        let mdy = resolve_column(&["08/25/2024", "12/31/2024"]);
        assert_eq!(mdy.style, DateStyle::GregorianMdy);
        assert_eq!(mdy.cells[0].date, d(1403, 6, 4), "Aug 25 2024 = 1403/06/04");
        assert!(!mdy.ambiguous_order);
        // سال دومرقمی
        let y2 = resolve_column(&["25/08/24", "12/08/24"]);
        assert_eq!(y2.style, DateStyle::GregorianDmy);
        assert_eq!(y2.cells[0].date, d(1403, 6, 4));
    }

    #[test]
    fn jalali_two_digit_year_wins_over_gregorian_in_iranian_files() {
        let col = resolve_column(&["03/05/12", "04/06/15", "03/07/20"]);
        assert_eq!(col.style, DateStyle::JalaliYmd2, "{col:?}");
        assert_eq!(col.cells[0].date, d(1403, 5, 12));
        // سال کامل جلالی در انتها
        assert_eq!(parse_one("۱۲/۰۵/۱۴۰۳").date, d(1403, 5, 12));
        // روز/ماه/سال با سال دومرقمی
        let c2 = resolve_column(&["12/05/03", "15/06/03"]);
        assert_eq!(c2.cells[0].date, d(1403, 5, 12), "{c2:?}");
    }

    #[test]
    fn excel_serial() {
        // سریال 45861 = ۲۰۲۵-۰۷-۲۳ = ۱۴۰۴/۰۵/۰۱
        let col = resolve_column(&["45861", "45862.5", "45900"]);
        assert_eq!(col.style, DateStyle::ExcelSerial, "{col:?}");
        assert_eq!(
            col.cells[0].date,
            Some(JalaliDate::from_excel_serial(45861.0))
        );
        assert_eq!(
            col.cells[1].date,
            Some(JalaliDate::from_excel_serial(45863.0)),
            "بخش اعشار گرد می‌شود"
        );
    }

    #[test]
    fn repairs_clamped_day_swap_and_reversed_digits() {
        // ۳۰ اسفند غیرکبیسه → ۲۹
        let p = parse_one("۱۴۰۴/۱۲/۳۰");
        assert_eq!(p.date, d(1404, 12, 29));
        assert_eq!(p.status, DateStatus::Repaired);
        assert!(p.note.contains("اسفند"), "{}", p.note);
        // ۳۱ در ماه ۳۰روزه
        let p = parse_one("۱۴۰۳/۰۷/۳۱");
        assert_eq!(p.date, d(1403, 7, 30));
        assert_eq!(p.status, DateStatus::Repaired);
        // ۳۰ فروردین (۳۱ روزه) نامعتبر است
        let col = resolve_column(&["۱۴۰۳/۰۱/۳۱", "۱۴۰۳/۰۲/۱", "۱۴۰۳/۰۲/۲"]);
        assert_eq!(col.cells[0].status, DateStatus::Ok);
        // روز/ماه جابه‌جا: «۱۴۰۳/۲۵/۰۵»
        let p = parse_one("۱۴۰۳/۲۵/۰۵");
        assert_eq!(p.date, d(1403, 5, 25));
        assert_eq!(p.status, DateStatus::Repaired);
        assert!(p.note.contains("جابه‌جا"), "{}", p.note);
        // ارقام معکوس (PDF): «۱۴۰۳/۰۵/۱۲» استخراج‌شده به‌صورت «۲۱/۵۰/۳۰۴۱»
        let col = resolve_column(&["۲۱/۵۰/۳۰۴۱", "۱۵/۶۰/۳۰۴۱"]);
        assert_eq!(col.cells[0].date, d(1403, 5, 12), "{col:?}");
        assert_eq!(col.cells[0].status, DateStatus::Repaired);
        // ماه سرریز «۱۴۰۴/۱۳/۰۵» → ۱۴۰۵/۰۱/۰۵ یا جابه‌جایی روز/ماه → ۱۴۰۴/۰۵/۱۳؛ در هر حالت اصلاح و پرچم
        let p = parse_one("۱۴۰۴/۱۳/۰۵");
        assert!(p.date == d(1405, 1, 5) || p.date == d(1404, 5, 13), "{p:?}");
        assert_eq!(p.status, DateStatus::Repaired);
        let p = parse_one("۱۴۰۵/۰۱/۱۳");
        assert_eq!(
            p.date,
            d(1405, 1, 13),
            "روز ۱۳ در ماه ۱ کاملاً عادی است — نه جابه‌جا نه سرریز"
        );
    }

    #[test]
    fn invalid_dates_are_flagged_not_dropped() {
        for s in ["۱۴۰۳/۱۳/۴۵", "abc", "", "۱۴۰۳/۰۵/۴۵", "1403/05", "۱۴۰۳"] {
            let p = parse_one(s);
            assert_eq!(p.status, DateStatus::Invalid, "{s} → {p:?}");
            assert!(p.date.is_none(), "{s}");
        }
        let col = resolve_column(&["۱۴۰۳/۰۵/۱۲", "۱۴۰۳/۱۳/۴۵", "۱۴۰۳/۰۵/۱۴"]);
        assert_eq!(col.invalid_cells, 1);
        assert_eq!(col.cells[1].status, DateStatus::Invalid);
    }

    #[test]
    fn mixed_calendar_cell_is_flagged() {
        let col = resolve_column(&["۱۴۰۳/۰۵/۱۲", "۱۴۰۳/۰۵/۱۳", "2024-08-12"]);
        assert_eq!(col.style, DateStyle::JalaliYmd);
        assert_eq!(col.cells[2].status, DateStatus::Ambiguous);
        assert_eq!(col.cells[2].style, Some(DateStyle::GregorianYmd));
        assert_eq!(col.cells[2].date, d(1403, 5, 22));
        assert_eq!(col.mixed_cells, 1);
    }

    #[test]
    fn forced_style_and_parse_with_style() {
        let col = resolve_column_with(&["05/06/2024", "07/08/2024"], Some(DateStyle::GregorianMdy));
        assert_eq!(col.style, DateStyle::GregorianMdy);
        assert_eq!(
            col.cells[0].date,
            Some(JalaliDate::from_gregorian(2024, 5, 6)),
            "May 6 2024 = 1403/02/17"
        );
        assert_eq!(col.cells[0].status, DateStatus::Ok);
        let p = parse_with_style("۱۴۰۳/۰۵/۱۲", DateStyle::JalaliYmd);
        assert_eq!(p.status, DateStatus::Ok);
        let p2 = parse_with_style("garbage", DateStyle::JalaliYmd);
        assert_eq!(p2.status, DateStatus::Invalid);
    }

    #[test]
    fn normalize_handles_everything() {
        assert_eq!(normalize("  ۱۴۰۳\u{200C}۰۵\u{200C}۱۲ "), "1403 05 12");
        assert_eq!(
            normalize("سه\u{200C}شنبه"),
            "سه\u{200C}شنبه",
            "نیم‌فاصلهٔ کلمات حفظ می‌شود"
        );
        assert_eq!(normalize("١٤٠٣/٠٥/١٢"), "1403/05/12");
        assert_eq!(normalize("۱۴۰۳٬۰۵٬۱۲"), "1403.05.12");
        assert_eq!(normalize("۱۴۰۳\u{FEFF}/۰۵/۱۲"), "1403/05/12");
    }

    #[test]
    fn persian_digits_with_english_digits_mixed_in_one_column() {
        let col = resolve_column(&["۱۴۰۳/۰۵/۱۲", "1403/06/15", "۱۴۰۳-۰۷-۲۰", "1403/8/1"]);
        assert_eq!(col.style, DateStyle::JalaliYmd);
        assert_eq!(col.cells[1].date, d(1403, 6, 15));
        assert_eq!(col.cells[3].date, d(1403, 8, 1));
        assert_eq!(col.cells[3].status, DateStatus::Ok);
    }
}

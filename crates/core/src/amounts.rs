//! تجزیهٔ هوشمند مبلغ — عادت‌های فارسی/انگلیسی با **رأی‌گیری جداکننده‌ها در سطح ستون** (موج ۲).
//!
//! چرا؟ «4.000.000» (جداکنندهٔ نقطه) در پارسر قبلی تجزیه نمی‌شد → مبلغ صفر → ردیف بی‌صدا حذف
//! می‌شد. اینجا عادتِ هزارگان/اعشار در سطح ستون تصمیم می‌گیرد، الگوهای خرابِ PDF (گروه‌های
//! برعکس «000.000.4»، ارقام معکوس «0000005») اصلاح و پرچم می‌خورند، علامت منفی، تومان (×۱۰)
//! و نشانگر CR/DR تشخیص داده می‌شوند و هیچ سلولی بی‌صدا حذف نمی‌شود.

use serde::{Deserialize, Serialize};

/// عادت‌های جداکننده در یک ستون
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Conv {
    /// فقط رقم: «1250000»
    Plain,
    /// کاما هزارگان: «1,250,000»
    CommaThousands,
    /// نقطه هزارگان: «1.250.000»، «4.000.000»
    DotThousands,
    /// فاصله هزارگان: «1 250 000» (ساده یا NBSP)
    SpaceThousands,
    /// کاما هزارگان + نقطه اعشار: «1,250.50»
    CommaDot,
    /// نقطه هزارگان + کاما اعشار: «1.250,50»
    DotComma,
    /// نقطه اعشار بدون هزارگان: «4.5»
    DotDecimal,
    /// کاما اعشار بدون هزارگان: «4,5»
    CommaDecimal,
}

impl Conv {
    pub const ALL: [Conv; 8] = [
        Conv::Plain,
        Conv::CommaThousands,
        Conv::DotThousands,
        Conv::SpaceThousands,
        Conv::CommaDot,
        Conv::DotComma,
        Conv::DotDecimal,
        Conv::CommaDecimal,
    ];

    pub fn label_fa(self) -> &'static str {
        match self {
            Conv::Plain => "بدون جداکننده",
            Conv::CommaThousands => "کاما هزارگان (1,250,000)",
            Conv::DotThousands => "نقطه هزارگان (1.250.000)",
            Conv::SpaceThousands => "فاصله هزارگان (1 250 000)",
            Conv::CommaDot => "کاما هزارگان + نقطه اعشار (1,250.50)",
            Conv::DotComma => "نقطه هزارگان + کاما اعشار (1.250,50)",
            Conv::DotDecimal => "نقطه اعشار (4.5)",
            Conv::CommaDecimal => "کاما اعشار (4,5)",
        }
    }

    fn priority(self) -> u8 {
        match self {
            Conv::CommaDot => 0,
            Conv::DotComma => 1,
            Conv::CommaThousands => 2,
            Conv::DotThousands => 3,
            Conv::SpaceThousands => 4,
            Conv::Plain => 5,
            Conv::DotDecimal => 6,
            Conv::CommaDecimal => 7,
        }
    }
}

/// وضعیت یک سلول مبلغ
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AmountStatus {
    Ok,
    /// برنامه خودش اصلاح کرد (ارقام معکوس، گردکردن اعشار)
    Repaired,
    /// تفسیر جایگزین هم ممکن است
    Ambiguous,
    /// مبلغ نامعتبر است و باید اصلاح شود
    Invalid,
}

impl AmountStatus {
    pub fn label_fa(self) -> &'static str {
        match self {
            AmountStatus::Ok => "سالم",
            AmountStatus::Repaired => "اصلاح‌شده",
            AmountStatus::Ambiguous => "نیازمند بررسی",
            AmountStatus::Invalid => "نامعتبر",
        }
    }
}

/// نشانگر جهت همراه مبلغ (در ستون مبلغ واحد)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Indicator {
    /// بدهکار / برداشت (DR، بدهکار، برداشت)
    Debit,
    /// بستانکار / واریز (CR، بستانکار، واریز)
    Credit,
}

/// نتیجهٔ تجزیهٔ یک سلول مبلغ
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedAmount {
    /// مبلغ به ریال (منفی اگر علامت منفی/پرانتز بود)
    pub value: Option<i64>,
    pub status: AmountStatus,
    pub conv: Option<Conv>,
    pub note: String,
    pub indicator: Option<Indicator>,
    pub negative: bool,
    /// سلول به تومان بود (×۱۰ اعمال شده)
    pub toman: bool,
}

impl ParsedAmount {
    pub fn invalid(note: String) -> Self {
        ParsedAmount {
            value: None,
            status: AmountStatus::Invalid,
            conv: None,
            note,
            indicator: None,
            negative: false,
            toman: false,
        }
    }
    pub fn needs_review(&self) -> bool {
        self.status != AmountStatus::Ok
    }
}

/// نتیجهٔ تصمیم در سطح ستون
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AmountColumn {
    pub conv: Conv,
    pub cells: Vec<ParsedAmount>,
    pub mixed_cells: usize,
    pub invalid_cells: usize,
    pub empty_cells: usize,
    /// کل ستون تومان است (×۱۰ روی همهٔ سلول‌ها اعمال شده)
    pub toman: bool,
    pub note: String,
}

// ---------------------------------------------------------------------------
// نرمال‌سازی سلول
// ---------------------------------------------------------------------------

/// متن نرمال‌شدهٔ سلول: بدنهٔ عددی + علامت + واحد + نشانگر
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NormCell {
    /// فقط رقم، `,` `.` و فاصله (و «?» برای نویسهٔ نامجاز)
    pub body: String,
    /// آیا در متن اصلی رقمی وجود داشت؟
    pub has_digit: bool,
    /// متن اصلی کاملاً خالی/فاصله بود
    pub raw_empty: bool,
    pub negative: bool,
    pub toman: bool,
    pub indicator: Option<Indicator>,
}

fn nrm(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.trim().chars() {
        let c = match c {
            '\u{06F0}'..='\u{06F9}' => {
                char::from_u32('0' as u32 + (c as u32 - 0x06F0)).unwrap_or(c)
            }
            '\u{0660}'..='\u{0669}' => {
                char::from_u32('0' as u32 + (c as u32 - 0x0660)).unwrap_or(c)
            }
            '\u{066C}' => ',', // ٬ جداکنندهٔ هزارگان عربی
            '\u{066B}' => '.', // ٫ جداکنندهٔ اعشار عربی
            '\u{00A0}' | '\u{2007}' | '\u{202F}' | '\u{2009}' | '\'' | '\u{2019}' | '`' => ' ',
            '\u{200C}' | '\u{200D}' | '\u{200E}' | '\u{200F}' | '\u{FEFF}' => continue,
            '\u{064B}'..='\u{065F}' => continue,
            '\u{2212}' | '\u{2013}' | '\u{2014}' | '\u{2010}' => '-',
            '\u{061B}' | '\u{060C}' => ',',
            _ => c,
        };
        out.push(c);
    }
    out.trim().to_string()
}

fn fa(n: i64) -> String {
    crate::persian::to_persian_digits(&n.to_string())
}

const DEBIT_WORDS: [&str; 8] = [
    "dr",
    "debit",
    "debet",
    "withdrawal",
    "withdraw",
    "بدهکار",
    "برداشت",
    "برداشتی",
];
const CREDIT_WORDS: [&str; 8] = [
    "cr",
    "credit",
    "deposit",
    "بستانکار",
    "واریز",
    "واریزی",
    "دریافت",
    "وصول",
];

/// نرمال‌سازی یک سلول: جداکردن علامت/واحد/نشانگر از بدنهٔ عددی
pub fn normalize_cell(raw: &str) -> NormCell {
    let mut s = nrm(raw);
    let mut negative = false;
    let mut toman = false;
    let mut indicator = None;

    if let Some(p) = s.to_lowercase().find("تومان") {
        toman = true;
        s.replace_range(p..p + "تومان".len(), " ");
    }
    let low = s.to_lowercase();
    for w in ["تومان", "tomans", "toman", "ریال", "rial", "irr", "irt"] {
        if let Some(p) = low.find(w) {
            // موقعیت در رشتهٔ اصلی (حروف فارسی هم‌طول‌اند)
            s.replace_range(p..p + w.len(), " ");
            break;
        }
    }
    if s.contains('(') && s.contains(')') {
        negative = true;
        s = s.replace(['(', ')'], " ");
    }
    // نشانگر CR/DR یا واژهٔ جهت (به‌عنوان واژهٔ مستقل)
    let low = s.to_lowercase();
    let tokens: Vec<String> = low.split_whitespace().map(str::to_string).collect();
    if tokens.iter().any(|t| DEBIT_WORDS.contains(&t.as_str())) {
        indicator = Some(Indicator::Debit);
        negative = true;
    } else if tokens.iter().any(|t| CREDIT_WORDS.contains(&t.as_str())) {
        indicator = Some(Indicator::Credit);
    }
    // حذف همهٔ حروف (واحد پولی، نشانگر)؛ نویسهٔ نامجاز → «?»
    let mut body = String::with_capacity(s.len());
    let mut last_space = true;
    let has_digit = s.chars().any(|c| c.is_ascii_digit());
    for c in s.chars() {
        match c {
            '0'..='9' | ',' | '.' => {
                body.push(c);
                last_space = false;
            }
            c if c.is_whitespace() => {
                if !last_space {
                    body.push(' ');
                    last_space = true;
                }
            }
            '-' => {
                negative = true;
            }
            c if c.is_alphabetic() => {} // حروف (واحد/نشانگر) نادیده
            '+' => {}
            _ => {
                body.push('?');
                last_space = false;
            }
        }
    }
    NormCell {
        body: body.trim().to_string(),
        has_digit,
        raw_empty: raw.trim().is_empty(),
        negative,
        toman,
        indicator,
    }
}

// ---------------------------------------------------------------------------
// تجزیهٔ بدنه با یک عادت مشخص
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Raw {
    value: i64,
    rounded: bool,
    reversed: bool,
}

fn digits_only(g: &str) -> bool {
    !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit())
}

/// گروه اول حداکثر ۳ رقم و بدون صفر پیشرو (اگر تنها گروه نباشد)؛ بقیه دقیقاً ۳ رقم
fn groups_valid(groups: &[&str]) -> bool {
    match groups.split_first() {
        None => false,
        Some((first, rest)) => {
            if !digits_only(first) {
                return false;
            }
            if rest.is_empty() {
                return first.len() <= 15;
            }
            let ok_first = first.len() <= 3 && !(first.len() > 1 && first.starts_with('0'));
            ok_first && rest.iter().all(|g| g.len() == 3 && digits_only(g))
        }
    }
}

/// الگوی گروه‌های برعکس (استخراج از PDF): «000,000,5» — گروه اول صفر پیشرو دارد
fn looks_reversed(groups: &[&str]) -> bool {
    groups.len() >= 2
        && groups.iter().all(|g| digits_only(g))
        && groups[0].starts_with('0')
        && groups[0].len() <= 3
}

/// اصلاح گروه‌های برعکس. دو الگو برای معکوس‌شدن وجود دارد:
/// (الف) کل رشته وارونه شده (همهٔ ارقام و ترتیب گروه‌ها) → کل را برمی‌گردانیم؛
/// (ب) فقط ترتیب گروه‌ها وارونه شده (ارقام داخل گروه سالم‌اند).
/// ابتدا (الف) را امتحان می‌کنیم؛ اگر گروه اول پس از بازگردانی صفر پیشرو داشت، (ب) اعمال می‌شود.
fn unreverse(groups: &[&str], sep: char) -> Option<(Vec<String>, bool)> {
    let whole: String = groups.join(&sep.to_string()).chars().rev().collect();
    let a: Vec<String> = whole.split(sep).map(str::to_string).collect();
    if groups_valid(&a.iter().map(String::as_str).collect::<Vec<_>>()) {
        return Some((a, true));
    }
    let b: Vec<String> = groups.iter().rev().map(|g| g.to_string()).collect();
    if groups_valid(&b.iter().map(String::as_str).collect::<Vec<_>>()) {
        return Some((b, true));
    }
    None
}

/// ارزیابی گروه‌ها؛ اگر `frac_last`، آخرین گروه اعشار است
fn eval_groups(groups: &[&str], frac_last: bool, sep: char) -> Option<Raw> {
    let mut owned: Vec<String> = groups.iter().map(|g| g.to_string()).collect();
    let mut reversed = false;
    if looks_reversed(groups) {
        let (fixed, r) = unreverse(groups, sep)?;
        owned = fixed;
        reversed = r;
    }
    let owned: Vec<&str> = owned.iter().map(String::as_str).collect();
    if !owned.iter().all(|g| digits_only(g)) {
        return None;
    }
    let (int_groups, frac): (&[&str], Option<&str>) = if frac_last {
        if owned.len() < 2 {
            return None;
        }
        (&owned[..owned.len() - 1], Some(owned[owned.len() - 1]))
    } else {
        (&owned[..], None)
    };
    if int_groups.is_empty() || !groups_valid(int_groups) {
        return None;
    }
    let int_str: String = int_groups.concat();
    let int_part: i64 = if int_str.is_empty() {
        0
    } else {
        int_str.parse().ok()?
    };
    let (value, rounded) = match frac {
        Some(f) if !f.is_empty() => {
            let mut fl = f.to_string();
            while fl.len() > 3 {
                fl.pop();
            }
            let fval: f64 = format!("0.{fl}").parse().ok()?;
            let up = fval >= 0.5;
            (int_part + up as i64, up)
        }
        _ => (int_part, false),
    };
    Some(Raw {
        value,
        rounded,
        reversed,
    })
}

fn split_by(s: &str, sep: char) -> Option<Vec<&str>> {
    let parts: Vec<&str> = s.split(sep).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() || s.contains("  ") {
        None
    } else {
        Some(parts)
    }
}

fn round_half(frac: &str) -> Option<i64> {
    let fval: f64 = format!("0.{frac}").parse().ok()?;
    Some((fval >= 0.5) as i64)
}

/// تجزیهٔ بدنه با یک عادت؛ `None` اگر بدنه با آن عادت جور نیست
fn parse_with_conv(body: &str, conv: Conv) -> Option<Raw> {
    let b = body.trim();
    if b.is_empty() || b.contains('?') {
        return None;
    }
    match conv {
        Conv::Plain => {
            if b.starts_with("00") {
                // ارقام معکوسِ استخراج‌شده: «0000005» → «5000000»
                let r: String = b.chars().rev().collect();
                if !r.starts_with('0') && digits_only(&r) {
                    return Some(Raw {
                        value: r.parse().ok()?,
                        rounded: false,
                        reversed: true,
                    });
                }
            }
            if digits_only(b) {
                Some(Raw {
                    value: b.parse().ok()?,
                    rounded: false,
                    reversed: false,
                })
            } else {
                None
            }
        }
        Conv::CommaThousands => {
            if b.contains('.') || b.contains(' ') {
                return None;
            }
            let groups = split_by(b, ',')?;
            eval_groups(&groups, false, ',')
        }
        Conv::DotThousands => {
            if b.contains(',') || b.contains(' ') {
                return None;
            }
            let groups = split_by(b, '.')?;
            eval_groups(&groups, false, '.')
        }
        Conv::SpaceThousands => {
            if b.contains(',') || b.contains('.') {
                return None;
            }
            let groups = split_by(b, ' ')?;
            eval_groups(&groups, false, ' ')
        }
        Conv::CommaDot | Conv::DotComma => {
            let (th_sep, dec_sep) = if conv == Conv::CommaDot {
                (',', '.')
            } else {
                ('.', ',')
            };
            let dec_pos = b.rfind(dec_sep)?;
            let (int_part, frac) = b.split_at(dec_pos);
            let frac = &frac[1..];
            if frac.is_empty() || frac.len() > 3 || !digits_only(frac) {
                return None;
            }
            let int_groups = split_by(int_part, th_sep)?;
            let mut groups = int_groups;
            groups.push(frac);
            eval_groups(&groups, true, th_sep)
        }
        Conv::DotDecimal | Conv::CommaDecimal => {
            let dec_sep = if conv == Conv::DotDecimal { '.' } else { ',' };
            let other = if conv == Conv::DotDecimal { ',' } else { '.' };
            if b.contains(other) || b.contains(' ') {
                return None;
            }
            let dec_pos = b.rfind(dec_sep)?;
            let (int_part, frac) = b.split_at(dec_pos);
            let frac = &frac[1..];
            if frac.is_empty() || frac.len() > 6 || !digits_only(frac) || int_part.contains(dec_sep)
            {
                return None;
            }
            let int_v: i64 = if int_part.is_empty() {
                0
            } else {
                int_part.parse().ok()?
            };
            let mut fl = frac.to_string();
            while fl.len() > 3 {
                fl.pop();
            }
            let up = round_half(&fl)? == 1;
            Some(Raw {
                value: int_v + up as i64,
                rounded: up,
                reversed: false,
            })
        }
    }
}

/// چه عادت‌هایی با یک بدنه منطبق‌اند — فقط عادت‌هایی که جداکنندهٔ خودشان را در بدنه دارند
fn convs_for(body: &str) -> Vec<Conv> {
    let b = body.trim();
    let has = |c: char| b.contains(c);
    let mut v: Vec<Conv> = Vec::new();
    let consider = |c: Conv, v: &mut Vec<Conv>| {
        if parse_with_conv(b, c).is_some() {
            v.push(c);
        }
    };
    if !has(',') && !has('.') && !has(' ') {
        consider(Conv::Plain, &mut v);
    } else if has(',') && !has('.') && !has(' ') {
        consider(Conv::CommaThousands, &mut v);
        consider(Conv::CommaDecimal, &mut v);
    } else if has('.') && !has(',') && !has(' ') {
        consider(Conv::DotThousands, &mut v);
        consider(Conv::DotDecimal, &mut v);
    } else if !has(',') && !has('.') && has(' ') {
        consider(Conv::SpaceThousands, &mut v);
    } else if has(',') && has('.') {
        consider(Conv::CommaDot, &mut v);
        consider(Conv::DotComma, &mut v);
    }
    v
}

/// بهترین تلاش برای یک سلول تنها (ورودی دستی کاربر): آخرین جداکننده اعشار است
pub fn parse_one(raw: &str) -> ParsedAmount {
    let n = normalize_cell(raw);
    let convs = convs_for(&n.body);
    let best = pick_conv(&convs);
    match best {
        Some(c) => build(&n, c, parse_with_conv(&n.body, c).unwrap(), false, None),
        None => ParsedAmount::invalid(format!(
            "مبلغ قابل تشخیص نیست («{}»)",
            crate::persian::to_persian_digits(raw.trim())
        )),
    }
}

fn pick_conv(convs: &[Conv]) -> Option<Conv> {
    convs.iter().copied().min_by_key(|c| c.priority())
}

/// ساخت نتیجهٔ نهایی یک سلول از بدنهٔ نرمال‌شده و عادت
fn build(
    n: &NormCell,
    conv: Conv,
    raw: Raw,
    column_toman: bool,
    forced: Option<Conv>,
) -> ParsedAmount {
    let mut value = raw.value;
    let mut notes: Vec<String> = Vec::new();
    let mut status = AmountStatus::Ok;
    if raw.reversed {
        notes.push("ارقام مبلغ معکوس استخراج شده بود و اصلاح شد".to_string());
        status = AmountStatus::Repaired;
    }
    if raw.rounded {
        notes.push("بخش اعشار گرد شد".to_string());
        status = AmountStatus::Repaired;
    }
    let three_frac = matches!(conv, Conv::CommaDot | Conv::DotComma) && {
        let dec = if conv == Conv::CommaDot { '.' } else { ',' };
        n.body
            .rfind(dec)
            .map(|p| n.body.len() - p - 1 == 3)
            .unwrap_or(false)
    };
    if three_frac && !raw.reversed {
        // «1,250.500»: یا ۱۲۵۰٫۵ یا ۱٬۲۵۰٬۵۰۰ — گردکردنِ اعشار اینجا معنا ندارد؛ ابهام گزارش می‌شود
        notes.push("جداکنندهٔ آخر ممکن است هزارگان بوده باشد؛ در صورت نیاز اصلاح کنید".to_string());
        status = AmountStatus::Ambiguous;
    }
    let toman = n.toman || column_toman;
    if toman {
        value = value.saturating_mul(10);
        if status == AmountStatus::Ok {
            status = AmountStatus::Repaired;
        }
        notes.push("مبلغ به تومان بود و ×۱۰ به ریال تبدیل شد".to_string());
    }
    let mut p = ParsedAmount {
        value: Some(value),
        status,
        conv: Some(conv),
        note: notes.join("؛ "),
        indicator: n.indicator,
        negative: n.negative,
        toman,
    };
    if let Some(f) = forced {
        if f != conv {
            p.status = AmountStatus::Ambiguous;
            let mixed = format!(
                "با عادت «{}» خوانده شد (متفاوت از عادت ستون)",
                conv.label_fa()
            );
            p.note = if p.note.is_empty() {
                mixed
            } else {
                format!("{}؛ {mixed}", p.note)
            };
        }
    }
    p
}

// ---------------------------------------------------------------------------
// سطح ستون
// ---------------------------------------------------------------------------

/// همهٔ سلول‌های ستون مبلغ را بخوان: رأی‌گیری عادت جداکننده، سپس خواندن هر سلول با آن
///
/// `forced`: کاربر عادت را دستی انتخاب کرده. `toman_hint`: کل ستون تومان است.
pub fn resolve_column(raw_cells: &[&str], forced: Option<Conv>, toman_hint: bool) -> AmountColumn {
    let norm: Vec<NormCell> = raw_cells.iter().map(|c| normalize_cell(c)).collect();
    // رأی‌ها فقط برای سلول‌هایی که جداکننده دارند؛ عددِ ساده («1000») با هر عادت هزارگانی سازگار است
    // و رأی نمی‌دهد — وگرنه در ستونی مثل «۵٬۰۰۰٬۰۰۰ / ۱۰۰۰ / ۵۰۰» عادت «بدون جداکننده» برنده می‌شد
    // و سلول اول به‌اشتباه «متفاوت از عادت ستون» پرچم می‌خورد.
    let mut votes: Vec<(Conv, u32)> = Conv::ALL.iter().map(|c| (*c, 0u32)).collect();
    let mut toman_cells = 0usize;
    let mut non_empty = 0usize;
    for n in &norm {
        if n.body.is_empty() {
            continue;
        }
        non_empty += 1;
        if n.toman {
            toman_cells += 1;
        }
        let mut seen: Vec<Conv> = Vec::new();
        for c in convs_for(&n.body) {
            if c == Conv::Plain || seen.contains(&c) {
                continue;
            }
            seen.push(c);
            if let Some(v) = votes.iter_mut().find(|(k, _)| *k == c) {
                v.1 += 1;
            }
        }
    }
    let any_sep_vote = votes.iter().any(|(_, n)| *n > 0);
    let best = forced.unwrap_or_else(|| {
        if !any_sep_vote {
            return Conv::Plain;
        }
        votes
            .iter()
            .filter(|(_, n)| *n > 0)
            .min_by_key(|(c, n)| (u32::MAX - *n, c.priority()))
            .map(|(c, _)| *c)
            .unwrap_or(Conv::Plain)
    });
    let column_toman = toman_hint || (toman_cells > 0 && toman_cells == non_empty);
    let mut cells = Vec::with_capacity(norm.len());
    let mut mixed = 0usize;
    let mut invalid = 0usize;
    let mut empty = 0usize;
    for n in &norm {
        if n.body.is_empty() {
            if !n.raw_empty {
                invalid += 1;
                cells.push(ParsedAmount::invalid(
                    "مبلغ قابل تشخیص نیست (بدون رقم)".into(),
                ));
            } else {
                empty += 1;
                cells.push(ParsedAmount::invalid("مبلغ خالی است".into()));
            }
            continue;
        }
        let plain_body = !n.body.contains(',') && !n.body.contains('.') && !n.body.contains(' ');
        if plain_body && best != Conv::Plain && best != Conv::SpaceThousands {
            // عدد ساده در ستون با جداکننده/اعشار: مقدار صحیح، بدون پرچم
            if let Some(raw) = parse_with_conv(&n.body, Conv::Plain) {
                cells.push(build(n, best, raw, column_toman, None));
                continue;
            }
        }
        if let Some(raw) = parse_with_conv(&n.body, best) {
            cells.push(build(n, best, raw, column_toman, None));
            continue;
        }
        // عادت دیگری (متفاوت از ستون)
        let alts = convs_for(&n.body);
        match pick_conv(&alts) {
            Some(c) => {
                mixed += 1;
                let raw = parse_with_conv(&n.body, c).expect("convs_for only yields parsing convs");
                cells.push(build(n, c, raw, column_toman, Some(best)));
            }
            None => {
                invalid += 1;
                cells.push(ParsedAmount::invalid(format!(
                    "مبلغ قابل تشخیص نیست («{}»)",
                    crate::persian::to_persian_digits(n.body.trim())
                )));
            }
        }
    }
    let mut note = format!("عادت جداکنندهٔ ستون: {}", best.label_fa());
    if column_toman {
        note.push_str("؛ ستون به تومان است (×۱۰ اعمال شد)");
    }
    if mixed > 0 {
        note.push_str(&format!("؛ {} سلول با عادت متفاوت", fa(mixed as i64)));
    }
    AmountColumn {
        conv: best,
        cells,
        mixed_cells: mixed,
        invalid_cells: invalid,
        empty_cells: empty,
        toman: column_toman,
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(p: &ParsedAmount) -> i64 {
        p.value.unwrap_or(-1)
    }

    #[test]
    fn plain_and_thousands_conventions() {
        assert_eq!(parse_one("1250000").value, Some(1250000));
        let col = resolve_column(&["1,250,000", "250,000", "3,000"], None, false);
        assert_eq!(col.conv, Conv::CommaThousands);
        assert_eq!(v(&col.cells[0]), 1_250_000);
        assert_eq!(col.cells[0].status, AmountStatus::Ok);
        // نقطه هزارگان — باگ قبلی: این‌ها حذف می‌شدند
        let col = resolve_column(&["4.000.000", "12.750", "1.500.000.000"], None, false);
        assert_eq!(col.conv, Conv::DotThousands, "{col:?}");
        assert_eq!(v(&col.cells[0]), 4_000_000);
        assert_eq!(v(&col.cells[1]), 12_750);
        assert_eq!(v(&col.cells[2]), 1_500_000_000);
        // فاصله هزارگان (ساده و NBSP)
        let col = resolve_column(&["1 250 000", "4\u{00A0}500"], None, false);
        assert_eq!(col.conv, Conv::SpaceThousands, "{col:?}");
        assert_eq!(v(&col.cells[1]), 4_500);
        // جداکنندهٔ عربی ٬ و ارقام فارسی
        let col = resolve_column(&["۱٬۲۵۰٬۰۰۰", "۲۵۰٬۰۰۰"], None, false);
        assert_eq!(col.conv, Conv::CommaThousands);
        assert_eq!(v(&col.cells[0]), 1_250_000);
        assert_eq!(parse_one("۵٬۰۰۰٬۰۰۰ ریال").value, Some(5_000_000));
    }

    #[test]
    fn decimal_conventions() {
        let col = resolve_column(&["1,250.50", "2,000.25", "999.99"], None, false);
        assert_eq!(col.conv, Conv::CommaDot, "{col:?}");
        assert_eq!(v(&col.cells[0]), 1251);
        assert_eq!(col.cells[0].status, AmountStatus::Repaired);
        assert!(col.cells[0].note.contains("اعشار"));
        assert_eq!(v(&col.cells[1]), 2000);
        let col = resolve_column(&["1.250,50", "3,25"], None, false);
        assert_eq!(col.conv, Conv::DotComma, "{col:?}");
        assert_eq!(v(&col.cells[0]), 1251);
        assert_eq!(v(&col.cells[1]), 3);
        assert_eq!(parse_one("4.5").value, Some(5));
        assert_eq!(parse_one("4.5").status, AmountStatus::Repaired);
        assert_eq!(parse_one("12,34").value, Some(12));
    }

    #[test]
    fn ambiguous_single_dot_resolved_at_column_level() {
        // ستونی که بیشترش «x.xxx.yyy» است → «4.500» هم هزارگان خوانده می‌شود
        let col = resolve_column(&["1.250.000", "4.500", "999.000"], None, false);
        assert_eq!(col.conv, Conv::DotThousands);
        assert_eq!(v(&col.cells[1]), 4_500);
        assert_eq!(col.cells[1].status, AmountStatus::Ok);
        // ستون کوتاه فقط «4.500» → هزارگان (بافت ایران) بدون پرچم؟ خیر: ابهام باید دیده شود
        let col = resolve_column(&["4.500", "12.750"], None, false);
        assert_eq!(col.conv, Conv::DotThousands);
        // سه رقم اعشار با هر دو جداکننده → ابهام
        let col = resolve_column(&["1,250.500"], None, false);
        assert_eq!(col.cells[0].status, AmountStatus::Ambiguous);
        assert!(col.cells[0].note.contains("هزارگان"));
    }

    #[test]
    fn signs_and_indicators() {
        assert!(parse_one("(2,500)").negative);
        assert_eq!(v(&parse_one("(2,500)")), 2_500);
        assert!(parse_one("-۲۵۰٬۰۰۰").negative);
        assert!(parse_one("2,500-").negative);
        assert_eq!(parse_one("500 CR").indicator, Some(Indicator::Credit));
        assert_eq!(parse_one("500 DR").indicator, Some(Indicator::Debit));
        assert!(parse_one("500 DR").negative);
        assert_eq!(parse_one("۵۰۰ بستانکار").indicator, Some(Indicator::Credit));
        assert_eq!(parse_one("۵۰۰ برداشت").indicator, Some(Indicator::Debit));
    }

    #[test]
    fn toman_is_converted() {
        let p = parse_one("۲٬۵۰۰ تومان");
        assert_eq!(p.value, Some(25_000));
        assert!(p.toman);
        assert_eq!(p.status, AmountStatus::Repaired);
        // کل ستون تومان
        let col = resolve_column(&["250,000 تومان", "1,000 تومان"], None, false);
        assert!(col.toman);
        assert_eq!(v(&col.cells[0]), 2_500_000);
        // یک سلول تومان در ستون ریالی
        let col = resolve_column(&["250,000 ریال", "1,000 تومان"], None, false);
        assert!(!col.toman);
        assert_eq!(v(&col.cells[1]), 10_000);
        assert!(col.cells[1].toman);
    }

    #[test]
    fn reversed_groups_and_digits_are_repaired() {
        for s in ["000.000.4", "000,000,4", "۰۰۰.۰۰۰.۴"] {
            let p = parse_one(s);
            assert_eq!(p.value, Some(4_000_000), "{s} → {p:?}");
            assert_eq!(p.status, AmountStatus::Repaired, "{s}");
            assert!(p.note.contains("معکوس"), "{s}");
        }
        let p = parse_one("0000005");
        assert_eq!(p.value, Some(5_000_000));
        assert_eq!(p.status, AmountStatus::Repaired);
        let col = resolve_column(&["000.000.4", "000.052", "000.005.1"], None, false);
        assert_eq!(v(&col.cells[1]), 250_000, "{col:?}");
        assert_eq!(v(&col.cells[2]), 1_500_000, "{col:?}");
        // فقط ترتیب گروه‌ها وارونه (ارقام سالم): «000.000.250» → ۲۵۰٬۰۰۰٬۰۰۰
        assert_eq!(parse_one("000.000.250").value, Some(250_000_000));
    }

    #[test]
    fn invalid_and_empty_are_flagged_not_dropped() {
        for s in ["abc", "", "   ", "12,34.5.6", "1.2.3"] {
            let p = parse_one(s);
            assert_eq!(p.status, AmountStatus::Invalid, "{s} → {p:?}");
        }
        let col = resolve_column(&["1,000", "abc", "2,000"], None, false);
        assert_eq!(col.invalid_cells, 1);
        assert_eq!(col.cells[1].status, AmountStatus::Invalid);
        let col = resolve_column(&["1,000", "", "2,000"], None, false);
        assert_eq!(col.empty_cells, 1);
        assert_eq!(col.cells[1].note, "مبلغ خالی است");
    }

    #[test]
    fn mixed_convention_cell_is_flagged() {
        let col = resolve_column(&["1,250,000", "2.500.000", "3,000,000"], None, false);
        assert_eq!(col.conv, Conv::CommaThousands);
        assert_eq!(col.cells[1].status, AmountStatus::Ambiguous);
        assert_eq!(v(&col.cells[1]), 2_500_000);
        assert_eq!(col.mixed_cells, 1);
        // کاربر عادت را دستی تعیین کند
        let col = resolve_column(&["4.500", "12.750"], Some(Conv::DotDecimal), false);
        assert_eq!(col.conv, Conv::DotDecimal);
        assert_eq!(v(&col.cells[0]), 5);
    }

    #[test]
    fn mixed_digits_in_one_column() {
        let col = resolve_column(&["۱,۲۵۰,۰۰۰", "1,500,000", "۲,۰۰۰,۰۰۰ ریال"], None, false);
        assert_eq!(col.conv, Conv::CommaThousands);
        assert_eq!(v(&col.cells[1]), 1_500_000);
        assert_eq!(v(&col.cells[2]), 2_000_000);
        assert_eq!(col.cells[2].status, AmountStatus::Ok);
    }
}

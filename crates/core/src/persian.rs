//! پردازش متن و ارقام فارسی: نرمال‌سازی، تجزیه مبلغ ریال، فرمت‌بندی، شباهت متن.

/// تبدیل ارقام فارسی/عربی به لاتین
pub fn to_english_digits(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = match c {
            '۰'..='۹' => char::from_u32('0' as u32 + (c as u32 - '۰' as u32)).unwrap_or(c),
            '٠'..='٩' => char::from_u32('0' as u32 + (c as u32 - '٠' as u32)).unwrap_or(c),
            _ => c,
        };
        out.push(c);
    }
    out
}

/// تبدیل ارقام لاتین به فارسی (برای نمایش)
pub fn to_persian_digits(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = if c.is_ascii_digit() {
            char::from_u32('۰' as u32 + (c as u32 - '0' as u32)).unwrap_or(c)
        } else {
            c
        };
        out.push(c);
    }
    out
}

/// نرمال‌سازی متن فارسی: ي→ی، ك→ک، حذف اعراب، ZWNJ→فاصله، فشرده‌سازی فاصله‌ها
pub fn normalize_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = false;
    for c in s.chars() {
        let c = match c {
            'ي' => 'ی',
            'ك' => 'ک',
            'ة' => 'ه',
            'أ' | 'إ' => 'ا',
            '\u{200c}' | '\u{200f}' | '\u{200e}' => ' ', // ZWNJ / کنترل جهت
            '\u{064B}'..='\u{0652}' | '\u{0670}' | '\u{0640}' => continue, // اعراب و کشیده
            _ => c,
        };
        if c.is_whitespace() {
            if !last_space && !out.is_empty() {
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

fn is_persian_letter(c: char) -> bool {
    ('\u{0600}'..='\u{06FF}').contains(&c) || ('\u{FB50}'..='\u{FDFF}').contains(&c)
}

/// سهم حروف فارسی در متن (۰..۱)
pub fn persian_ratio(s: &str) -> f32 {
    let total = s.chars().filter(|c| !c.is_whitespace()).count();
    if total == 0 {
        return 0.0;
    }
    let fa = s.chars().filter(|c| is_persian_letter(*c)).count();
    fa as f32 / total as f32
}

/// تجزیه مبلغ به ریال. خروجی: (مبلغ، هشدارها)
///
/// پشتیبانی: «۱٬۲۵۰٬۰۰۰»، «1,250,000»، «(۲۵۰٬۰۰۰)»، «-۲۵۰٬۰۰۰»، «۲۵٬۰۰۰ ریال»،
/// «۲٬۵۰۰ تومان» (تبدیل ×۱۰ با هشدار)، «۱٬۲۵۰٫۵۰» (گرد کردن با هشدار).
pub fn parse_amount(s: &str) -> Option<(i64, Vec<String>)> {
    let mut warnings = Vec::new();
    let raw = to_english_digits(s);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_lowercase();
    let mut negative = false;
    let mut body = lower.to_string();
    if body.contains("تومان") || body.contains("toman") || body.contains("tomans") {
        warnings.push("مبلغ به تومان بود و ×۱۰ به ریال تبدیل شد".to_string());
        body = body
            .replace("تومان", "")
            .replace("toman", "")
            .replace("tomans", "");
    }
    body = body
        .replace("ریال", "")
        .replace("rial", "")
        .replace("rount", "");
    if body.contains('(') && body.contains(')') {
        negative = true;
        body = body.replace(['(', ')'], "");
    }
    if body.contains('-') {
        negative = true;
        body = body.replace('-', "");
    }
    let body = body.trim();
    if body.is_empty() {
        return None;
    }
    // جداساز اعشار: ٫ یا . — اگر بعد از آن فقط رقم بود
    let mut int_part = String::new();
    let mut frac: Option<String> = None;
    for c in body.chars() {
        match c {
            '٬' | '،' | ',' | ' ' | '\'' | '\u{200c}' => {}
            '٫' | '.' => {
                if frac.is_none() {
                    frac = Some(String::new());
                } else {
                    return None; // دو نقطه اعشار
                }
            }
            '0'..='9' => {
                if let Some(f) = frac.as_mut() {
                    f.push(c)
                } else {
                    int_part.push(c);
                }
            }
            _ => return None, // نویسه غیرمجاز → عدد نیست
        }
    }
    if int_part.is_empty() && frac.as_deref().map(|f| f.is_empty()).unwrap_or(true) {
        return None;
    }
    let mut value: i64 = if int_part.is_empty() {
        0
    } else {
        int_part.parse().ok()?
    };
    if let Some(f) = frac {
        let f = f.trim_end_matches('0').to_string();
        if !f.is_empty() {
            let fval: f64 = format!("0.{f}").parse().ok()?;
            warnings.push(format!("بخش اعشار مبلغ گرد شد: {f}"));
            if fval >= 0.5 {
                value += 1;
            }
        }
    }
    if warnings.iter().any(|w| w.contains("تومان")) {
        value *= 10;
    }
    if negative {
        value = -value;
    }
    Some((value, warnings))
}

/// فرمت مبلغ با جداکننده هزارگان: 1250000 → «1,250,000» یا «۱٬۲۵۰٬۰۰۰»
pub fn format_number(v: i64, persian: bool) -> String {
    let neg = v < 0;
    let digits = v.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let out = if neg { format!("({grouped})") } else { grouped };
    if persian {
        let out = to_persian_digits(&out);
        out.replace(',', "٬")
    } else {
        out
    }
}

/// «1,250,000 ریال»
pub fn format_rial(v: i64, persian: bool) -> String {
    format!("{} ریال", format_number(v, persian))
}

/// فاصله لِوِنشتاین روی نویسه‌ها
pub fn levenshtein(a: &[char], b: &[char]) -> usize {
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur[j + 1] = (cur[j] + 1).min(prev[j + 1] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// شباهت دو متن (۰..۱): بیشینهٔ لِوِنشتاین نرمال‌شده و ژاکارد توکنی روی متن نرمال‌شده
pub fn similarity(a: &str, b: &str) -> f32 {
    let na = normalize_text(a);
    let nb = normalize_text(b);
    if na.is_empty() && nb.is_empty() {
        return 1.0;
    }
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    let ca: Vec<char> = na.chars().collect();
    let cb: Vec<char> = nb.chars().collect();
    let lev = 1.0 - (levenshtein(&ca, &cb) as f32 / ca.len().max(cb.len()) as f32);
    let ta: std::collections::HashSet<&str> = na.split_whitespace().collect();
    let tb: std::collections::HashSet<&str> = nb.split_whitespace().collect();
    let inter = ta.intersection(&tb).count();
    let union = ta.union(&tb).count();
    let jac = if union == 0 {
        0.0
    } else {
        inter as f32 / union as f32
    };
    lev.max(jac)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_digits() {
        assert_eq!(to_english_digits("۱۴۰۵/۰۹/۰۷"), "1405/09/07");
        assert_eq!(to_english_digits("٠١٢"), "012");
        assert_eq!(to_persian_digits("1405"), "۱۴۰۵");
    }

    #[test]
    fn test_parse_amount_variants() {
        assert_eq!(parse_amount("۱٬۲۵۰٬۰۰۰").unwrap().0, 1_250_000);
        assert_eq!(parse_amount("1,250,000").unwrap().0, 1_250_000);
        assert_eq!(parse_amount("1250000").unwrap().0, 1_250_000);
        assert_eq!(parse_amount("25,000 ریال").unwrap().0, 25_000);
        assert_eq!(parse_amount("(250,000)").unwrap().0, -250_000);
        assert_eq!(parse_amount("-250,000").unwrap().0, -250_000);
        let (v, w) = parse_amount("2,500 تومان").unwrap();
        assert_eq!(v, 25_000);
        assert!(w.iter().any(|x| x.contains("تومان")));
        let (v, w) = parse_amount("۱٬۲۵۰٫۵۰").unwrap();
        assert_eq!(v, 1_251);
        assert!(w.iter().any(|x| x.contains("اعشار")));
        assert_eq!(parse_amount("abc"), None);
        assert_eq!(parse_amount(""), None);
    }

    #[test]
    fn test_format_number() {
        assert_eq!(format_number(1_250_000, false), "1,250,000");
        assert_eq!(format_number(1_250_000, true), "۱٬۲۵۰٬۰۰۰");
        assert_eq!(format_number(-500, false), "(500)");
        assert_eq!(format_rial(25_000, false), "25,000 ریال");
    }

    #[test]
    fn test_normalize() {
        assert_eq!(normalize_text("واریز  كارتخوان"), "واریز کارتخوان");
        assert_eq!(normalize_text("ســـود"), "سود");
        assert_eq!(normalize_text("شرح\u{200c}ها"), "شرح ها");
    }

    #[test]
    fn test_similarity() {
        let s = similarity("واریز کارتخوان فروش", "وصول کارتخوان فروشگاهی");
        assert!(s > 0.4, "similarity={s}");
        assert!(similarity("انتقال به بانک ملی", "حواله به بانک ملی") > 0.55);
        assert!(similarity("پرداخت حقوق آبان", "پرداخت حقوق کارکنان آبان") > 0.7);
        assert!(similarity("یک متن", "چیز کاملا متفاوت دیگر") < 0.5);
        assert_eq!(similarity("", ""), 1.0);
        assert_eq!(similarity("abc", ""), 0.0);
    }
}

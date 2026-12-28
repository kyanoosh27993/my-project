//! بازسازی متن فارسی از PDF: تا کردن فرم‌های نمایشی + ترتیب دیداری→منطقی (مصوبات D14/D15).
//!
//! PDF متن را همیشه به‌ترتیب «نقاشی چپ‌به‌راست» ذخیره می‌کند؛ برای فارسی یعنی
//! حروف هر واژه وارونه و ترتیب قطعه‌ها دیداری است. این ماژول معکوسِ قطعیِ آن است:
//! توکن‌بندی به اجراهای RTL/LTR/خنثی، معکوس‌سازی توالی اجراها، معکوس داخلی اجرای RTL،
//! حفظ اجرای LTR (ارقام/لاتین)، و آینه‌کردن پرانتزها.

/// آیا نویسه‌ای از خط عربی/فارسی است؟
pub fn is_rtl_char(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{08A0}'..='\u{08FF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
        && !matches!(
            c,
            '\u{060C}' | '\u{061B}' | '\u{061F}' | '\u{066B}' | '\u{066C}' | '\u{0640}'
        )
}

/// نویسه‌های «چسبیده به زمینه LTR»: ارقام، لاتین و علائم رایج داخل اعداد.
fn is_ltr_char(c: char) -> bool {
    c.is_ascii_digit()
        || c.is_ascii_alphabetic()
        || matches!(c, '۰'..='۹' | '٠'..='٩' | '/' | '.' | ',' | ':' | '-' | '+' | '%' | '(' | ')' | '\u{066C}' | '\u{066B}')
}

/// آینه‌کردن جفت‌براکت‌ها در وارون‌سازی (رفتار استاندارد bidi)
fn mirror(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        _ => c,
    }
}

#[path = "fold_table.rs"]
mod fold_table;

/// تا کردن فرم‌های نمایشی (U+FB50–FDFF، U+FE70–FEFF) به حروف پایه (جدول تولیدشده از داده یونیکد).
pub fn fold_presentation_forms(s: &str) -> String {
    if !has_presentation_forms(s) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match fold_table::fold_char(c) {
            Some(base) => out.push_str(base),
            None => out.push(c),
        }
    }
    out
}

/// آیا رشته حاوی فرم نمایشی است؟ (سیگنال قوی «متن دیداریِ شکل‌گرفته»)
pub fn has_presentation_forms(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c, '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}'))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Dir {
    Rtl,
    Ltr,
    Neutral,
}

fn class_of(c: char) -> Dir {
    if is_ltr_char(c) {
        Dir::Ltr
    } else if is_rtl_char(c) {
        Dir::Rtl
    } else {
        Dir::Neutral
    }
}

/// تبدیل یک قطعه متن «دیداری» (ترتیب نقاشی چپ‌به‌راست) به «منطقی».
///
/// الگوریتم (بیدای ساده‌شده قطعی):
/// ۱) توکن‌بندی به اجراهای RTL/LTR/خنثی؛
/// ۲) جهت‌یابی خنثی‌ها: بین دو اجرای هم‌جهت → همان جهت؛ در لبه یا بین جهت‌های
///    متفاوت → جهت پاراگراف (اکثریت حروف)؛
/// ۳) ادغام اجراها به «گروه‌های هم‌جهت»؛
/// ۴) گروه RTL درونی معکوس و آینه می‌شود، گروه LTR دست‌نخورده؛
/// ۵) اگر پاراگراف RTL است توالی گروه‌ها معکوس می‌شود (در LTR حفظ می‌شود).
///
/// نتیجه: متن تمام-LTR (انگلیسی/عدد) بدون تغییر می‌ماند؛ عدد داخل جمله فارسی
/// سالم می‌ماند؛ واژه‌های فارسیِ دیداری به منطقی برمی‌گردند.
pub fn visual_to_logical(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    // توکن‌بندی
    let mut runs: Vec<(Dir, Vec<char>)> = Vec::new();
    for c in s.chars() {
        let d = class_of(c);
        if let Some(last) = runs.last_mut() {
            if last.0 == d {
                last.1.push(c);
                continue;
            }
        }
        runs.push((d, vec![c]));
    }
    if runs.len() == 1 {
        return match runs[0].0 {
            Dir::Rtl => runs[0].1.iter().rev().map(|c| mirror(*c)).collect(),
            _ => s.to_string(),
        };
    }
    // جهت پاراگراف: اکثریت حروف الفبایی (تساوی → RTL به‌سود دامنه فارسی)
    let rtl_letters = runs
        .iter()
        .filter(|(d, _)| *d == Dir::Rtl)
        .map(|(_, cs)| cs.len())
        .sum::<usize>();
    let ltr_letters = runs
        .iter()
        .filter(|(d, _)| *d == Dir::Ltr)
        .map(|(_, cs)| cs.len())
        .sum::<usize>();
    let para_rtl = rtl_letters >= ltr_letters;

    // جهت‌یابی خنثی‌ها (N1/N2 ساده‌شده)
    let n = runs.len();
    let mut resolved: Vec<Dir> = Vec::with_capacity(n);
    for (i, (d, _)) in runs.iter().enumerate() {
        if *d != Dir::Neutral {
            resolved.push(*d);
            continue;
        }
        let prev = if i > 0 { Some(runs[i - 1].0) } else { None };
        let next = if i + 1 < n { Some(runs[i + 1].0) } else { None };
        match (prev, next) {
            (Some(a), Some(b)) if a == b && a != Dir::Neutral => resolved.push(a),
            _ => resolved.push(if para_rtl { Dir::Rtl } else { Dir::Ltr }),
        }
    }
    // ادغام به گروه‌های هم‌جهت
    let mut groups: Vec<(Dir, Vec<char>)> = Vec::new();
    for (i, (_, cs)) in runs.into_iter().enumerate() {
        let rd = resolved[i];
        if let Some(last) = groups.last_mut() {
            if last.0 == rd {
                last.1.extend(cs);
                continue;
            }
        }
        groups.push((rd, cs));
    }
    // اعمال جهت: معکوس داخلی RTL + معکوس توالی در پاراگراف RTL
    let order: Vec<usize> = if para_rtl {
        (0..groups.len()).rev().collect()
    } else {
        (0..groups.len()).collect()
    };
    let mut out = String::with_capacity(s.len());
    for i in order {
        let (d, chars) = &groups[i];
        if *d == Dir::Rtl {
            let mut v: Vec<char> = chars.iter().map(|c| mirror(*c)).collect();
            v.reverse();
            out.extend(v);
        } else {
            out.extend(chars.iter().copied());
        }
    }
    out
}

/// آیا رشته «عددی» است؟ (ارقام و جداکننده‌ها — برای چسباندن بدون فاصله)
pub fn is_numberish(s: &str) -> bool {
    !s.is_empty()
        && s.chars().all(|c| {
            c.is_ascii_digit()
                || matches!(c, '۰'..='۹' | '٠'..='٩' | '٬' | '٫' | ',' | '.' | '/' | '-')
        })
}

/// مرتب‌سازی منطقی «قطعه‌های منطقیِ چیده‌شده به‌ترتیب دیداری» در سطح سلول.
///
/// همان الگوریتم گروهی `visual_to_logical` یک سطح بالاتر: قطعه‌های RTL/LTR/خنثی
/// گروه‌بندی می‌شوند؛ در خط RTL توالی گروه‌ها معکوس و گروه RTL درونی معکوس
/// می‌شود؛ گروه LTR (مثل ارقام) به‌هم می‌چسبد. خروجی: متن منطقی سلول.
pub fn order_fragments(frags: &[String], line_rtl: bool) -> String {
    if frags.is_empty() {
        return String::new();
    }
    if frags.len() == 1 {
        return frags[0].clone();
    }
    // طبقه‌بندی هر قطعه (با همان اولویت سطح نویسه: ارقام فارسی LTR هستند، نه RTL)
    let class_of_frag = |s: &str| -> Dir {
        let mut has_rtl = false;
        let mut has_ltr = false;
        for c in s.chars() {
            match class_of(c) {
                Dir::Rtl => has_rtl = true,
                Dir::Ltr => has_ltr = true,
                Dir::Neutral => {}
            }
        }
        if has_rtl {
            Dir::Rtl
        } else if has_ltr {
            Dir::Ltr
        } else {
            Dir::Neutral
        }
    };
    let n = frags.len();
    let classes: Vec<Dir> = frags.iter().map(|s| class_of_frag(s)).collect();
    // جهت‌یابی خنثی‌ها
    let mut resolved: Vec<Dir> = Vec::with_capacity(n);
    for (i, d) in classes.iter().enumerate() {
        if *d != Dir::Neutral {
            resolved.push(*d);
            continue;
        }
        let prev = if i > 0 { Some(classes[i - 1]) } else { None };
        let next = if i + 1 < n {
            Some(classes[i + 1])
        } else {
            None
        };
        match (prev, next) {
            (Some(a), Some(b)) if a == b && a != Dir::Neutral => resolved.push(a),
            _ => resolved.push(if line_rtl { Dir::Rtl } else { Dir::Ltr }),
        }
    }
    // گروه‌بندی
    let mut groups: Vec<(Dir, Vec<usize>)> = Vec::new();
    for i in 0..n {
        if let Some(last) = groups.last_mut() {
            if last.0 == resolved[i] {
                last.1.push(i);
                continue;
            }
        }
        groups.push((resolved[i], vec![i]));
    }
    // ترتیب گروه‌ها
    let order: Vec<usize> = if line_rtl {
        (0..groups.len()).rev().collect()
    } else {
        (0..groups.len()).collect()
    };
    let mut parts: Vec<String> = Vec::new();
    for gi in order {
        let (d, idxs) = &groups[gi];
        let seq: Vec<&String> = if *d == Dir::Rtl {
            idxs.iter().rev().map(|i| &frags[*i]).collect()
        } else {
            idxs.iter().map(|i| &frags[*i]).collect()
        };
        // چسباندن با فاصله هوشمند (بدون فاصله بین قطعات عددی)
        let mut s = String::new();
        for (k, part) in seq.iter().enumerate() {
            if k > 0 {
                let prev_num = seq[k - 1]
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '۰'..='۹'))
                    || is_numberish(seq[k - 1]);
                let cur_num = is_numberish(part);
                if !(prev_num && cur_num) {
                    s.push(' ');
                }
            }
            s.push_str(part);
        }
        parts.push(s);
    }
    parts.join(" ")
}

/// پس‌پردازش سلول: تا کردن فرم‌ها، بازسازی منطقی، حذف کشیده و فشرده‌سازی فاصله‌ها.
/// نهایتاً normalize_text موجود برای یکسان‌سازی کامل (ی/ک، ارقام و...) اعمال می‌شود.
pub fn cell_text(visual: &str) -> String {
    let folded = fold_presentation_forms(visual);
    let logical = visual_to_logical(&folded);
    let mut cleaned = String::with_capacity(logical.len());
    let mut last_space = false;
    for c in logical.chars() {
        if c == '\u{0640}' {
            continue; // کشیده
        }
        if c.is_whitespace() {
            if !last_space {
                cleaned.push(' ');
            }
            last_space = true;
        } else {
            cleaned.push(c);
            last_space = false;
        }
    }
    crate::persian::normalize_text(cleaned.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rtl_word_reversal() {
        // «واریز» در ترتیب دیداری = زیراو
        assert_eq!(visual_to_logical("زیراو"), "واریز");
        assert_eq!(visual_to_logical("خیرات"), "تاریخ");
        assert_eq!(visual_to_logical("حرش"), "شرح");
    }

    #[test]
    fn test_ltr_identity() {
        assert_eq!(visual_to_logical("۱۴۰۳/۰۸/۲۳"), "۱۴۰۳/۰۸/۲۳");
        assert_eq!(visual_to_logical("1,250,000"), "1,250,000");
        assert_eq!(visual_to_logical("TRN-77701"), "TRN-77701");
        assert_eq!(visual_to_logical("۱۲۳٬۴۵۶"), "۱۲۳٬۴۵۶");
    }

    #[test]
    fn test_mixed_rtl_number() {
        // منطقی: «فاکتور ۱۰۰۱» → دیداری: «۱۰۰۱» سپس «روتکاف»
        let visual = "۱۰۰۱ روتکاف";
        assert_eq!(visual_to_logical(visual), "فاکتور ۱۰۰۱");
    }

    #[test]
    fn test_number_inside_persian_not_flipped() {
        // منطقی: «واریز ۱۲٬۰۰۰ ریال» — دیداری (چپ‌به‌راست): ریالِ وارونه، فاصله، عدد، فاصله، واریزِ وارونه
        let visual = "لایر ۱۲٬۰۰۰ زیراو";
        assert_eq!(visual_to_logical(visual), "واریز ۱۲٬۰۰۰ ریال");
    }

    #[test]
    fn test_pure_ltr_phrase_unchanged() {
        // جمله تمام-لاتینی با فاصله نباید وارونه شود (باگ پیشین: معکوس توالی اجراها)
        assert_eq!(visual_to_logical("POS Sale Shop A"), "POS Sale Shop A");
        assert_eq!(visual_to_logical("Bank Fee Monthly"), "Bank Fee Monthly");
    }

    #[test]
    fn test_presentation_forms_fold() {
        // «تست» با فرم‌های نمایشی (مجزا/پایانی/میانی/آغازین) در ترتیب دیداری
        // ﺖ(پایانی) ﺳ(میانی) ﺗ(آغازین) → دیداری «ﺖﺳﺗ» → تا + معکوس = «تست»
        let visual = "\u{FE96}\u{FEB4}\u{FE97}";
        assert_eq!(cell_text(visual), "تست");
        // لا لیگاچر: U+FEFB (لا مجزا)
        assert_eq!(fold_presentation_forms("\u{FEFB}"), "لا");
        assert_eq!(fold_presentation_forms("\u{FDF2}"), "الله");
    }

    #[test]
    fn test_mirror_brackets() {
        // منطقی: «(تست)» → دیداری: «)تست(» با آینه‌شدن براکت‌ها: «)ﺖﺳﺗ(»
        let visual = ")\u{FE96}\u{FEB4}\u{FE97}(";
        assert_eq!(cell_text(visual), "(تست)");
    }

    #[test]
    fn test_tatweel_removed() {
        assert!(!cell_text("تـست").contains('\u{0640}'));
        assert_eq!(cell_text("تـست"), "تست");
    }

    #[test]
    fn test_has_presentation_forms() {
        assert!(has_presentation_forms("\u{FEFB}"));
        assert!(!has_presentation_forms("سلام"));
    }

    #[test]
    fn test_roundtrip_property() {
        // معکوسِ معکوس برای اجرای تمام‌RTL = اصلی
        let s = "واریز";
        let logical = visual_to_logical(s);
        // دوباره دیداری‌سازی (معکوس منطقی) باید به ورودی برگردد
        assert_eq!(visual_to_logical(&logical), s);
    }
}

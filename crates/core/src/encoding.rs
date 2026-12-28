//! تشخیص خودکار کدگذاری فایل‌های ورودی (مصوبه D6).
//!
//! ترتیب: BOM → UTF-8 سخت‌گیرانه → UTF-16 → ویندوز-۱۲۵۶ → Latin-1.

use encoding_rs::{UTF_16BE, UTF_16LE, WINDOWS_1256};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    Utf8Bom,
    Utf8,
    Utf16Le,
    Utf16Be,
    Windows1256,
    Latin1,
}

impl Encoding {
    pub fn label_fa(&self) -> &'static str {
        match self {
            Encoding::Utf8Bom => "UTF-8 با BOM",
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Windows1256 => "ویندوز-۱۲۵۶",
            Encoding::Latin1 => "Latin-1",
        }
    }
}

/// کشف کدگذاری و تبدیل به متن UTF-8 با گزارش دلایل
pub fn decode_bytes(bytes: &[u8]) -> (String, Encoding, Vec<String>) {
    let mut evidence = Vec::new();
    // BOM ها
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        evidence.push("BOM شناخته شد (EF BB BF)".to_string());
        let s = String::from_utf8_lossy(&bytes[3..]).into_owned();
        return (s, Encoding::Utf8Bom, evidence);
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        evidence.push("BOM UTF-16LE شناخته شد".to_string());
        let (s, _, _) = UTF_16LE.decode(&bytes[2..]);
        return (s.into_owned(), Encoding::Utf16Le, evidence);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        evidence.push("BOM UTF-16BE شناخته شد".to_string());
        let (s, _, _) = UTF_16BE.decode(&bytes[2..]);
        return (s.into_owned(), Encoding::Utf16Be, evidence);
    }
    // UTF-8 سخت‌گیرانه
    if let Ok(s) = std::str::from_utf8(bytes) {
        if bytes.iter().any(|b| *b > 127) {
            evidence.push("بایت‌های غیرASCII به‌صورت UTF-8 معتبر رمزگشایی شد".to_string());
        }
        return (s.to_string(), Encoding::Utf8, evidence);
    }
    // UTF-16 بدون BOM: الگوی بایت صفر متناوب
    let zero_even = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|c| c[0] == 0)
        .count();
    let zero_odd = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .filter(|c| c[1] == 0)
        .count();
    let n = bytes.len() / 2;
    if n > 0 {
        if zero_odd > n / 3 {
            evidence.push("الگوی UTF-16LE بدون BOM تشخیص داده شد".to_string());
            let (s, _, _) = UTF_16LE.decode(bytes);
            return (s.into_owned(), Encoding::Utf16Le, evidence);
        }
        if zero_even > n / 3 {
            evidence.push("الگوی UTF-16BE بدون BOM تشخیص داده شد".to_string());
            let (s, _, _) = UTF_16BE.decode(bytes);
            return (s.into_owned(), Encoding::Utf16Be, evidence);
        }
    }
    // ویندوز-۱۲۵۶ (رایج در نرم‌افزارهای حسابداری ایران)
    let (s, _, had_errors) = WINDOWS_1256.decode(bytes);
    if !had_errors {
        evidence.push(
            "UTF-8 نبود؛ با کدگذاری ویندوز-۱۲۵۶ (رایج در نرم‌افزارهای حسابداری ایران) رمزگشایی شد"
                .to_string(),
        );
        return (s.into_owned(), Encoding::Windows1256, evidence);
    }
    // آخرین چاره
    evidence.push("رمزگشایی با Latin-1 (بدون خطا تضمین‌شده)".to_string());
    let latin: Vec<u16> = bytes.iter().map(|b| *b as u16).collect();
    (String::from_utf16_lossy(&latin), Encoding::Latin1, evidence)
}

/// کشف جداکننده CSV از روی خطوط اولیه
pub fn detect_delimiter(text: &str) -> char {
    let mut best = ',';
    let mut best_count = 0usize;
    for d in [',', ';', '\t', '|'] {
        let count = text
            .lines()
            .take(10)
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.matches(d).count())
            .sum::<usize>();
        if count > best_count {
            best_count = count;
            best = d;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_utf8_bom() {
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice("تاریخ,شرح\n1405/09/01,واریز\n".as_bytes());
        let (s, enc, ev) = decode_bytes(&b);
        assert_eq!(enc, Encoding::Utf8Bom);
        assert!(s.contains("تاریخ"));
        assert!(!ev.is_empty());
    }

    #[test]
    fn test_cp1256() {
        // فایل واقعی CP1256 حروف عربی دارد (ي/ك) چون CP1256 ی فارسی (U+06CC) ندارد
        let (bytes, _, had_err) = encoding_rs::WINDOWS_1256.encode("تاريخ,شرح");
        assert!(!had_err);
        let (s, enc, _) = decode_bytes(&bytes);
        assert_eq!(enc, Encoding::Windows1256);
        // نرمال‌سازی باید ي عربی را به ی فارسی یکسان‌سازی کند
        assert!(
            crate::persian::normalize_text(&s).contains("تاریخ"),
            "got: {s}"
        );
    }

    #[test]
    fn test_utf16_le_bom() {
        let text = "تاریخ,شرح\n";
        let mut b: Vec<u8> = vec![0xFF, 0xFE];
        for u in text.encode_utf16() {
            b.extend_from_slice(&u.to_le_bytes());
        }
        let (s, enc, _) = decode_bytes(&b);
        assert_eq!(enc, Encoding::Utf16Le);
        assert!(s.contains("تاریخ"));
    }

    #[test]
    fn test_delimiter() {
        assert_eq!(detect_delimiter("a,b,c\n1,2,3"), ',');
        assert_eq!(detect_delimiter("a;b;c\n1;2;3"), ';');
        assert_eq!(detect_delimiter("a\tb\tc\n1\t2\t3"), '\t');
    }
}

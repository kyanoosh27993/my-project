//! تقویم جلالی — پورت الگوریتم استاندارد jalaali (مصوبه D5).
//!
//! لنگرهای تست: ۱/۱/۱۴۰۳ = ۲۰۲۴-۰۳-۲۰ ، ۱/۱/۱۴۰۴ = ۲۰۲۵-۰۳-۲۱ ، ۱/۱/۱۴۰۵ = ۲۰۲۶-۰۳-۲۱.

use serde::{Deserialize, Serialize};

const BREAKS: [i64; 20] = [
    -61, 9, 38, 199, 426, 686, 756, 818, 1111, 1181, 1210, 1635, 2060, 2097, 2192, 2262, 2324,
    2394, 2456, 3178,
];

/// تقسیم صحیح با برش به صفر (دقیقاً مطابق `~~` در jalaali.js — نکته حساس الگوریتم)
fn fdiv(a: i64, b: i64) -> i64 {
    a / b
}

fn fmod(a: i64, b: i64) -> i64 {
    a - fdiv(a, b) * b
}

fn jal_cal(jy: i64) -> (i64, i64, i64) {
    // خروجی: (پرش سال، سال میلادی معادل، روز اسفند‌گذرش/مارس)
    let bl = BREAKS.len() as i64;
    let gy = jy + 621;
    let mut leap_j: i64 = -14;
    let mut jp = BREAKS[0];
    let mut jump: i64 = 0;
    if jy < jp || jy >= BREAKS[(bl - 1) as usize] {
        // خارج از محدوده پشتیبانی‌شده
    }
    let mut i: i64 = 1;
    while i < bl {
        let jm = BREAKS[i as usize];
        jump = jm - jp;
        if jy < jm {
            break;
        }
        leap_j = leap_j + fdiv(jump, 33) * 8 + fdiv(fmod(jump, 33), 4);
        jp = jm;
        i += 1;
    }
    let mut n = jy - jp;
    leap_j = leap_j + fdiv(n, 33) * 8 + fdiv(fmod(n, 33) + 3, 4);
    if fmod(jump, 33) == 4 && jump - n == 4 {
        leap_j += 1;
    }
    let leap_g = fdiv(gy, 4) - fdiv((fdiv(gy, 100) + 1) * 3, 4) - 150;
    let march = 20 + leap_j - leap_g;
    if jump - n < 6 {
        n = n - jump + fdiv(jump + 4, 33) * 33;
    }
    let mut leap = fmod(fmod(n + 1, 33) - 1, 4);
    if leap == -1 {
        leap = 4;
    }
    (leap, gy, march)
}

/// شماره روز جلالی → تاریخ میلادی (JDN-based)
fn g2d(gy: i64, gm: i64, gd: i64) -> i64 {
    let mut d =
        fdiv((gy + fdiv(gm - 8, 6) + 100100) * 1461, 4) + fdiv(153 * fmod(gm + 9, 12) + 2, 5) + gd
            - 34840408;
    d = d - fdiv(fdiv(gy + 100100 + fdiv(gm - 8, 6), 100) * 3, 4) + 752;
    d
}

fn d2g(jdn: i64) -> (i64, i64, i64) {
    let mut j = 4 * jdn + 139361631;
    j = j + fdiv(fdiv(4 * jdn + 183187720, 146097) * 3, 4) * 4 - 3908;
    let i = fdiv(fmod(j, 1461), 4) * 5 + 308;
    let gd = fdiv(fmod(i, 153), 5) + 1;
    let gm = fmod(fdiv(i, 153), 12) + 1;
    let gy = fdiv(j, 1461) - 100100 + fdiv(8 - gm, 6);
    (gy, gm, gd)
}

/// شماره روز از ابتدای دوران (JDN داخلی)
fn j2d(jy: i64, jm: i64, jd: i64) -> i64 {
    let (_, gy, march) = jal_cal(jy);
    g2d(gy, 3, march) + (jm - 1) * 31 - fdiv(jm, 7) * (jm - 7) + jd - 1
}

fn d2j(jdn: i64) -> (i64, i64, i64) {
    let gy = d2g(jdn).0;
    let mut jy = gy - 621;
    let (_, _, march) = jal_cal(jy);
    let jdn1f = g2d(gy, 3, march);
    let mut k = jdn - jdn1f;
    if k >= 0 {
        if k <= 185 {
            let jm = 1 + fdiv(k, 31);
            let jd = fmod(k, 31) + 1;
            return (jy, jm, jd);
        }
        k -= 186;
    } else {
        jy -= 1;
        k += 179;
        if jal_cal(jy).0 == 0 {
            k += 1;
        }
    }
    let jm = 7 + fdiv(k, 30);
    let jd = fmod(k, 30) + 1;
    (jy, jm, jd)
}

/// تاریخ جلالی.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct JalaliDate {
    pub y: i32,
    pub m: u8,
    pub d: u8,
}

impl std::fmt::Display for JalaliDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}/{:02}/{:02}", self.y, self.m, self.d)
    }
}

impl JalaliDate {
    pub const fn new(y: i32, m: u8, d: u8) -> Self {
        JalaliDate { y, m, d }
    }

    pub fn from_gregorian(gy: i32, gm: u8, gd: u8) -> Self {
        let jdn = g2d(gy as i64, gm as i64, gd as i64);
        let (y, m, d) = d2j(jdn);
        JalaliDate::new(y as i32, m as u8, d as u8)
    }

    pub fn to_gregorian(&self) -> (i32, u8, u8) {
        let jdn = j2d(self.y as i64, self.m as i64, self.d as i64);
        let (gy, gm, gd) = d2g(jdn);
        (gy as i32, gm as u8, gd as u8)
    }

    /// شماره روز نسبی (برای اختلاف تاریخ و مرتب‌سازی)
    pub fn day_number(&self) -> i64 {
        j2d(self.y as i64, self.m as i64, self.d as i64)
    }

    pub fn from_day_number(jdn: i64) -> Self {
        let (y, m, d) = d2j(jdn);
        JalaliDate::new(y as i32, m as u8, d as u8)
    }

    pub fn add_days(&self, days: i64) -> Self {
        Self::from_day_number(self.day_number() + days)
    }

    /// اختلاف روز: `self - other`
    pub fn diff_days(&self, other: &JalaliDate) -> i64 {
        self.day_number() - other.day_number()
    }

    pub fn is_leap_year(y: i32) -> bool {
        Self::days_in_month(y, 12) == 30
    }

    pub fn days_in_month(y: i32, m: u8) -> u8 {
        match m {
            1..=6 => 31,
            7..=11 => 30,
            12 => {
                let next = j2d(y as i64 + 1, 1, 1);
                let cur = j2d(y as i64, 12, 1);
                (next - cur) as u8
            }
            _ => 0,
        }
    }

    pub fn month_name(&self) -> &'static str {
        const NAMES: [&str; 12] = [
            "فروردین",
            "اردیبهشت",
            "خرداد",
            "تیر",
            "مرداد",
            "شهریور",
            "مهر",
            "آبان",
            "آذر",
            "دی",
            "بهمن",
            "اسفند",
        ];
        NAMES[(self.m as usize).min(11)]
    }

    pub fn weekday_name(&self) -> &'static str {
        // ۱ فروردین ۱۴۰۵ = شنبه → JDN مدولار
        const NAMES: [&str; 7] = [
            "شنبه",
            "یکشنبه",
            "دوشنبه",
            "سه‌شنبه",
            "چهارشنبه",
            "پنجشنبه",
            "جمعه",
        ];
        // JDN % 7 == 0 → شنبه (بر اساس لنگر ۱۴۰۵/۰۱/۰۱ شنبه)
        // لنگرها با تقویم میلادی راستی‌آزمایی شده‌اند: ۱۴۰۳/۰۱/۰۱ = ۲۰۲۴-۰۳-۲۰ (چهارشنبه) و
        // ۱۴۰۵/۰۱/۰۱ = ۲۰۲۶-۰۳-۲۱ (شنبه). با day_numberِ این لنگرها افست +۲ درست است
        // (پارسر قبلی +۱ داشت و یک روز عقب می‌افتاد — گزارش پنل داده).
        let jdn = self.day_number();
        let idx = fmod(jdn + 2, 7) as usize;
        NAMES[idx.min(6)]
    }

    pub fn to_persian_string(&self) -> String {
        let s = format!("{:04}/{:02}/{:02}", self.y, self.m, self.d);
        crate::persian::to_persian_digits(&s)
    }

    pub fn long_string(&self) -> String {
        format!(
            "{} {} {} ({})",
            crate::persian::to_persian_digits(&self.d.to_string()),
            self.month_name(),
            crate::persian::to_persian_digits(&self.y.to_string()),
            self.weekday_name()
        )
    }

    /// تجزیه تاریخ جلالی از متن: «۱۴۰۳/۰۵/۱۲»، «1403-5-12»، «1403.05.12»، «1403 5 12»، سال دومرقمی «03/5/12»
    pub fn parse(s: &str) -> Option<Self> {
        let t = crate::persian::to_english_digits(s);
        let t = t.trim();
        if t.is_empty() {
            return None;
        }
        let parts: Vec<&str> = t
            .split(['/', '-', '.', ' ', '_'])
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() != 3 {
            return None;
        }
        let y_raw: i32 = parts[0].parse().ok()?;
        let m: u8 = parts[1].parse().ok()?;
        let d: u8 = parts[2].parse().ok()?;
        let y = if y_raw < 100 {
            if y_raw < 80 {
                1400 + y_raw
            } else {
                1300 + y_raw
            }
        } else {
            y_raw
        };
        Self::validated(y, m, d)
    }

    /// تجزیه هوشمند: جلالی → میلادی ISO → سریال اکسل
    pub fn parse_any(s: &str) -> Option<Self> {
        if let Some(j) = Self::parse(s) {
            return Some(j);
        }
        let t = crate::persian::to_english_digits(s).trim().to_string();
        // میلادی ISO: yyyy-mm-dd (سال بزرگ یا با پیشوند)
        let parts: Vec<&str> = t.split(['/', '-']).filter(|p| !p.is_empty()).collect();
        if parts.len() == 3 {
            let a: i64 = parts[0].parse().ok()?;
            let b: i64 = parts[1].parse().ok()?;
            let c: i64 = parts[2].parse().ok()?;
            // اگر عدد اول بین 1200 و 1500 بود جلالی است (در parse بالا امتحان شد)؛
            // در غیر این صورت میلادی فرض می‌کنیم (yyyy-mm-dd یا dd/mm/yyyy)
            if (1900..=2200).contains(&a) && (1..=12).contains(&b) && (1..=31).contains(&c) {
                return Some(Self::from_gregorian(a as i32, b as u8, c as u8));
            }
            if (1..=31).contains(&a) && (1..=12).contains(&b) && (1900..=2200).contains(&a) {
                // mm/dd/yyyy نادر — از dd/mm نمی‌توان مطمئن بود؛ فقط سال-محور میلادی را می‌پذیریم
            }
        }
        // سریال اکسل (عدد خالص 5 رقمی به بالا)
        if let Ok(serial) = t.parse::<f64>() {
            if (20_000.0..=80_000.0).contains(&serial) {
                return Some(Self::from_excel_serial(serial));
            }
        }
        None
    }

    /// سریال تاریخ اکسل (مبدأ ۱۸۹۹-۱۲-۳۰)
    pub fn from_excel_serial(serial: f64) -> Self {
        let base = g2d(1899, 12, 30);
        Self::from_day_number(base + serial.round() as i64)
    }

    pub fn to_excel_serial(&self) -> f64 {
        let base = g2d(1899, 12, 30);
        (self.day_number() - base) as f64
    }

    pub fn validated(y: i32, m: u8, d: u8) -> Option<Self> {
        if !(1200..=1500).contains(&y) {
            return None;
        }
        if !(1..=12).contains(&m) {
            return None;
        }
        if d < 1 || d > Self::days_in_month(y, m) {
            return None;
        }
        Some(JalaliDate { y, m, d })
    }
}

/// تاریخ امروز (به وقت ایران) بدون وابستگی خارجی.
pub fn today_jalali() -> JalaliDate {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = (now + 12_600) / 86_400; // +۳:۳۰ تهران
    let base = g2d(1970, 1, 1);
    JalaliDate::from_day_number(base + days)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_anchor_dates() {
        // لنگرهای تأییدشده با منابع تقویم
        assert_eq!(
            JalaliDate::new(1403, 1, 1).to_gregorian(),
            (2024, 3, 20),
            "۱ فروردین ۱۴۰۳"
        );
        assert_eq!(
            JalaliDate::new(1404, 1, 1).to_gregorian(),
            (2025, 3, 21),
            "۱ فروردین ۱۴۰۴"
        );
        assert_eq!(
            JalaliDate::new(1405, 1, 1).to_gregorian(),
            (2026, 3, 21),
            "۱ فروردین ۱۴۰۵"
        );
        assert_eq!(
            JalaliDate::from_gregorian(2026, 3, 21),
            JalaliDate::new(1405, 1, 1)
        );
    }

    #[test]
    fn test_leap_and_month_lengths() {
        assert!(JalaliDate::is_leap_year(1403), "۱۴۰۳ کبیسه است");
        assert!(!JalaliDate::is_leap_year(1404));
        assert_eq!(JalaliDate::days_in_month(1403, 12), 30);
        assert_eq!(JalaliDate::days_in_month(1404, 12), 29);
        assert_eq!(JalaliDate::days_in_month(1405, 7), 30);
        assert_eq!(JalaliDate::days_in_month(1405, 1), 31);
        // ۳۰ اسفند ۱۴۰۳ = ۲۰ مارس ۲۰۲۵
        assert_eq!(JalaliDate::new(1403, 12, 30).to_gregorian(), (2025, 3, 20));
    }

    #[test]
    fn test_roundtrip_wide_range() {
        // رفت‌وبرگشت روی بازه وسیع: ۱۳۵۰ تا ۱۴۵۰
        let start = j2d(1350, 1, 1);
        let end = j2d(1450, 1, 1);
        let mut jdn = start;
        while jdn <= end {
            let (y, m, d) = d2j(jdn);
            let back = j2d(y, m, d);
            assert_eq!(back, jdn, "roundtrip failed at jdn={jdn}");
            let g = d2g(jdn);
            assert_eq!(g2d(g.0, g.1, g.2), jdn);
            jdn += 1;
        }
    }

    #[test]
    fn test_parse_variants() {
        assert_eq!(
            JalaliDate::parse("۱۴۰۵/۰۹/۰۷"),
            Some(JalaliDate::new(1405, 9, 7))
        );
        assert_eq!(
            JalaliDate::parse("1403-5-12"),
            Some(JalaliDate::new(1403, 5, 12))
        );
        assert_eq!(
            JalaliDate::parse("1403.05.12"),
            Some(JalaliDate::new(1403, 5, 12))
        );
        assert_eq!(
            JalaliDate::parse("03/5/12"),
            Some(JalaliDate::new(1403, 5, 12))
        );
        assert_eq!(JalaliDate::parse("1405/13/01"), None, "ماه نامعتبر");
        assert_eq!(
            JalaliDate::parse("1404/12/30"),
            None,
            "اسفند غیرکبیسه ۳۰ روز ندارد"
        );
        assert_eq!(
            JalaliDate::parse_any("2026-12-28").map(|j| (j.y, j.m, j.d)),
            Some((1405, 10, 7)),
            "میلادی ISO → جلالی"
        );
    }

    #[test]
    fn test_excel_serial() {
        // ۱۹۷۰-۰۱-۰۱ = سریال ۲۵۵۶۹
        let j = JalaliDate::from_excel_serial(25569.0);
        assert_eq!(j.to_gregorian(), (1970, 1, 1));
        let j2 = JalaliDate::from_gregorian(1970, 1, 1);
        assert!((j2.to_excel_serial() - 25569.0).abs() < 1e-9);
    }

    #[test]
    fn test_add_and_diff_days() {
        let a = JalaliDate::new(1405, 9, 23);
        let b = a.add_days(3);
        assert_eq!(b, JalaliDate::new(1405, 9, 26));
        assert_eq!(b.diff_days(&a), 3);
        // گذر از مرز ماه
        let c = JalaliDate::new(1405, 9, 30).add_days(1);
        assert_eq!(c, JalaliDate::new(1405, 10, 1));
    }

    #[test]
    fn test_weekday_anchor() {
        // ۱ فروردین ۱۴۰۵ = ۲۰۲۶-۰۳-۲۱ = شنبه ؛ ۲ فروردین = یکشنبه
        assert_eq!(JalaliDate::new(1405, 1, 1).weekday_name(), "شنبه");
        assert_eq!(JalaliDate::new(1405, 1, 2).weekday_name(), "یکشنبه");
        assert_eq!(JalaliDate::new(1405, 1, 7).weekday_name(), "جمعه");
        // ۱۴۰۴/۱۰/۱۹ = ۲۰۲۶-۰۱-۰۹ (جمعه) ؛ ۱۴۰۴/۱۰/۲۲ = ۲۰۲۶-۰۱-۱۲ (دوشنبه) ؛ ۱۴۰۳/۰۱/۰۱ = چهارشنبه
        assert_eq!(JalaliDate::new(1404, 10, 19).weekday_name(), "جمعه");
        assert_eq!(JalaliDate::new(1404, 10, 22).weekday_name(), "دوشنبه");
        assert_eq!(JalaliDate::new(1403, 1, 1).weekday_name(), "چهارشنبه");
        assert_eq!(JalaliDate::new(1403, 1, 2).weekday_name(), "پنجشنبه");
    }

    #[test]
    fn test_today_is_sane() {
        let t = today_jalali();
        assert!((1400..=1500).contains(&t.y));
    }
}

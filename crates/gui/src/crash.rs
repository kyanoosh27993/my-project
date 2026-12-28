//! ثبت و نمایش خطاها و کرش‌ها برای عیب‌یابی کاربر.
//!
//! هدف: هرگز خروجِ بی‌صدا نداشته باشیم. هر پانیک/خطای مهم:
//! ۱) در حافظه نگه داشته می‌شود، ۲) در فایل گزارش نوشته می‌شود،
//! ۳) روی stderr/logcat چاپ می‌شود، ۴) روی ویندوز با MessageBox نمایش داده می‌شود،
//! ۵) در اجرای بعدی برنامه، در بالای صفحه به کاربر نشان داده می‌شود تا بتواند
//!    گزارش را کپی و برای عیب‌یابی ارسال کند.

use std::fmt::Write as _;
use std::io::Read as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// نام فایل گزارش کرش/خطا
pub const CRASH_LOG_NAME: &str = "mghb-crash-log.txt";

/// حداکثر اندازهٔ فایل گزارش (بایت) — پس از آن فقط آخرین بخش حفظ می‌شود
const MAX_FILE_LOG: usize = 96 * 1024;
/// حداکثر تعداد رویدادهای نگه‌داشته‌شده در حافظه
const MAX_MEMORY_EVENTS: usize = 60;

static LOG_PATHS: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
static EVENTS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
static HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);
static IN_PANIC: AtomicBool = AtomicBool::new(false);

fn log_paths() -> &'static Mutex<Vec<PathBuf>> {
    LOG_PATHS.get_or_init(|| Mutex::new(Vec::new()))
}

fn events() -> &'static Mutex<Vec<String>> {
    EVENTS.get_or_init(|| Mutex::new(Vec::new()))
}

/// تنظیم مسیرهای فایل گزارش (قبل از نصب hook صدا زده می‌شود).
/// روی اندروید: مسیرهای internal/external خود اپ؛ روی دسکتاپ: پوشهٔ موقت سیستم.
pub fn set_log_paths(paths: Vec<PathBuf>) {
    if let Ok(mut p) = log_paths().lock() {
        *p = paths;
    }
}

/// افزودن مسیر فایل گزارش (بدون پاک‌کردن مسیرهای قبلی)
pub fn add_log_path(path: PathBuf) {
    if let Ok(mut p) = log_paths().lock() {
        p.push(path);
    }
}

// ---------------------------------------------------------------------------
// زمان (بدون وابستگی خارجی — تبدیل epoch به تاریخ میلادی)
// ---------------------------------------------------------------------------

/// الگوریتم هاوارد–آنتون باتلر: تبدیل روزهای از 1970-01-01 به (سال، ماه، روز)
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

// ---------------------------------------------------------------------------
// ثبت رویداد
// ---------------------------------------------------------------------------

/// ثبت یک رویداد خطا/هشدار مهم (بدون کرش) — در حافظه و فایل گزارش.
pub fn push(text: impl AsRef<str>) {
    let line = format!("[{}] {}\n", timestamp(), text.as_ref());
    // حافظه — اگر قفل گرفته نشد (مثلاً داخل پانیک) مهم نیست
    if let Ok(mut ev) = events().try_lock() {
        ev.push(line.trim().to_string());
        if ev.len() > MAX_MEMORY_EVENTS {
            let over = ev.len() - MAX_MEMORY_EVENTS;
            ev.drain(0..over);
        }
    }
    eprintln!("mghb-log: {}", text.as_ref()); // stderr → logcat روی اندروید
    append_to_files(&line);
}

/// نصب panic hook سراسری — هر پانیک ثبت و نمایش داده می‌شود.
/// باید خیلی ابتدای اجرا صدا زده شود (قبل از هر winit/eframe).
pub fn install_hook() {
    if HOOK_INSTALLED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::panic::set_hook(Box::new(|info| {
        // اگر خودِ روند گزارش‌دهی پانیک داد، حلقهٔ بی‌نهایت نشویم
        if IN_PANIC.swap(true, Ordering::SeqCst) {
            return;
        }
        let msg = payload_str(info.payload());
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<مکان نامشخص>".to_string());
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();

        let mut report = String::new();
        let _ = writeln!(report, "=== کرش برنامه (panic) — {} ===", timestamp());
        let _ = writeln!(report, "نسخهٔ برنامه: {}", env!("CARGO_PKG_VERSION"));
        let _ = writeln!(report, "سیستم: {}", std::env::consts::OS);
        let _ = writeln!(report, "پیام: {msg}");
        let _ = writeln!(report, "مکان: {loc}");
        let _ = writeln!(report, "--- backtrace ---\n{backtrace}");
        let _ = writeln!(report, "=== پایان گزارش کرش ===");

        // stderr (روی اندروید به logcat می‌رود)
        eprintln!("{report}");
        // فایل گزارش — بدون قفل‌گرفتن mutex های برنامه تا deadlock نشود
        append_to_files(&report);
        // حافظه (تا جایی که ممکن)
        if let Ok(mut ev) = events().try_lock() {
            for line in report.lines().take(8) {
                ev.push(line.to_string());
            }
        }
        // ویندوز: نمایش پنجرهٔ پیام تا کاربر حتماً خطا را ببیند
        #[cfg(target_os = "windows")]
        show_windows_dialog(&report);
    }));
}

fn payload_str(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "پانیک با نوع نامشخص".to_string()
    }
}

#[cfg(target_os = "windows")]
fn show_windows_dialog(report: &str) {
    // فقط بخش مهم + راهنما (MessageBox با متن خیلی بلند بد نیست ولی خلاصه بهتر)
    let tail: String = {
        let chars: Vec<char> = report.chars().collect();
        let start = chars.len().saturating_sub(1200);
        chars[start..].iter().collect()
    };
    let text = format!(
        "برنامه با خطا متوقف شد:\n\n{tail}\n\nگزارش کامل در فایل:\n{}",
        primary_path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| CRASH_LOG_NAME.to_string())
    );
    // rfd باید در thread اصلی باشد؛ اگر نبودیم، تلاش می‌کنیم و در خطا بی‌صدا رد می‌شویم
    let _ = std::thread::scope(|s| {
        s.spawn(|| {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("خطای برنامه — مغایرت‌گیری هوشمند بانکی")
                .set_description(text)
                .show();
        });
        // تا کاربر دکمه را نزند صبر می‌کنیم تا برنامه بسته نشود
        std::thread::sleep(std::time::Duration::from_secs(3));
    });
    // پس از اسکوپ، اگر کاربر هنوز نزده باشد، process هم در ادامه می‌میرد؛
    // برای اطمینان چند ثانیه بیشتر صبر می‌کنیم.
    std::thread::sleep(std::time::Duration::from_secs(2));
}

// ---------------------------------------------------------------------------
// فایل گزارش
// ---------------------------------------------------------------------------

fn append_to_files(text: &str) {
    let paths = match log_paths().try_lock() {
        Ok(p) => p.clone(),
        Err(_) => Vec::new(),
    };
    // اگر مسیری تنظیم نشده: روی دسکتاپ پوشهٔ موقت سیستم
    let fallback: Vec<PathBuf> = if paths.is_empty() {
        vec![std::env::temp_dir().join(CRASH_LOG_NAME)]
    } else {
        paths
    };
    for path in &fallback {
        append_file(path, text);
    }
}

fn append_file(path: &std::path::Path, text: &str) {
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(path));
    let mut file = match std::fs::OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(path)
    {
        Ok(f) => f,
        Err(_) => return,
    };
    // کنترل اندازه: اگر خیلی بزرگ شد فقط آخرین بخش را نگه دار
    if let Ok(size) = file.metadata().map(|m| m.len() as usize) {
        if size + text.len() > MAX_FILE_LOG {
            let keep = size.saturating_sub(MAX_FILE_LOG / 3);
            let mut buf = vec![0u8; size - keep];
            if file.read(&mut buf).is_ok() {
                let text_keep = String::from_utf8_lossy(&buf);
                let _ = std::fs::write(path, format!("… (بخش قدیمی حذف شد)\n{text_keep}"));
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(path) {
                    use std::io::Write as _;
                    let _ = f.write_all(text.as_bytes());
                }
                return;
            }
        }
    }
    use std::io::Write as _;
    let _ = file.write_all(text.as_bytes());
    let _ = file.flush();
}

/// نخستین مسیر فایل گزارش موجود (برای نمایش مسیر به کاربر)
pub fn primary_path() -> Option<PathBuf> {
    let paths = log_paths().lock().ok()?;
    paths.iter().find(|p| p.exists()).cloned()
}

/// خواندن آخرین گزارش خطا از فایل — برای نمایش در اجرای بعدی برنامه.
/// اگر کرش (panic) ثبت شده باشد آخرین کرش برمی‌گردد؛ وگرنه آخرین بخش لاگ خطاها.
pub fn load_previous() -> Option<String> {
    let paths = log_paths().lock().ok()?.clone();
    let fallback = vec![std::env::temp_dir().join(CRASH_LOG_NAME)];
    for path in paths.into_iter().chain(fallback) {
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        if content.trim().is_empty() {
            continue;
        }
        // آخرین کرش (panic) اگر وجود دارد — کامل
        let crash_parts: Vec<&str> = content.split("=== کرش برنامه").skip(1).collect();
        if let Some(last) = crash_parts.last() {
            let report = format!("=== کرش برنامه{last}").trim_end().to_string();
            if !report.is_empty() {
                return Some(report);
            }
        }
        // وگرنه آخرین بخش لاگ خطاهای عادی (حداکثر ۴KB آخر)
        let tail = if content.len() > 4096 {
            let cut = content.len() - 4096;
            // برش از ابتدای خط
            let cut = content[cut..]
                .find('\n')
                .map(|p| cut + p + 1)
                .unwrap_or(cut);
            &content[cut..]
        } else {
            &content[..]
        };
        let tail = tail.trim_end();
        if !tail.is_empty() {
            return Some(format!("— گزارش خطاهای ثبت‌شده —\n{tail}"));
        }
    }
    None
}

/// پاک‌کردن همهٔ فایل‌های گزارش
pub fn clear_files() {
    let paths = match log_paths().lock() {
        Ok(p) => p.clone(),
        Err(_) => Vec::new(),
    };
    let fallback = vec![std::env::temp_dir().join(CRASH_LOG_NAME)];
    for path in paths.into_iter().chain(fallback) {
        let _ = std::fs::remove_file(&path);
    }
}

/// متن گزارش رویدادهای این نشست (برای نمایش/کپی در صفحهٔ تنظیمات)
pub fn session_report() -> Option<String> {
    let ev = events().lock().ok()?;
    if ev.is_empty() {
        return None;
    }
    Some(ev.join("\n\n"))
}

// ---------------------------------------------------------------------------
// آزمون‌ها
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_formats_and_civil_works() {
        let ts = timestamp();
        assert_eq!(ts.len(), 19);
        assert!(ts.contains('-') && ts.contains(':'));
        // 1970-01-01 = روز 0
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        // 2024-01-01 = روز 19723 و 2024-02-29 (سال کبیسه) = روز 19782
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
    }

    #[test]
    fn push_and_session_report_roundtrip() {
        push("خطای آزمایشی شمارهٔ ۱");
        let rep = session_report().expect("session report must exist");
        assert!(rep.contains("خطای آزمایشی شمارهٔ ۱"));
    }

    #[test]
    fn file_roundtrip_and_load_previous() {
        let dir = std::env::temp_dir().join(format!(
            "mghb_crash_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or_default()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(CRASH_LOG_NAME);
        set_log_paths(vec![path.clone()]);
        append_file(
            &path,
            "=== کرش برنامه (panic) — تست ===\nپیام: آزمون\n=== پایان گزارش کرش ===\n",
        );
        let prev = load_previous().expect("previous crash must load");
        assert!(prev.contains("پیام: آزمون"));
        clear_files();
        assert!(!path.exists());
        set_log_paths(Vec::new());
    }
}

//! IME اندروید: متنِ صفحه‌کلید (commits، حذف، Enter) و ارتفاع صفحه‌کلید.
//!
//! جاوا در رشتهٔ UI خودش `nativeCommitText`/`nativeDeleteSurrounding` را صدا می‌زند؛
//! ما فقط در صفِ سراسری می‌گذاریم و egui در فریم بعدی می‌خواند (بدون قفل طولانی).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

/// رویداد ورودی متنی از IME
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeEvent {
    /// متن تازه (کاراکتر یا عبارت ترکیبی)
    Text(String),
    /// حذف n کاراکتر قبل از مکان‌نما (Backspace)
    Delete { before: i32, after: i32 },
    /// Enter
    Enter,
    /// کلید بازگشت (fallback جاوا: `onBackPressed`)
    Back,
}

static EVENTS: Mutex<Vec<ImeEvent>> = Mutex::new(Vec::new());
/// صفحه‌کلید روشن است؟ (برای هم‌زمان‌سازی state)
static VISIBLE: AtomicBool = AtomicBool::new(false);

/// از جاوا: متن commit شده (commitText/setComposingText/sendKeyEvent)
pub fn commit_text(text: String) {
    if text.is_empty() {
        return;
    }
    let mut ev: Vec<ImeEvent> = Vec::new();
    for ch in text.chars() {
        match ch {
            '\n' | '\r' => ev.push(ImeEvent::Enter),
            c => ev.push(ImeEvent::Text(c.to_string())),
        }
    }
    if let Ok(mut q) = EVENTS.lock() {
        q.append(&mut ev);
    }
}

/// از جاوا: Back به مسیر جاوا opened (onBackPressed) → همان منطق ناوبری Rust
pub fn back_pressed() {
    if let Ok(mut q) = EVENTS.lock() {
        q.push(ImeEvent::Back);
    }
}

/// از جاوا: deleteSurroundingText (Backspace = before 1)
pub fn delete_surrounding(before: i32, after: i32) {
    let (b, a) = (before.max(0), after.max(0));
    if b == 0 && a == 0 {
        return;
    }
    if let Ok(mut q) = EVENTS.lock() {
        for _ in 0..b {
            q.push(ImeEvent::Delete {
                before: 1,
                after: 0,
            });
        }
        for _ in 0..a {
            q.push(ImeEvent::Delete {
                before: 0,
                after: 1,
            });
        }
    }
}

/// insetهای پنجره (پیکسل): بالا = نوار وضعیت، پایین = صفحه‌کلید/ناوبری
static INSET_TOP: AtomicU32 = AtomicU32::new(0);
static INSET_BOTTOM: AtomicU32 = AtomicU32::new(0);

/// پاک‌کردن وضعیت (relaunch: android_main دوباره اجرا می‌شود)
pub fn reset() {
    if let Ok(mut q) = EVENTS.lock() {
        q.clear();
    }
    INSET_TOP.store(0, Ordering::Relaxed);
    INSET_BOTTOM.store(0, Ordering::Relaxed);
    VISIBLE.store(false, Ordering::Relaxed);
}

/// از جاوا: insetهای پنجره (پیکسل؛ نسبت به خود پنجره)
pub fn set_insets(top: f32, bottom: f32) {
    INSET_TOP.store(top.max(0.0).to_bits(), Ordering::Relaxed);
    INSET_BOTTOM.store(bottom.max(0.0).to_bits(), Ordering::Relaxed);
}

/// inset بالای پنجره (پیکسل؛ نوار وضعیت) — ۰ = بدون inset
pub fn top_inset() -> f32 {
    f32::from_bits(INSET_TOP.load(Ordering::Relaxed))
}

/// inset پایین پنجره (پیکسل؛ صفحه‌کلید + ناوبری) — ۰ = بدون inset
pub fn inset() -> f32 {
    f32::from_bits(INSET_BOTTOM.load(Ordering::Relaxed))
}

/// آیا صفحه‌کلید روشن است؟
pub fn is_visible() -> bool {
    VISIBLE.load(Ordering::Relaxed)
}

/// روشن/خاموش‌کردن (از egui وقتی فیلد متنی فوکوس می‌گیرد/دست از فوکوس می‌کشد)
pub fn set_visible(v: bool) {
    let prev = VISIBLE.swap(v, Ordering::Relaxed);
    if prev != v {
        if v {
            super::show_keyboard();
        } else {
            super::hide_keyboard();
        }
    }
}

/// برداشتن رویدادهای در انتظار (هر فریم)
pub fn take() -> Vec<ImeEvent> {
    EVENTS
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}

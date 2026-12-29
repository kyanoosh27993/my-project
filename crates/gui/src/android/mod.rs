//! لایهٔ اندروید: SAF (انتخاب/ایجاد سند)، IME فارسی، کلید بازگشت، ارتفاع صفحه‌کلید.
//!
//! معماری (اجماع کارشناسان، `reviews/platform.md` بند ۲):
//! - `MghbActivity extends NativeActivity` (جاوا → `classes.dex`) چون کالبک‌های NDK onActivityResult ندارند.
//! - JNI: پل جاوا→Rust برای نتیجهٔ SAF و متن IME؛ Rust→جاوا برای launch اکتیویتی و نمایش/پنهان‌کردن IME.
//! - خواندن/نوشتن سند روی رشتهٔ کاری (هرگز رشتهٔ UI جاوا)؛ تحویل به UI با `JobMsg` (کانال `Jobs`).
//! - همهٔ فراخوانی‌های JNI از داخل `attach_current_thread(|env| …)` (jni 0.22 بستن را داخل callback می‌دهد).
//! - رشته‌ها: `jni_str!`/`jni_sig!` (کدگذاری MUTF-8 زمان کامپایل) و `JNIString::new` برای متن پویا.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};

use jni::objects::{JObject, JString, JValue};
use jni::sys::jobject;
use jni::{Env, JavaVM};

use crate::app::JobMsg;
use mghb_core::scan::SourceKind;

pub mod ime;

/// کدهای درخواست — باید با `MghbActivity.REQ_*` یکی باشند
pub const REQ_OPEN: i32 = 7101;
pub const REQ_CREATE: i32 = 7102;

/// MIMEهای مجاز برای انتخاب فایل بانک/دفتر
pub const MIME_BANK: &[&str] = &[
    "text/csv",
    "text/plain",
    "application/pdf",
    "application/vnd.ms-excel",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
];
pub const MIME_LEDGER: &[&str] = &[
    "text/csv",
    "text/plain",
    "application/vnd.ms-excel",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
];

/// MIMEهای این نوع فایل
pub fn mimes_for(kind: SourceKind) -> &'static [&'static str] {
    if kind == SourceKind::Bank {
        MIME_BANK
    } else {
        MIME_LEDGER
    }
}

/// (MIME, نام پیشنهادی، پسوند) برای CREATE_DOCUMENT از برچسب نوع خروجی
pub fn doc_spec_for(label: &str) -> (&'static str, &'static str, &'static str) {
    match label {
        "xlsx" => (
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "خروجی.xlsx",
            "xlsx",
        ),
        "pdf" => ("application/pdf", "خروجی.pdf", "pdf"),
        "html" => ("text/html", "خروجی.html", "html"),
        "csv" => ("text/csv", "خروجی.csv", "csv"),
        _ => ("*/*", "خروجی", "bin"),
    }
}

// ---------------------------------------------------------------------------
// وضعیت سراسری
// ---------------------------------------------------------------------------

/// درخواستِ در انتظار (تا نتیجهٔ SAF برسد)
pub enum Pending {
    /// خواندن فایل برای اسکن
    Scan { kind: SourceKind },
    /// نوشتن بایت‌های خروجی در سند ایجادشده
    Write { bytes: Arc<Vec<u8>> },
}

static PENDING: Mutex<Vec<(i32, Pending)>> = Mutex::new(Vec::new());
static VM: OnceLock<JavaVM> = OnceLock::new();
/// مرجع سراسری Activity (unowned — مالک آن AndroidApp است تا پایان برنامه)
static ACTIVITY_PTR: Mutex<usize> = Mutex::new(0);
/// فرستادهٔ پیام به UI — در relaunch (android_main دوباره) جایگزین می‌شود
static TX: Mutex<Option<Sender<JobMsg>>> = Mutex::new(None);
/// AndroidApp (برای run_on_java_main_thread)
/// AndroidApp (برای run_on_java_main_thread) — در relaunch جایگزین می‌شود
static APP: Mutex<Option<android_activity::AndroidApp>> = Mutex::new(None);

fn app() -> Option<android_activity::AndroidApp> {
    APP.lock().ok().and_then(|g| g.clone())
}

/// فرستادهٔ پیام به UI (از App هنگام ساخت Jobs)
pub fn set_sender(tx: Sender<JobMsg>) {
    if let Ok(mut g) = TX.lock() {
        *g = Some(tx);
    }
}

fn send(msg: JobMsg) -> bool {
    let tx = TX.lock().ok().and_then(|g| g.clone());
    tx.map(|t| t.send(msg).is_ok()).unwrap_or(false)
}

/// راه‌اندازی: ثبت AndroidApp/JavaVM/Activity (از `android_main`، پیش از eframe)
///
/// SAFETY: `app.activity_as_ptr()` مرجع global متعلق به همین AndroidApp است
/// (unowned؛ تا پایان عمر AndroidApp معتبر است و آزاد نمی‌شود).
pub unsafe fn init(app: android_activity::AndroidApp) {
    // در relaunch (تغییر پیکربندی → destroy → create) android_main دوباره اجرا می‌شود؛
    // همهٔ وضعیت‌های سراسریِ اکتیویتیِ قبلی باید جایگزین/پاک شوند.
    if let Ok(mut g) = APP.lock() {
        *g = Some(app.clone());
    }
    let vm = JavaVM::from_raw(app.vm_as_ptr().cast());
    let _ = VM.set(vm);
    if let Ok(mut p) = ACTIVITY_PTR.lock() {
        *p = app.activity_as_ptr() as usize;
    }
    if let Ok(mut p) = PENDING.lock() {
        p.clear();
    }
    DESTROYED.store(false, Ordering::Relaxed);
    ime::reset();
}

/// اجرای بستن با `&mut Env` در رشتهٔ فعلی (attach در صورت نیاز)
pub fn with_env<T>(f: impl FnOnce(&mut Env) -> T) -> Option<T> {
    let vm = VM.get()?;
    vm.attach_current_thread(|env| Ok::<T, jni::errors::Error>(f(env)))
        .ok()
}

/// اجرای بستن در رشتهٔ جاوای اصلی (اکتیویتی فقط آنجا قابل استفاده است)
pub fn on_java_main<F: FnOnce(&mut Env) + Send + 'static>(f: F) {
    let Some(app) = app() else {
        return;
    };
    let Some(vm) = VM.get() else {
        return;
    };
    let vm = vm.clone();
    app.run_on_java_main_thread(Box::new(move || {
        let _ = vm.attach_current_thread(|env| Ok::<(), jni::errors::Error>(f(env)));
    }));
}

/// مرجع Activity (مرجع global متعلق به AndroidApp؛ تا پایان برنامه معتبر)
pub fn activity<'local>(env: &Env<'local>) -> Option<JObject<'local>> {
    let raw = *ACTIVITY_PTR.lock().ok()?;
    if raw == 0 {
        return None;
    }
    // SAFETY: مرجع global است و AndroidApp آن را تا پایان برنامه زنده نگه می‌دارد
    Some(unsafe { JObject::from_raw(env, raw as jobject) })
}

// ---------------------------------------------------------------------------
// SAF: بازکردن سند برای اسکن / ایجاد سند برای نوشتن
// ---------------------------------------------------------------------------

/// درخواست انتخاب فایل برای اسکن — نتیجه به‌صورت `JobMsg::Scanned` به UI می‌رسد
pub fn open_for_scan(kind: SourceKind) {
    PENDING
        .lock()
        .map(|mut p| p.push((REQ_OPEN, Pending::Scan { kind })))
        .ok();
    let mimes = mimes_for(kind);
    on_java_main(move |env| {
        let Some(act) = activity(env) else { return };
        let Ok(string_class) = env.find_class(jni::jni_str!("java/lang/String")) else {
            return;
        };
        let Ok(arr) = env.new_object_array(mimes.len() as i32, string_class, JObject::null())
        else {
            return;
        };
        for (i, m) in mimes.iter().enumerate() {
            let Ok(s) = env.new_string(m) else { continue };
            let _ = arr.set_element(env, i, s);
        }
        let _ = env.call_method(
            act,
            jni::jni_str!("openDocument"),
            jni::jni_sig!("([Ljava/lang/String;)V"),
            &[JValue::Object(&arr)],
        );
    });
}

/// درخواست ایجاد سند برای نوشتن خروجی — نتیجه با `JobMsg::Exported` به UI می‌رسد
pub fn create_for_write(label: &str, bytes: Vec<u8>) {
    let (mime, default_name, _ext) = doc_spec_for(label);
    PENDING
        .lock()
        .map(|mut p| {
            p.push((
                REQ_CREATE,
                Pending::Write {
                    bytes: Arc::new(bytes),
                },
            ))
        })
        .ok();
    on_java_main(move |env| {
        let Some(act) = activity(env) else { return };
        let Ok(m) = env.new_string(mime) else { return };
        let Ok(n) = env.new_string(default_name) else {
            return;
        };
        let _ = env.call_method(
            act,
            jni::jni_str!("createDocument"),
            jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(&m), JValue::Object(&n)],
        );
    });
}

/// نتیجهٔ SAF: از جاوا (`nativeOnResult`) — خواندن/نوشتن روی رشتهٔ کاری
///
/// `res != -1` (RESULT_OK) یا `uri == None` یعنی کاربر لغو کرد.
pub fn on_result(req: i32, res: i32, uri: Option<String>) {
    // درخواستِ مطابق را بردار (LIFO)
    let entry = PENDING.lock().ok().and_then(|mut p| {
        let pos = p.iter().rposition(|(r, _)| *r == req)?;
        Some(p.remove(pos))
    });
    let Some((_, pending)) = entry else {
        return;
    };
    if res != -1 || uri.is_none() {
        if let Pending::Write { .. } = pending {
            let _ = send(JobMsg::Exported {
                path: std::path::PathBuf::from("سند"),
                result: Err("ایجاد سند لغو شد.".into()),
            });
        }
        return;
    }
    let uri = uri.unwrap_or_default();
    match pending {
        Pending::Scan { kind } => spawn_read(kind, uri),
        Pending::Write { bytes } => spawn_write(uri, bytes),
    }
}

/// خواندن سند در رشتهٔ کاری و ارسال نتیجه به UI برای اسکن
fn spawn_read(kind: SourceKind, uri: String) {
    std::thread::spawn(move || {
        let out = with_env(|env| read_uri(env, &uri));
        let msg = match out.flatten() {
            Some((name, bytes)) if !bytes.is_empty() => JobMsg::Scanned {
                kind,
                name: name.clone(),
                result: mghb_core::scan::scan_bytes(kind, &bytes, &name).map_err(|e| e.to_string()),
            },
            Some(_) => JobMsg::Scanned {
                kind,
                name: String::new(),
                result: Err("فایل خالی است.".into()),
            },
            None => JobMsg::Scanned {
                kind,
                name: String::new(),
                result: Err("خواندن سند ممکن نشد.".into()),
            },
        };
        let _ = send(msg);
    });
}

/// نوشتن بایت‌ها در سند ایجادشده (رشتهٔ کاری)
fn spawn_write(uri: String, bytes: Arc<Vec<u8>>) {
    std::thread::spawn(move || {
        let out = with_env(|env| write_uri(env, &uri, &bytes));
        let result = match out {
            Some(true) => Ok(bytes.len()),
            Some(false) => Err("نوشتن سند ممکن نشد.".into()),
            None => Err("اتصال به JVM ممکن نشد.".into()),
        };
        let _ = send(JobMsg::Exported {
            path: std::path::PathBuf::from(uri),
            result,
        });
    });
}

/// ساخت Uri از رشته
fn parse_uri<'local>(env: &mut Env<'local>, uri: &str) -> Option<JObject<'local>> {
    let s = env.new_string(uri).ok()?;
    let class = env.find_class(jni::jni_str!("android/net/Uri")).ok()?;
    let obj = env
        .call_static_method(
            class,
            jni::jni_str!("parse"),
            jni::jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
            &[JValue::Object(&s)],
        )
        .ok()?
        .l()
        .ok()?;
    Some(obj)
}

/// نام نمایشی سند (OpenableColumns.DISPLAY_NAME) — برای عنوان فایل در برنامه
fn display_name(env: &mut Env, resolver: &JObject, uri: &JObject) -> Option<String> {
    let cursor = env
        .call_method(
            resolver,
            jni::jni_str!("query"),
            jni::jni_sig!("(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"),
            &[JValue::Object(uri), JValue::Object(&JObject::null()), JValue::Object(&JObject::null()), JValue::Object(&JObject::null()), JValue::Object(&JObject::null())],
        )
        .ok()?
        .l()
        .ok()?;
    let mut name = None;
    if env
        .call_method(
            &cursor,
            jni::jni_str!("moveToFirst"),
            jni::jni_sig!("()Z"),
            &[],
        )
        .ok()?
        .z()
        .unwrap_or(false)
    {
        let col_name = env.new_string("_display_name").ok()?;
        let col = env
            .call_method(
                &cursor,
                jni::jni_str!("getColumnIndex"),
                jni::jni_sig!("(Ljava/lang/String;)I"),
                &[JValue::Object(&col_name)],
            )
            .ok()?
            .i()
            .unwrap_or(-1);
        if col >= 0 {
            let js = env
                .call_method(
                    &cursor,
                    jni::jni_str!("getString"),
                    jni::jni_sig!("(I)Ljava/lang/String;"),
                    &[JValue::Int(col)],
                )
                .ok()?
                .l()
                .ok()?;
            let s = JString::cast_local(env, js).ok()?.to_string();
            name = Some(s);
        }
    }
    let _ = env.call_method(&cursor, jni::jni_str!("close"), jni::jni_sig!("()V"), &[]);
    name
}

/// خواندن کامل یک URI با ContentResolver (روی رشتهٔ کاری): (نام، بایت‌ها)
pub fn read_uri(env: &mut Env, uri: &str) -> Option<(String, Vec<u8>)> {
    let uri_obj = parse_uri(env, uri)?;
    let act = activity(env)?;
    let resolver = env
        .call_method(
            &act,
            jni::jni_str!("getContentResolver"),
            jni::jni_sig!("()Landroid/content/ContentResolver;"),
            &[],
        )
        .ok()?
        .l()
        .ok()?;
    let name = display_name(env, &resolver, &uri_obj)
        .or_else(|| uri.rsplit('/').next().map(|s| s.to_string()));
    let input = env
        .call_method(
            &resolver,
            jni::jni_str!("openInputStream"),
            jni::jni_sig!("(Landroid/net/Uri;)Ljava/io/InputStream;"),
            &[JValue::Object(&uri_obj)],
        )
        .ok()?
        .l()
        .ok()?;
    let buf = env.new_byte_array(64 * 1024).ok()?;
    let mut data: Vec<u8> = Vec::new();
    loop {
        let n = env
            .call_method(
                &input,
                jni::jni_str!("read"),
                jni::jni_sig!("([B)I"),
                &[JValue::Object(&buf)],
            )
            .ok()?
            .i()
            .ok()?;
        if n <= 0 {
            break;
        }
        // فقط n بایت اول آرایه معتبر است → کپی منطقه‌ای (i8 → u8 بدون تغییر بیت)
        let mut chunk = vec![0i8; n as usize];
        buf.get_region(env, 0, &mut chunk).ok()?;
        let u: Vec<u8> = chunk.into_iter().map(|b| b as u8).collect();
        data.extend_from_slice(&u);
    }
    let _ = env.call_method(&input, jni::jni_str!("close"), jni::jni_sig!("()V"), &[]);
    Some((name?, data))
}

/// نوشتن بایت‌ها در سند (openOutputStream) — روی رشتهٔ کاری
pub fn write_uri(env: &mut Env, uri: &str, bytes: &[u8]) -> bool {
    let Some(uri_obj) = parse_uri(env, uri) else {
        return false;
    };
    let Some(act) = activity(env) else {
        return false;
    };
    let Ok(resolver) = env
        .call_method(
            &act,
            jni::jni_str!("getContentResolver"),
            jni::jni_sig!("()Landroid/content/ContentResolver;"),
            &[],
        )
        .and_then(|v| v.l())
    else {
        return false;
    };
    let Ok(output) = env
        .call_method(
            &resolver,
            jni::jni_str!("openOutputStream"),
            jni::jni_sig!("(Landroid/net/Uri;)Ljava/io/OutputStream;"),
            &[JValue::Object(&uri_obj)],
        )
        .and_then(|v| v.l())
    else {
        return false;
    };
    // در بخش‌های ۶۴KB (هر بخش یک آرایهٔ جاوا)
    for chunk in bytes.chunks(64 * 1024) {
        let Ok(arr) = env.byte_array_from_slice(chunk) else {
            return false;
        };
        if env
            .call_method(
                &output,
                jni::jni_str!("write"),
                jni::jni_sig!("([BII)V"),
                &[
                    JValue::Object(&arr),
                    JValue::Int(0),
                    JValue::Int(chunk.len() as i32),
                ],
            )
            .is_err()
        {
            let _ = env.call_method(&output, jni::jni_str!("close"), jni::jni_sig!("()V"), &[]);
            return false;
        }
    }
    let _ = env.call_method(&output, jni::jni_str!("flush"), jni::jni_sig!("()V"), &[]);
    env.call_method(&output, jni::jni_str!("close"), jni::jni_sig!("()V"), &[])
        .is_ok()
}

// ---------------------------------------------------------------------------
// JNI: جاوا → Rust (صدا زده می‌شود از MghbActivity) — jni_mangle! نام استاندارد می‌سازد:
//   native_on_result → Java_ir_kyanoosh_mghb_nativeOnResult
// ---------------------------------------------------------------------------

/// نتیجهٔ SAF: از `MghbActivity.onActivityResult`
#[jni::jni_mangle("ir.kyanoosh.mghb.MghbActivity")]
pub extern "system" fn native_on_result<'local>(
    _env: jni::EnvUnowned<'local>,
    _class: JObject<'local>,
    req: i32,
    res: i32,
    uri: JString<'local>,
) {
    let uri_s: Option<String> = if uri.is_null() {
        None
    } else {
        Some(uri.to_string())
    };
    on_result(req, res, uri_s);
}

/// متنِ IME (commitText/setComposingText/KeyEvent)
#[jni::jni_mangle("ir.kyanoosh.mghb.MghbActivity")]
pub extern "system" fn native_commit_text<'local>(
    _env: jni::EnvUnowned<'local>,
    _class: JObject<'local>,
    text: JString<'local>,
) {
    ime::commit_text(text.to_string());
}

/// Backspace/Delete از IME
#[jni::jni_mangle("ir.kyanoosh.mghb.MghbActivity")]
pub extern "system" fn native_delete_surrounding<'local>(
    _env: jni::EnvUnowned<'local>,
    _class: JObject<'local>,
    before: i32,
    after: i32,
) {
    ime::delete_surrounding(before, after);
}

/// insetهای پنجره (پیکسل): بالا = نوار وضعیت، پایین = صفحه‌کلید/ناوبری — برای جابه‌جایی محتوا
#[jni::jni_mangle("ir.kyanoosh.mghb.MghbActivity")]
pub extern "system" fn native_insets<'local>(
    _env: jni::EnvUnowned<'local>,
    _class: JObject<'local>,
    top: i32,
    bottom: i32,
) {
    ime::set_insets(top.max(0) as f32, bottom.max(0) as f32);
    // بیدارکردن حلقهٔ رندر تا فریم با inset تازه کشیده شود (بدون رویداد ورودی، فریم تازه نمی‌آید)
    send(JobMsg::Wake);
}

/// اکتیویتی در حال destroy است (از `MghbActivity.onDestroy`، پیش از super) → حلقهٔ رندر
/// باید با `ViewportCommand::Close` تمام شود تا رشتهٔ native بایستد؛ glue اندروید رشتهٔ UI
/// را تا آن لحظه بلاک می‌کند (وگرنه ANR).
static DESTROYED: AtomicBool = AtomicBool::new(false);

pub fn destroyed() -> bool {
    DESTROYED.load(Ordering::Relaxed)
}

#[jni::jni_mangle("ir.kyanoosh.mghb.MghbActivity")]
pub extern "system" fn native_destroyed<'local>(
    _env: jni::EnvUnowned<'local>,
    _class: JObject<'local>,
) {
    crate::crash::push("onDestroy → بستن حلقهٔ رندر");
    DESTROYED.store(true, Ordering::Relaxed);
    send(JobMsg::Wake);
}

/// Back از مسیر جاوا (fallback) → منطق ناوبری Rust
#[jni::jni_mangle("ir.kyanoosh.mghb.MghbActivity")]
pub extern "system" fn native_back_pressed<'local>(
    _env: jni::EnvUnowned<'local>,
    _class: JObject<'local>,
) {
    ime::back_pressed();
    send(JobMsg::Wake);
}

/// نمایش صفحه‌کلید (وقتی کاربر روی فیلد متن می‌زند)
pub fn show_keyboard() {
    on_java_main(|env| {
        if let Some(act) = activity(env) {
            let _ = env.call_method(
                act,
                jni::jni_str!("showKeyboard"),
                jni::jni_sig!("()V"),
                &[],
            );
        }
    });
}

/// پنهان‌کردن صفحه‌کلید
pub fn hide_keyboard() {
    on_java_main(|env| {
        if let Some(act) = activity(env) {
            let _ = env.call_method(
                act,
                jni::jni_str!("hideKeyboard"),
                jni::jni_sig!("()V"),
                &[],
            );
        }
    });
}

/// پوشهٔ کش نوشتنی (فایل‌های موقت): `/tmp` روی اندروید وجود ندارد؛
/// از مسیر دادهٔ اپ استفاده می‌کنیم و فقط در بدترین حالت به temp_dir برمی‌گردیم.
pub fn cache_dir() -> std::path::PathBuf {
    use std::sync::OnceLock;
    static DIR: OnceLock<std::path::PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let candidates: Vec<std::path::PathBuf> = app()
            .and_then(|app| app.internal_data_path())
            .into_iter()
            .chain(app().and_then(|app| app.external_data_path()).into_iter())
            .map(|p| p.join("cache"))
            .collect();
        for c in &candidates {
            if std::fs::create_dir_all(c).is_ok() {
                // مطمئن شویم واقعاً نوشتنی است
                let probe = c.join(".probe");
                if std::fs::write(&probe, b"").is_ok() {
                    let _ = std::fs::remove_file(&probe);
                    return c.clone();
                }
            }
        }
        std::env::temp_dir()
    })
    .clone()
}

/// نمایش پیام خطای راه‌اندازی روی گوشی (AlertDialog راست‌به‌چپ) — هیچ شکست بی‌صدی نمی‌خواهیم.
/// اگر اکتیویتی در دسترس نبود، پیام در لاگ/فایل گزارش می‌ماند.
pub fn show_error(msg: &str) {
    // اجرا روی رشتهٔ اصلی جاوا: android_main روی رشتهٔ NativeActivity است نه UI
    let msg = msg.to_string();
    on_java_main(move |env| {
        if let Some(act) = activity(env) {
            let text = match env.new_string(msg) {
                Ok(s) => s,
                Err(_) => return,
            };
            let _ = env.call_method(
                act,
                jni::jni_str!("showError"),
                jni::jni_sig!("(Ljava/lang/String;)V"),
                &[JValue::Object(&text)],
            );
        }
    });
}

/// بستن برنامه (کلید بازگشت در صفحهٔ خانه)
pub fn finish_app() {
    on_java_main(|env| {
        if let Some(act) = activity(env) {
            let _ = env.call_method(act, jni::jni_str!("finishApp"), jni::jni_sig!("()V"), &[]);
        }
    });
}

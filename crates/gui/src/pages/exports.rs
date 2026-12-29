//! صفحهٔ «خروجی‌ها»: Excel کامل، Excel/PDF از هر فایل اسکن‌شده (با جمع‌ها)، CSV، HTML، PDF گزارش؛
//! ذخیره/بازکردن پروژه. همهٔ خروجی‌ها در رشتهٔ کاری ساخته می‌شوند (بدون انجماد UI).

use std::path::PathBuf;

use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::app::{App, ToastKind};
use crate::icons::Icon;
use crate::shell::Breakpoint;
use crate::widgets as w;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ExportPaths {
    pub xlsx: String,
    pub csv_dir: String,
    pub html: String,
    pub pdf: String,
}

/// گفت‌وگوی ذخیرهٔ پروژه
pub fn save_project_dialog(app: &mut App, ctx: &egui::Context) {
    let dir = app.settings.last_dir.clone();
    let name = format!("{}.json", app.project.name.replace(' ', "_"));
    let Some(p) = crate::pages::files::pick_save(&dir, &name, &[("پروژه", &["json"])]) else {
        if cfg!(target_os = "android") {
            crate::pages::files::unavailable(app);
        }
        return;
    };
    crate::pages::files::remember_dir(app, ctx, &p);
    app.save_project(p, ctx);
}

/// گفت‌وگوی بازکردن پروژه
pub fn open_project_dialog(app: &mut App, ctx: &egui::Context) {
    let dir = app.settings.last_dir.clone();
    let Some(p) = crate::pages::files::pick_file(&dir, &[("پروژه", &["json"])]) else {
        if cfg!(target_os = "android") {
            crate::pages::files::unavailable(app);
        }
        return;
    };
    crate::pages::files::remember_dir(app, ctx, &p);
    app.project_path = Some(p.clone());
    app.load_project(p, ctx);
}

/// اجرای یک خروجی در رشتهٔ کاری
#[cfg_attr(target_os = "android", allow(dead_code))]
fn run_export(app: &mut App, ctx: &egui::Context, kind: Kind, path: PathBuf) {
    let label = format!("خروجی {}", path.display());
    let job: Box<dyn FnOnce() -> Result<usize, String> + Send> = match kind {
        Kind::Xlsx => {
            let p = app.project.clone();
            let path2 = path.clone();
            Box::new(move || {
                mghb_core::export::export_xlsx(&path2, &p)
                    .map(|_| p.bank_txns.len() + p.ledger_entries.len())
            })
        }
        Kind::Html => {
            let p = app.project.clone();
            let path2 = path.clone();
            Box::new(move || mghb_core::export::write_html(&path2, &p).map(|_| 1))
        }
        Kind::Pdf => {
            let p = app.project.clone();
            let path2 = path.clone();
            Box::new(move || mghb_core::pdf::write_pdf(&path2, &p).map(|_| 1))
        }
        Kind::Csv => {
            let p = app.project.clone();
            let path2 = path.clone();
            Box::new(move || mghb_core::export::export_csv_all(&path2, &p).map(|v| v.len()))
        }
        Kind::ScanXlsx(i) => {
            let Some(f) = app.project.scanned.get(i).cloned() else {
                return;
            };
            let path2 = path.clone();
            Box::new(move || {
                mghb_core::scan_export::export_scanned_xlsx(&path2, &f).map(|_| f.rows.len())
            })
        }
        Kind::ScanPdf(i) => {
            let Some(f) = app.project.scanned.get(i).cloned() else {
                return;
            };
            let path2 = path.clone();
            Box::new(move || {
                mghb_core::scan_export::export_scanned_pdf(&path2, &f).map(|_| f.rows.len())
            })
        }
    };
    app.spawn_job(ctx, label, move || crate::app::JobMsg::Exported {
        path,
        result: job(),
    });
}

fn exts_for(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Xlsx | Kind::ScanXlsx(_) => &["xlsx"],
        Kind::Html => &["html"],
        Kind::Pdf | Kind::ScanPdf(_) => &["pdf"],
        Kind::Csv => &[],
    }
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Xlsx,
    Csv,
    Html,
    Pdf,
    ScanXlsx(usize),
    ScanPdf(usize),
}

pub fn show(app: &mut App, ui: &mut egui::Ui, bp: Breakpoint, _t: crate::theme::Tokens) {
    let ctx = ui.ctx().clone();
    crate::pages::page_header(
        app,
        ui,
        "خروجی‌ها",
        "Excel، PDF، HTML و CSV — با جمع‌ها؛ ذخیره و بازکردن پروژه",
        |app, ui| {
            if w::button(ui, "ذخیره پروژه", Some(Icon::Save), w::Btn::Primary).clicked() {
                save_project_dialog(app, &ctx);
            }
            if w::button(ui, "بازکردن پروژه", Some(Icon::Folder), w::Btn::Secondary).clicked()
            {
                open_project_dialog(app, &ctx);
            }
        },
    );
    if app.project.result.is_none() {
        w::row(ui, 30.0, |ui| {
            w::status(
                ui,
                "هنوز مغایرت‌گیری اجرا نشده؛ خروجی‌های گزارش فقط داده خام را دارند.",
                crate::theme::Tone::Fix,
            );
        });
    }
    let phone = bp == Breakpoint::Phone;
    let width = ui.available_width();
    let card_w = if phone { width } else { (width - 12.0) / 2.0 };
    let mut actions: Vec<(Kind, String)> = Vec::new();
    let mut paths = app.exports_paths.clone();
    let cards: Vec<(crate::icons::Icon, &str, &str, Kind, &str, &mut String)> = vec![
        (
            crate::icons::Icon::Sheet,
            "Excel کامل (xlsx)",
            "همهٔ تراکنش‌ها، تطبیق‌ها، مغایرت‌ها و سندهای پیشنهادی",
            Kind::Xlsx,
            "خروجی-مغایرت‌گیری.xlsx",
            &mut paths.xlsx,
        ),
        (
            crate::icons::Icon::Csv,
            "فایل‌های CSV",
            "هر بخش در یک فایل جدا (پوشهٔ مقصد)",
            Kind::Csv,
            "",
            &mut paths.csv_dir,
        ),
        (
            crate::icons::Icon::Doc,
            "گزارش HTML",
            "گزارش کامل قابل باز شدن در مرورگر",
            Kind::Html,
            "گزارش-مغایرت‌گیری.html",
            &mut paths.html,
        ),
        (
            crate::icons::Icon::Pdf,
            "گزارش PDF",
            "گزارش فارسی راست‌به‌چپ با شواهد هر تطبیق",
            Kind::Pdf,
            "گزارش-مغایرت‌گیری.pdf",
            &mut paths.pdf,
        ),
    ];
    let per_row = if phone { 1 } else { 2 };
    let mut cards = cards;
    for chunk in cards.chunks_mut(per_row) {
        w::row(ui, 150.0, |ui| {
            for (icon, title, desc, kind, default, path) in chunk.iter_mut() {
                export_card(
                    app,
                    ui,
                    card_w,
                    150.0,
                    *icon,
                    title,
                    desc,
                    path,
                    default,
                    *kind,
                    &mut actions,
                );
                ui.add_space(4.0);
            }
        });
    }
    app.exports_paths = paths;
    // --- فایل‌های اسکن‌شده
    w::section_title(ui, "خروجی از فایل‌های اسکن‌شده");
    w::label_weak(
        ui,
        "هر فایل جداگانه: داده با ستون وضعیت، برگهٔ پرچم‌ها و برگهٔ جمع‌ها (اصلاحات اعمال شده‌اند).",
    );
    ui.add_space(4.0);
    let files: Vec<(String, usize)> = app
        .project
        .scanned
        .iter()
        .map(|f| (f.file_name.clone(), f.rows.len()))
        .collect();
    if files.is_empty() {
        w::label_weak(ui, "فایلی اسکن نشده است.");
    }
    let mut pending: Vec<(Kind, String)> = Vec::new();
    for (i, (name, rows)) in files.iter().enumerate() {
        let base = name
            .trim_end_matches(".csv")
            .trim_end_matches(".xlsx")
            .trim_end_matches(".pdf")
            .trim_end_matches(".txt")
            .to_string();
        let mut x = format!("اسکن-{base}.xlsx");
        let mut p = format!("اسکن-{base}.pdf");
        let mut review = false;
        w::card(
            ui,
            width,
            104.0,
            Some(&format!("{name} — {rows} ردیف")),
            None,
            |ui| {
                w::row(ui, 48.0, |ui| {
                    if w::button(ui, "Excel این فایل", Some(Icon::Sheet), w::Btn::Secondary)
                        .clicked()
                    {
                        pending.push((Kind::ScanXlsx(i), x.clone()));
                    }
                    if w::button(ui, "PDF این فایل", Some(Icon::Pdf), w::Btn::Secondary).clicked()
                    {
                        pending.push((Kind::ScanPdf(i), p.clone()));
                    }
                    if w::icon_button_kind(ui, Icon::Review, w::Btn::Ghost, "بازبینی این فایل")
                        .clicked()
                    {
                        review = true;
                    }
                });
            },
        );
        let _ = (&mut x, &mut p);
        if review {
            app.review.selected = Some(i);
            app.review.table.selected = None;
            app.page = crate::app::Page::Review;
        }
    }
    // --- اجرا: مسیر خالی → گفت‌وگو
    for (kind, path) in actions.into_iter().chain(pending) {
        // اندروید: خروجی به فایل موقت در حافظهٔ اپ → SAF (CREATE_DOCUMENT) → نوشتن در سند
        #[cfg(target_os = "android")]
        {
            let _ = (&dir_placeholder(), &path);
            if let Some(bytes) = export_to_bytes(&app.project, &app.project.scanned, kind) {
                crate::android::create_for_write(kind_label(kind), bytes);
                app.push_toast("انتخاب محل ذخیره…", ToastKind::Info);
            } else {
                app.push_toast("ساخت خروجی ممکن نشد.", ToastKind::Error);
            }
            continue;
        }
        #[cfg(not(target_os = "android"))]
        {
            let dir = app.settings.last_dir.clone();
            let picked = if path.trim().is_empty() {
                match kind {
                    Kind::Csv => crate::pages::files::pick_folder(&dir),
                    Kind::Xlsx => crate::pages::files::pick_save(
                        &dir,
                        "خروجی-مغایرت‌گیری.xlsx",
                        &[("Excel", &["xlsx"])],
                    ),
                    Kind::Html => crate::pages::files::pick_save(
                        &dir,
                        "گزارش-مغایرت‌گیری.html",
                        &[("HTML", &["html"])],
                    ),
                    Kind::Pdf => crate::pages::files::pick_save(
                        &dir,
                        "گزارش-مغایرت‌گیری.pdf",
                        &[("PDF", &["pdf"])],
                    ),
                    Kind::ScanXlsx(_) => {
                        crate::pages::files::pick_save(&dir, &path, &[("Excel", &["xlsx"])])
                    }
                    Kind::ScanPdf(_) => {
                        crate::pages::files::pick_save(&dir, &path, &[("PDF", &["pdf"])])
                    }
                }
            } else {
                Some(PathBuf::from(path.trim()))
            };
            let Some(p) = picked else {
                if cfg!(target_os = "android") {
                    crate::pages::files::unavailable(app);
                }
                continue;
            };
            crate::pages::files::remember_dir(app, &ctx, &p);
            run_export(app, &ctx, kind, p);
            app.push_toast("ساخت خروجی آغاز شد.", ToastKind::Info);
        }
    }
}

/// برچسب نوع خروجی (برای نام/MIME در SAF)
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn kind_label(k: Kind) -> &'static str {
    match k {
        Kind::Xlsx | Kind::ScanXlsx(_) => "xlsx",
        Kind::Html => "html",
        Kind::Pdf | Kind::ScanPdf(_) => "pdf",
        Kind::Csv => "csv",
    }
}

#[cfg(target_os = "android")]
fn dir_placeholder() -> &'static str {
    ""
}

/// ساخت خروجی در حافظه (اندروید): همان موتورهای مسیرمحور روی فایل موقت
#[cfg(target_os = "android")]
fn export_to_bytes(
    project: &mghb_core::project::Project,
    scanned: &[mghb_core::scan::ScannedFile],
    kind: Kind,
) -> Option<Vec<u8>> {
    use std::io::Write as _;
    // `/tmp` روی اندروید نیست → پوشهٔ کشِ دادهٔ اپ (نوشتنی در همهٔ APIها)
    let tmp = crate::android::cache_dir().join(format!(
        "mghb-export-{}.{}",
        std::process::id(),
        kind_label(kind)
    ));
    let path = tmp.clone();
    let ok = match kind {
        Kind::Xlsx => mghb_core::export::export_xlsx(&path, project).is_ok(),
        Kind::Html => mghb_core::export::write_html(&path, project).is_ok(),
        Kind::Pdf => mghb_core::pdf::write_pdf(&path, project).is_ok(),
        Kind::Csv => {
            // در اندروید یک CSV ترکیبی (تطبیق‌ها + بانک + دفتر در یک فایل) به‌جای پوشه
            let mut out = std::fs::File::create(&path).ok()?;
            let _ = writeln!(
                out,
                "نوع,تاریخ بانک,شرح بانک,مبلغ بانک,تاریخ دفتر,شرح دفتر,مبلغ دفتر,اطمینان"
            );
            if let Some(res) = &project.result {
                for m in &res.matches {
                    let b = m.bank_ids.first().and_then(|i| project.bank_txns.get(*i));
                    let l = m
                        .ledger_ids
                        .first()
                        .and_then(|i| project.ledger_entries.get(*i));
                    let _ = writeln!(
                        out,
                        "{},{},{},{},{},{},{},{}",
                        m.kind.label_fa(),
                        b.map(|x| x.date.to_string()).unwrap_or_default(),
                        csv_escape(b.map(|x| x.desc.as_str()).unwrap_or_default()),
                        m.amount_bank,
                        l.map(|x| x.date.to_string()).unwrap_or_default(),
                        csv_escape(l.map(|x| x.desc.as_str()).unwrap_or_default()),
                        m.amount_ledger,
                        m.confidence
                    );
                }
            }
            out.flush().is_ok()
        }
        Kind::ScanXlsx(i) => scanned
            .get(i)
            .map(|f| mghb_core::scan_export::export_scanned_xlsx(&path, f).is_ok())
            .unwrap_or(false),
        Kind::ScanPdf(i) => scanned
            .get(i)
            .map(|f| mghb_core::scan_export::export_scanned_pdf(&path, f).is_ok())
            .unwrap_or(false),
    };
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return None;
    }
    let bytes = std::fs::read(&tmp).ok();
    let _ = std::fs::remove_file(&tmp);
    bytes
}

#[cfg(target_os = "android")]
fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// کارت خروجی: عنوان + مسیر (قابل ویرایش) + انتخاب مسیر + ساخت
#[allow(clippy::too_many_arguments)]
fn export_card(
    app: &mut App,
    ui: &mut egui::Ui,
    width: f32,
    height: f32,
    icon: crate::icons::Icon,
    title: &str,
    desc: &str,
    path: &mut String,
    default_name: &str,
    kind: Kind,
    actions: &mut Vec<(Kind, String)>,
) {
    let ctx = ui.ctx().clone();
    let t = w::tokens(&ctx);
    let mut go = false;
    w::card(ui, width, height, Some(title), None, |ui| {
        let inner_w = ui.available_width();
        // ردیف توضیح: آیکن + متن (مستطیل صریح)
        w::row(ui, 30.0, |ui| {
            let mr = ui.max_rect();
            // آیکن در لبهٔ راست ردیف؛ متن توضیح در مستطیل صریح کنار آن
            let ir = egui::Rect::from_center_size(
                egui::pos2(mr.right() - 9.0, mr.center().y),
                egui::vec2(18.0, 18.0),
            );
            Icon::paint(icon, ui.painter(), ir, t.accent, 1.75);
            let dr = egui::Rect::from_min_max(
                egui::pos2(mr.left(), mr.top() + 4.0),
                egui::pos2(ir.left() - 8.0, mr.bottom() - 4.0),
            );
            w::paint_text_right(ui, dr, desc, crate::app::font(t.type_.small), t.text2);
            let _ = ui.allocate_rect(
                egui::Rect::from_min_max(mr.min, egui::pos2(ir.left(), mr.bottom())),
                egui::Sense::hover(),
            );
        });
        // ردیف مسیر: فیلد + انتخاب مسیر + ساخت (عرض‌ها از عرض داخلی کارت محاسبه می‌شوند)
        let save_w = w::text_w(&ctx, "ساخت", t.type_.body, true) + 40.0;
        let field_w = (inner_w - 2.0 * t.touch - save_w - 16.0).max(120.0);
        w::row(ui, t.touch, |ui| {
            let mut p = path.clone();
            w::text_field(ui, &mut p, "مسیر مقصد…", field_w);
            *path = p;
            if w::icon_button_kind(ui, Icon::Folder, w::Btn::Secondary, "انتخاب مسیر…").clicked()
            {
                let dir = app.settings.last_dir.clone();
                let picked = match kind {
                    Kind::Csv => crate::pages::files::pick_folder(&dir),
                    _ => crate::pages::files::pick_save(
                        &dir,
                        default_name,
                        &[(title, exts_for(kind))],
                    ),
                };
                let _ = t;
                match picked {
                    Some(p) => {
                        *path = p.display().to_string();
                        crate::pages::files::remember_dir(app, &ctx, &p);
                    }
                    None => {
                        if cfg!(target_os = "android") {
                            crate::pages::files::unavailable(app);
                        }
                    }
                }
            }
            if w::button(ui, "ساخت", Some(Icon::Export), w::Btn::Primary).clicked() {
                go = true;
            }
        });
    });
    if go {
        actions.push((kind, path.clone()));
    }
}

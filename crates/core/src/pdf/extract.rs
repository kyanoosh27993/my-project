//! موتور استخراج جدول از PDF — خط‌لوله چهارمرحله‌ای مصوب D14 روی lopdf (D13).
//!
//! ۱) پیمایش جریان محتوا با ردگیری ماتریس متن → قطعه‌های متنی با مختصات
//! ۲) خوشه‌بندی خطوط (تحمل عمودی) و بازسازی ترتیب منطقی فارسی (bidi)
//! ۳) بازسازی جدول: لنگر سرستون مالی یا خوشه‌بندی x؛ ادغام چندصفحه‌ای (D16)
//! ۴) حکم کیفیت D22 + شواهد D19 + سقف‌های دفاعی D20 و خطاهای راهنما D23.

use std::collections::HashMap;

use lopdf::content::Content;
use lopdf::{Document, Object};

use crate::pdf::bidi::{cell_text, is_rtl_char};

/// سقف‌های دفاعی (مصوبه D20)
pub const MAX_FILE_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_PAGES: usize = 500;
/// سقف جریان محتوای بازشده هر صفحه
const MAX_PAGE_STREAM: usize = 32 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum PdfError {
    #[error("فایل PDF رمزگذاری‌شده است. رمز را با Adobe Reader یا مرورگر (باز کردن و چاپ به PDF) بردارید و دوباره امتحان کنید.")]
    Encrypted,
    #[error("این PDF لایه متنی ندارد (اسکن‌شده یا تصویری است). از اینترنت‌بانک، خروجی CSV/Excel یا PDF متنی دریافت کنید. صفحات بدون متن: {pages:?}")]
    NoTextLayer { pages: Vec<usize> },
    #[error("تعداد صفحات PDF ({0}) بیش از حد پشتیبانی (۵۰۰ صفحه) است.")]
    TooManyPages(usize),
    #[error("حجم فایل PDF ({0} مگابایت) بیش از حد پشتیبانی (۵۰ مگابایت) است.")]
    TooLargeMB(usize),
    #[error("جریان محتوای صفحه بیش از حد مجاز بزرگ است (فایل غیرعادی یا آسیب‌دیده).")]
    StreamTooLarge,
    #[error("خواندن ساختار PDF ممکن نشد: {0}")]
    Parse(String),
}

/// برچسب حکم کیفیت (D22)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerdictLabel {
    Excellent,
    Usable,
    NeedsReview,
}

impl VerdictLabel {
    pub fn label_fa(&self) -> &'static str {
        match self {
            VerdictLabel::Excellent => "عالی",
            VerdictLabel::Usable => "قابل استفاده",
            VerdictLabel::NeedsReview => "نیازمند بازبینی",
        }
    }
}

/// یک قطعه متن استخراج‌شده (در ترتیب دیداری خام)
#[derive(Clone, Debug)]
struct Fragment {
    x: f64,
    y: f64,
    size: f64,
    text: String,
}

/// جدول بازسازی‌شده
#[derive(Clone, Debug, Default)]
pub struct ExtractedTable {
    /// سرستون در صورت یافتن (منطقی، ستون ۰ = نخستین ستون منطقی)
    pub header: Option<Vec<String>>,
    pub rows: Vec<Vec<String>>,
    pub page_start: usize,
    pub page_end: usize,
    /// راست‌به‌چپ؟
    pub rtl: bool,
}

/// نتیجه کامل استخراج
#[derive(Clone, Debug)]
pub struct PdfExtract {
    pub pages: usize,
    pub tables: Vec<ExtractedTable>,
    pub evidence: Vec<String>,
    pub verdict_label: VerdictLabel,
    pub mapped_ratio: f32,
    pub date_rows_ratio: f32,
    pub replacement_chars: usize,
    pub total_chars: usize,
    pub pages_without_text: Vec<usize>,
}

/// انتخاب بهترین جدول: امتیاز = ردیف‌ها + پاداش سرستون + کلیدواژه‌های مالی
pub fn best_table(ex: &PdfExtract) -> Option<&ExtractedTable> {
    ex.tables
        .iter()
        .max_by_key(|t| t.rows.len() + if t.header.is_some() { 500 } else { 0 })
}

// ---------------------------------------------------------------------------
// گام ۱: پیمایش جریان محتوا
// ---------------------------------------------------------------------------

struct PageText {
    fragments: Vec<Fragment>,
    replacement: usize,
    total: usize,
    rotated: usize,
}

fn walk_page(doc: &Document, page_id: lopdf::ObjectId) -> Result<PageText, PdfError> {
    // فونت‌ها و انکودینگ‌ها (نگاشت نام فونت → انکودینگ)
    let fonts = doc
        .get_page_fonts(page_id)
        .map_err(|e| PdfError::Parse(format!("فونت‌های صفحه: {e}")))?;
    let mut encodings: HashMap<Vec<u8>, lopdf::Encoding> = HashMap::new();
    for (name, dict) in fonts.iter() {
        if let Ok(enc) = dict.get_font_encoding(doc) {
            encodings.insert(name.clone(), enc);
        }
    }

    let content_bytes = doc
        .get_page_content_with_limit(page_id, MAX_PAGE_STREAM)
        .map_err(|_| PdfError::StreamTooLarge)?;
    let content = Content::decode(&content_bytes)
        .map_err(|e| PdfError::Parse(format!("جریان محتوا: {e}")))?;

    let mut fragments: Vec<Fragment> = Vec::new();
    let mut replacement = 0usize;
    let mut total = 0usize;
    let mut rotated = 0usize;

    // وضعیت متن
    let (mut line_x, mut line_y) = (0.0f64, 0.0f64);
    let (mut cur_x, mut cur_y) = (0.0f64, 0.0f64);
    let (mut tm_a, mut tm_d) = (1.0f64, 1.0f64);
    let mut leading = 0.0f64;
    let mut cur_font: Option<Vec<u8>> = None;
    let mut font_size = 0.0f64;
    let mut positioned = true; // آیا موقعیت فعلی معتبر است؟

    let push_text = |fragments: &mut Vec<Fragment>,
                     bytes: &[u8],
                     encodings: &HashMap<Vec<u8>, lopdf::Encoding>,
                     cur_font: &Option<Vec<u8>>,
                     x: &mut f64,
                     y: f64,
                     size: f64,
                     positioned: bool,
                     replacement: &mut usize,
                     total: &mut usize| {
        let Some(fname) = cur_font else { return };
        let Some(enc) = encodings.get(fname) else {
            return;
        };
        let Ok(text) = enc.bytes_to_string(bytes) else {
            return;
        };
        if text.is_empty() {
            return;
        }
        *total += text.chars().count();
        *replacement += text.chars().filter(|c| *c == '\u{FFFD}').count();
        if !positioned {
            // ادامه متن قبلی بدون جای‌گذاری جدید → چسباندن به قطعه قبلی
            if let Some(last) = fragments.last_mut() {
                last.text.push_str(&text);
                *x += est_width(&text, size);
                return;
            }
        }
        fragments.push(Fragment {
            x: *x,
            y,
            size: size.max(1.0),
            text: text.clone(),
        });
        // پیشروی تخمینی قلم: برای رشته‌های پشت‌سرهم داخل TJ بدون جای‌گذاری مجدد
        *x += est_width(&text, size);
    };

    for op in &content.operations {
        match op.operator.as_str() {
            "BT" => {
                line_x = 0.0;
                line_y = 0.0;
                cur_x = 0.0;
                cur_y = 0.0;
                positioned = true;
            }
            "Tf" => {
                if let Some(Object::Name(n)) = op.operands.first() {
                    cur_font = Some(n.clone());
                }
                let sz = match op.operands.get(1) {
                    Some(Object::Real(r)) => *r,
                    Some(Object::Integer(i)) => *i as f64,
                    _ => 0.0,
                };
                font_size = sz;
            }
            "Tm" => {
                if op.operands.len() == 6 {
                    let v: Vec<f64> = op
                        .operands
                        .iter()
                        .map(|o| match o {
                            Object::Real(r) => *r,
                            Object::Integer(i) => *i as f64,
                            _ => 0.0,
                        })
                        .collect();
                    // متن چرخیده را نادیده می‌گیریم (نادر در صورت‌حساب)
                    if v[1].abs() > 0.01 || v[2].abs() > 0.01 {
                        rotated += 1;
                    }
                    tm_a = v[0];
                    tm_d = v[3];
                    line_x = v[4];
                    line_y = v[5];
                    cur_x = line_x;
                    cur_y = line_y;
                    positioned = true;
                }
            }
            "Td" | "TD" => {
                if op.operands.len() == 2 {
                    let v: Vec<f64> = op
                        .operands
                        .iter()
                        .map(|o| match o {
                            Object::Real(r) => *r,
                            Object::Integer(i) => *i as f64,
                            _ => 0.0,
                        })
                        .collect();
                    if op.operator == "TD" {
                        leading = -v[1];
                    }
                    line_x += v[0];
                    line_y += v[1];
                    cur_x = line_x;
                    cur_y = line_y;
                    positioned = true;
                }
            }
            "TL" => {
                leading = match op.operands.first() {
                    Some(Object::Real(r)) => *r,
                    Some(Object::Integer(i)) => *i as f64,
                    _ => leading,
                };
            }
            "T*" => {
                line_y -= leading;
                cur_y = line_y;
                positioned = true;
            }
            "Tj" => {
                if let Object::String(bytes, _) = &op.operands[0] {
                    let size = font_size * tm_d.abs().max(0.01);
                    push_text(
                        &mut fragments,
                        bytes,
                        &encodings,
                        &cur_font,
                        &mut cur_x,
                        cur_y,
                        size,
                        positioned,
                        &mut replacement,
                        &mut total,
                    );
                }
                positioned = false;
            }
            "TJ" => {
                if let Object::Array(arr) = &op.operands[0] {
                    for o in arr {
                        match o {
                            Object::String(bytes, _) => {
                                let size = font_size * tm_d.abs().max(0.01);
                                push_text(
                                    &mut fragments,
                                    bytes,
                                    &encodings,
                                    &cur_font,
                                    &mut cur_x,
                                    cur_y,
                                    size,
                                    positioned,
                                    &mut replacement,
                                    &mut total,
                                );
                                positioned = false;
                            }
                            Object::Real(r) => {
                                let disp = -*r / 1000.0 * font_size * tm_a.abs();
                                cur_x += disp;
                                // جابه‌جایی بزرگ داخل آرایه TJ = شکاف ستونی → قطعه جدید
                                if disp.abs() > 0.5 * font_size {
                                    positioned = true;
                                }
                            }
                            Object::Integer(i) => {
                                let disp = -(*i as f64) / 1000.0 * font_size * tm_a.abs();
                                cur_x += disp;
                                if disp.abs() > 0.5 * font_size {
                                    positioned = true;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                positioned = false;
            }
            "'" => {
                line_y -= leading;
                cur_y = line_y;
                if let Object::String(bytes, _) = &op.operands[0] {
                    let size = font_size * tm_d.abs().max(0.01);
                    push_text(
                        &mut fragments,
                        bytes,
                        &encodings,
                        &cur_font,
                        &mut cur_x,
                        cur_y,
                        size,
                        true,
                        &mut replacement,
                        &mut total,
                    );
                }
                positioned = false;
            }
            "\"" => {
                line_y -= leading;
                cur_y = line_y;
                if let Some(Object::String(bytes, _)) = op.operands.get(2) {
                    let size = font_size * tm_d.abs().max(0.01);
                    push_text(
                        &mut fragments,
                        bytes,
                        &encodings,
                        &cur_font,
                        &mut cur_x,
                        cur_y,
                        size,
                        true,
                        &mut replacement,
                        &mut total,
                    );
                }
                positioned = false;
            }
            _ => {}
        }
    }

    Ok(PageText {
        fragments,
        replacement,
        total,
        rotated,
    })
}

// ---------------------------------------------------------------------------
// گام ۲: خوشه‌بندی خطوط + بازسازی منطقی
// ---------------------------------------------------------------------------

/// یک خط بازسازی‌شده: قطعه‌های منطقی با مختصات دیداری
#[derive(Clone, Debug, Default)]
struct Line {
    /// (center_x, text, size) در ترتیب منطقی سلول‌محور نیست؛ مرتب‌سازی بعداً
    frags: Vec<(f64, String, f64)>,
    y: f64,
    rtl: bool,
}

fn est_width(text: &str, size: f64) -> f64 {
    // برآورد عرض بر حسب نوع نویسه (فارسی پیوسته باریک‌تر از رقم/لاتین)
    let mut w = 0.0f64;
    for c in text.chars() {
        if crate::pdf::bidi::is_rtl_char(c) {
            w += 0.42;
        } else if c.is_ascii_digit()
            || c.is_ascii_alphabetic()
            || matches!(c, '۰'..='۹' | '٠'..='٩')
        {
            w += 0.55;
        } else {
            w += 0.30;
        }
    }
    w * size
}

fn cluster_lines(frags: Vec<Fragment>) -> Vec<Line> {
    let mut sorted = frags;
    sorted.sort_by(|a, b| {
        b.y.partial_cmp(&a.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut lines: Vec<Line> = Vec::new();
    for f in sorted {
        let tol = 2.5f64.max(f.size * 0.25);
        let idx = lines.iter().position(|l| (l.y - f.y).abs() <= tol);
        match idx {
            Some(i) => {
                let center = f.x + est_width(&f.text, f.size) / 2.0;
                lines[i].frags.push((center, f.text, f.size));
                if lines[i].frags.len() == 1 {
                    lines[i].y = f.y; // نخستین قطعه خط
                }
            }
            None => {
                let center = f.x + est_width(&f.text, f.size) / 2.0;
                lines.push(Line {
                    frags: vec![(center, f.text, f.size)],
                    y: f.y,
                    rtl: false,
                });
            }
        }
    }
    for l in lines.iter_mut() {
        // جهت خط: شمار حروف الفبایی فارسی/عربی در برابر لاتین
        let mut fa = 0usize;
        let mut la = 0usize;
        for (_, t, _) in &l.frags {
            for c in t.chars() {
                if c.is_ascii_alphabetic() {
                    la += 1;
                } else if is_rtl_char(c) {
                    fa += 1;
                }
            }
        }
        l.rtl = fa > la;
        // بازسازی منطقی هر قطعه + مرتب‌سازی دیداری برای سلول‌بندی بعدی
        for (_, t, _) in l.frags.iter_mut() {
            *t = cell_text(t);
        }
    }
    lines
}

// ---------------------------------------------------------------------------
// گام ۳: بازسازی جدول
// ---------------------------------------------------------------------------

/// تقسیم قطعه‌های دیداری یک خط به سلول‌ها (شکاف افقی > آستانه = مرز سلول).
/// هر سلول: مرتب‌سازی منطقی قطعات با `order_fragments` (bidi سطح قطعه).
/// خروجی: سلول‌ها به ترتیب x صعودی (دیداری) با (center_x, text)
fn split_cells(frags: &[(f64, String, f64)], rtl_line: bool) -> Vec<(f64, String)> {
    // آغاز تخمینی = مرکز - نصف عرض تخمینی؛ پایان = مرکز + نصف عرض
    let mut items: Vec<(f64, f64, String)> = frags
        .iter()
        .map(|(center, t, size)| {
            let w = est_width(t, *size);
            (center - w / 2.0, center + w / 2.0, t.clone())
        })
        .collect();
    items.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    // آستانه مرز سلول: ۱٫۳۵ اِم — بالای شکاف واژه (~۰٫۵ اِم) و پایین شکاف ستون (~۲ اِم)
    let line_size = frags.iter().map(|f| f.2).fold(4.0f64, f64::max);
    let threshold = 1.35 * line_size;

    let mut cells: Vec<(f64, String)> = Vec::new();
    let mut i = 0usize;
    while i < items.len() {
        let (mut s, mut e, ref mut first_text) = items[i].clone();
        let mut group: Vec<String> = vec![first_text.clone()];
        let mut j = i + 1;
        while j < items.len() {
            let (ns, ne, ref nt) = items[j].clone();
            let gap = ns - e;
            if gap <= threshold {
                group.push(nt.clone());
                e = e.max(ne);
                s = s.min(ns);
                j += 1;
            } else {
                break;
            }
        }
        let text = crate::pdf::bidi::order_fragments(&group, rtl_line);
        let center = (s + e) / 2.0;
        cells.push((center, text.trim().to_string()));
        i = j;
    }
    if rtl_line {
        // ترتیب منطقی RTL: از راست به چپ → معکوس
        cells.reverse();
    }
    cells
}

/// آیا خط، سرستون مالی است؟ (بازاستفاده از فرهنگ مترادف import — D7)
fn header_hits(cells: &[(f64, String)]) -> usize {
    crate::import::header_line_hits(&cells.iter().map(|c| c.1.clone()).collect::<Vec<_>>())
}

/// استخراج جدول از خطوط یک صفحه
fn table_from_lines(lines: &mut Vec<Line>, page_no: usize) -> Option<ExtractedTable> {
    if lines.is_empty() {
        return None;
    }
    // یافتن خط سرستون (نخستین خط با ≥۲ کلیدواژه مالی)
    let header_idx = lines.iter().position(|l| {
        let cells = split_cells(&l.frags, l.rtl);
        header_hits(&cells) >= 2
    });

    let rtl = lines.iter().filter(|l| l.rtl).count() >= lines.iter().filter(|l| !l.rtl).count();

    match header_idx {
        Some(hi) => {
            let header_line = lines.remove(hi);
            let header_cells = split_cells(&header_line.frags, header_line.rtl || rtl);
            let ncol = header_cells.len().max(1);
            let centers: Vec<f64> = header_cells.iter().map(|c| c.0).collect();
            let headers: Vec<String> = header_cells.iter().map(|c| c.1.clone()).collect();

            let data_lines: Vec<Line> = lines.drain(hi.min(lines.len())..).collect();
            let mut rows: Vec<Vec<String>> = Vec::new();
            let mut last_data_y: Option<f64> = None;
            for line in data_lines {
                let cells = split_cells(&line.frags, line.rtl || rtl);
                if cells.is_empty() {
                    continue;
                }
                let mut row: Vec<String> = vec![String::new(); ncol];
                let mut assigned_any_first = false;
                for (center, text) in cells {
                    // نسبت به نزدیک‌ترین مرکز سرستون
                    let (bi, _) = centers
                        .iter()
                        .enumerate()
                        .min_by(|a, b| {
                            (a.1 - center)
                                .abs()
                                .partial_cmp(&(b.1 - center).abs())
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .unwrap_or((0usize, &0.0));
                    if bi == 0 {
                        assigned_any_first = true;
                    }
                    if row[bi].is_empty() {
                        row[bi] = text;
                    } else {
                        row[bi] = format!("{} {}", row[bi], text);
                    }
                }
                // خط ادامه (شرح شکسته): هیچ مقدار در ستون اول ندارد و به ردیف قبل نزدیک است؛
                // پانوشت صفحه (خارج از جدول) فاصله عمودی بزرگ دارد و ردیف مستقل (بی‌تاریخ) می‌شود.
                let near_prev = last_data_y
                    .map(|ly| (ly - line.y).abs() <= 32.0)
                    .unwrap_or(false);
                if !assigned_any_first && near_prev {
                    if let Some(prev) = rows.last_mut() {
                        for (i, v) in row.iter().enumerate() {
                            if !v.is_empty() {
                                prev[i] = if prev[i].is_empty() {
                                    v.clone()
                                } else {
                                    format!("{} {}", prev[i], v)
                                };
                            }
                        }
                        last_data_y = Some(line.y);
                        continue;
                    }
                }
                last_data_y = Some(line.y);
                rows.push(row);
            }
            Some(ExtractedTable {
                header: Some(headers),
                rows,
                page_start: page_no,
                page_end: page_no,
                rtl,
            })
        }
        None => {
            // بدون سرستون: خوشه‌بندی x روی همه قطعه‌ها (الگوی stream بدون لنگر)
            let mut centers: Vec<f64> = Vec::new();
            for l in lines.iter() {
                for (c, _, _) in &l.frags {
                    centers.push(*c);
                }
            }
            if centers.is_empty() {
                return None;
            }
            centers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            // خوشه‌بندی با شکاف > ۱۲ واحد
            let mut cluster_centers: Vec<Vec<f64>> = Vec::new();
            let mut cur: Vec<f64> = vec![centers[0]];
            for c in centers.iter().skip(1) {
                let last = *cur.last().unwrap();
                if c - last > 12.0 {
                    cluster_centers.push(std::mem::take(&mut cur));
                }
                cur.push(*c);
            }
            cluster_centers.push(cur);
            // مراکز ستون‌ها؛ ترتیب منطقی: RTL → نزولی
            let mut cols: Vec<f64> = cluster_centers
                .iter()
                .map(|cl| cl.iter().sum::<f64>() / cl.len() as f64)
                .collect();
            if rtl {
                cols.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
            }
            let ncol = cols.len().max(1);
            let mut rows: Vec<Vec<String>> = Vec::new();
            for line in lines.iter() {
                let cells = split_cells(&line.frags, line.rtl || rtl);
                if cells.is_empty() {
                    continue;
                }
                let mut row: Vec<String> = vec![String::new(); ncol];
                for (center, text) in cells {
                    let (bi, _) = cols
                        .iter()
                        .enumerate()
                        .min_by(|a, b| {
                            (a.1 - center)
                                .abs()
                                .partial_cmp(&(b.1 - center).abs())
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .unwrap_or((0usize, &0.0));
                    if row[bi].is_empty() {
                        row[bi] = text;
                    } else {
                        row[bi] = format!("{} {}", row[bi], text);
                    }
                }
                if row.iter().any(|c| !c.is_empty()) {
                    rows.push(row);
                }
            }
            Some(ExtractedTable {
                header: None,
                rows,
                page_start: page_no,
                page_end: page_no,
                rtl,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// گام ۴: خط لوله اصلی
// ---------------------------------------------------------------------------

/// استخراج همه جدول‌های یک PDF از بایت‌ها (بدون تماس با فایل‌سیستم — تست‌پذیر)
pub fn extract_tables(bytes: &[u8]) -> Result<PdfExtract, PdfError> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(PdfError::TooLargeMB(bytes.len() / (1024 * 1024)));
    }
    if !bytes.starts_with(b"%PDF") {
        return Err(PdfError::Parse(
            "فایل PDF معتبر نیست (سرآیند %PDF یافت نشد).".into(),
        ));
    }
    let doc = Document::load_mem(bytes).map_err(|e| PdfError::Parse(e.to_string()))?;
    if doc.is_encrypted() || doc.was_encrypted() {
        return Err(PdfError::Encrypted);
    }
    let pages_map = doc.get_pages();
    if pages_map.len() > MAX_PAGES {
        return Err(PdfError::TooManyPages(pages_map.len()));
    }

    let mut evidence: Vec<String> = Vec::new();
    let mut pages_without_text = Vec::new();
    let mut tables: Vec<ExtractedTable> = Vec::new();
    let (mut total_chars, mut replacement_chars, mut total_frags) = (0usize, 0usize, 0usize);

    for (page_no, page_id) in pages_map.iter() {
        let pt = match walk_page(&doc, *page_id) {
            Ok(p) => p,
            Err(e) => {
                evidence.push(format!("صفحه {page_no}: نادیده گرفته شد ({e})"));
                pages_without_text.push(*page_no as usize);
                continue;
            }
        };
        total_chars += pt.total;
        replacement_chars += pt.replacement;
        total_frags += pt.fragments.len();
        if pt.fragments.is_empty() {
            pages_without_text.push(*page_no as usize);
            continue;
        }
        if pt.rotated > 0 {
            evidence.push(format!(
                "صفحه {page_no}: {} عملگر متنِ چرخیده نادیده گرفته شد",
                pt.rotated
            ));
        }
        let mut lines = cluster_lines(pt.fragments);
        if let Some(mut table) = table_from_lines(&mut lines, *page_no as usize) {
            // ادغام چندصفحه‌ای (D16): سرستون تکراری → ادامه همان جدول
            let same_header = tables
                .last()
                .and_then(|t| t.header.clone())
                .zip(table.header.clone())
                .map(|(a, b)| {
                    let norm = |v: Vec<String>| {
                        v.iter()
                            .map(|s| crate::persian::normalize_text(s).trim().to_lowercase())
                            .collect::<Vec<_>>()
                    };
                    norm(a) == norm(b)
                })
                .unwrap_or(false);
            if same_header {
                let last = tables.last_mut().unwrap();
                last.rows.append(&mut table.rows);
                last.page_end = table.page_end;
            } else {
                tables.push(table);
            }
        }
    }

    if total_frags == 0 {
        return Err(PdfError::NoTextLayer {
            pages: pages_without_text,
        });
    }

    // حکم کیفیت (D22)
    let mapped_ratio = if total_chars > 0 {
        1.0 - replacement_chars as f32 / total_chars as f32
    } else {
        1.0
    };
    let mut date_like_rows = 0usize;
    let mut all_rows = 0usize;
    for t in &tables {
        for r in &t.rows {
            all_rows += 1;
            if r.first()
                .map(|c| crate::jalali::JalaliDate::parse_any(c).is_some())
                .unwrap_or(false)
                || r.iter()
                    .any(|c| crate::jalali::JalaliDate::parse_any(c).is_some())
            {
                date_like_rows += 1;
            }
        }
    }
    let date_rows_ratio = if all_rows > 0 {
        date_like_rows as f32 / all_rows as f32
    } else {
        0.0
    };
    let verdict = if mapped_ratio > 0.995 && date_rows_ratio > 0.8 {
        VerdictLabel::Excellent
    } else if mapped_ratio > 0.95 && date_rows_ratio > 0.5 {
        VerdictLabel::Usable
    } else {
        VerdictLabel::NeedsReview
    };

    // شواهد (D19)
    evidence.insert(
        0,
        format!(
            "ورودی PDF: {} صفحه، {} قطعه متن، {} جدول شناسایی شد",
            pages_map.len(),
            total_frags,
            tables.len()
        ),
    );
    for (i, t) in tables.iter().enumerate() {
        let headers = t
            .header
            .as_ref()
            .map(|h| h.join(" | "))
            .unwrap_or_else(|| "بدون سرستون (استنتاج از محتوا)".to_string());
        evidence.push(format!(
            "جدول {}: صفحه {} تا {}، {} ستون، {} ردیف، جهت: {} — سرستون: {}",
            i + 1,
            t.page_start,
            t.page_end,
            t.header.as_ref().map(|h| h.len()).unwrap_or(0),
            t.rows.len(),
            if t.rtl {
                "راست‌به‌چپ"
            } else {
                "چپ‌به‌راست"
            },
            headers
        ));
    }
    if replacement_chars > 0 {
        evidence.push(format!(
            "نویسه‌های نگاشت‌نشده (U+FFFD): {} از {} (نگاشت {}٪)",
            replacement_chars,
            total_chars,
            format!("{:.1}", mapped_ratio * 100.0).replace('.', "٫")
        ));
    }
    if !pages_without_text.is_empty() {
        evidence.push(format!(
            "صفحات بدون متن (احتمالاً تصویری): {:?}",
            pages_without_text
        ));
    }
    evidence.push(format!(
        "حکم کیفیت استخراج: {} (نگاشت {}٪، ردیف‌های دارای تاریخ {}٪)",
        verdict.label_fa(),
        format!("{:.1}", mapped_ratio * 100.0).replace('.', "٫"),
        format!("{:.1}", date_rows_ratio * 100.0).replace('.', "٫")
    ));

    Ok(PdfExtract {
        pages: pages_map.len(),
        tables,
        evidence,
        verdict_label: verdict,
        mapped_ratio,
        date_rows_ratio,
        replacement_chars,
        total_chars,
        pages_without_text,
    })
}

// ---------------------------------------------------------------------------
// سازنده‌های PDF ضدآفاتی برای تست‌ها (D18)
// ---------------------------------------------------------------------------

/// ساخت PDF انگلیسی ساده با فونت استاندارد WinAnsi (بانک‌های بین‌المللی)
pub fn build_winansi_pdf(rows: &[(&str, &str, &str)]) -> Result<Vec<u8>, String> {
    use lopdf::content::{Content, Operation};
    use lopdf::{dictionary, Dictionary, Object, Stream};

    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });

    let mut ops: Vec<Operation> = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec!["F1".into(), Object::Integer(10)]),
    ];
    // سرستون: هر سلول جدا (مثل مولدهای واقعی) — Date@50، Description@115، Amount@230
    let header = [(50i64, "Date"), (115, "Description"), (230, "Amount")];
    let mut first = true;
    let mut prev_x = 0i64;
    for (x, h) in header {
        let dx = if first { x } else { x - prev_x };
        first = false;
        prev_x = x;
        ops.push(Operation::new(
            "Td",
            vec![Object::Integer(dx), Object::Integer(750)],
        ));
        ops.push(Operation::new("Tj", vec![Object::string_literal(h)]));
    }
    // ردیف‌های داده با آرایه TJ و کرنینگ (تست مسیر TJ + پیشروی تخمینی)
    for (d, desc, amt) in rows {
        ops.push(Operation::new(
            "Td",
            vec![Object::Integer(-180), Object::Integer(-20)],
        ));
        ops.push(Operation::new(
            "TJ",
            vec![Object::Array(vec![
                Object::string_literal(*d),
                Object::Integer(-500),
                Object::string_literal(*desc),
                Object::Integer(-3500),
                Object::string_literal(*amt),
            ])],
        ));
    }
    ops.push(Operation::new("ET", vec![]));
    let content = Content { operations: ops };
    let content_id = doc.add_object(Stream::new(
        dictionary! {},
        content.encode().map_err(|e| e.to_string())?,
    ));

    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Resources" => resources_id,
        "Contents" => content_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    let _ = Dictionary::new();
    let mut buf = Vec::new();
    doc.save_to(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

/// ساخت PDF با فونت ساده + /Differences (نام گلیف AGL) و بدون ToUnicode — ضدآفاتی D18
pub fn build_differences_pdf(codes: &[u8]) -> Result<Vec<u8>, String> {
    use lopdf::content::{Content, Operation};
    use lopdf::{dictionary, Object, Stream};

    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    // نگاشت کد → نام گلیف AGL (بدون هیچ ToUnicode)
    let diffs = Object::Array(
        vec![Object::Integer(65)]
            .into_iter()
            .chain(
                [
                    "teharabic",
                    "alefarabic",
                    "meemarabic",
                    "seenarabic",
                    "wawarabic",
                    "reharabic",
                ]
                .iter()
                .map(|n| Object::Name(n.as_bytes().to_vec()))
                .collect::<Vec<_>>(),
            )
            .collect(),
    );
    let enc_id = doc.add_object(dictionary! {
        "Type" => "Encoding",
        "Differences" => diffs,
    });
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => enc_id,
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });
    let mut ops: Vec<Operation> = vec![
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec!["F1".into(), Object::Integer(12)]),
        Operation::new("Td", vec![Object::Integer(100), Object::Integer(700)]),
        Operation::new("Tj", vec![Object::string_literal(codes)]),
        Operation::new("ET", vec![]),
    ];
    let _ = &mut ops;
    let content = Content { operations: ops };
    let content_id = doc.add_object(Stream::new(
        dictionary! {},
        content.encode().map_err(|e| e.to_string())?,
    ));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Resources" => resources_id,
        "Contents" => content_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    let mut buf = Vec::new();
    doc.save_to(&mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rejects_non_pdf() {
        let err = extract_tables(b"hello world").unwrap_err();
        assert!(matches!(err, PdfError::Parse(_)));
    }

    #[test]
    fn test_rejects_encrypted_flag() {
        // PDF معتبر کوچک + نشان رمز در ترایلر → خطای راهنما (D23)
        let mut doc = Document::with_version("1.7");
        let dummy = doc.add_object(lopdf::Dictionary::new());
        doc.trailer.set("Encrypt", Object::Reference(dummy));
        let mut buf = Vec::new();
        doc.save_to(&mut buf).unwrap();
        let err = extract_tables(&buf).unwrap_err();
        assert!(matches!(err, PdfError::Encrypted), "got: {err}");
    }

    #[test]
    fn test_winansi_english_table() {
        let rows = [
            ("2024-11-12", "POS Sale Shop A", "1,250,000"),
            ("2024-11-13", "Bank Fee", "25,000"),
        ];
        let pdf = build_winansi_pdf(&rows).expect("build");
        let ex = extract_tables(&pdf).expect("extract");
        let t = best_table(&ex).expect("table");
        assert!(t.rows.len() >= 2, "rows: {:?}", t.rows);
        // متن انگلیسی باید سالم باشد
        let all: String = t
            .rows
            .iter()
            .flat_map(|r| r.iter().cloned())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(all.contains("POS Sale"), "all: {all}");
        assert!(all.contains("1,250,000"), "all: {all}");
    }

    #[test]
    fn test_too_many_pages_flag_small() {
        // سقف صفحات با سند واقعی بزرگ قابل تست نیست؛ فقط ثابت‌ها را قفل می‌کنیم
        assert_eq!(MAX_PAGES, 500);
        assert_eq!(MAX_FILE_BYTES, 50 * 1024 * 1024);
    }

    #[test]
    fn test_differences_agl_no_tounicode() {
        // فونت بدون ToUnicode با /Differences و نام گلیف AGL (ضدآفاتی D18-۳)
        // کدها: A=ت B=ا C=م — «تام» در ترتیب دیداری = معکوسِ منطقی «مات»
        let pdf = build_differences_pdf(b"ABC").expect("build");
        let ex = extract_tables(&pdf).expect("extract");
        let t = best_table(&ex).expect("table");
        let all: String = t
            .rows
            .iter()
            .flat_map(|r| r.iter().cloned())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(all.contains("مات"), "خروجی: {all:?}");
    }

    #[test]
    fn test_differences_agl_multi_word() {
        // واژه دوم: D=س E=و F=ر — «سور» دیداری = معکوس «روس»... بهتر: «روس» منطقی از F E D
        let pdf = build_differences_pdf(b"FED").expect("build");
        let ex = extract_tables(&pdf).expect("extract");
        let t = best_table(&ex).expect("table");
        let all: String = t
            .rows
            .iter()
            .flat_map(|r| r.iter().cloned())
            .collect::<Vec<_>>()
            .join(" ");
        // F=ر E=و D=س → دیداری «روس» → منطقی «سور»
        assert!(all.contains("سور"), "خروجی: {all:?}");
    }
}

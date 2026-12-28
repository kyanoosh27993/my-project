//! خروجی PDF بومی فارسی — krilla + parley با شکل‌دهی کامل (rustybuzz) و چیدمان RTL.
//!
//! فونت وزیرمتن تعبیه می‌شود؛ گزارش شامل خلاصه، ریز تطبیق‌ها با شواهد،
//! مغایرت‌های باز و سندهای پیشنهادی است و صفحه‌بندی A4 خودکار دارد.

use std::collections::HashMap;
use std::path::Path;

use krilla::color::rgb;
use krilla::geom::Point;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use krilla::Document;
use parley::{FontContext, LayoutContext};

use crate::models::MatchKind;
use crate::persian::{format_number, to_persian_digits};
use crate::project::Project;

const FONT_REGULAR: &[u8] = include_bytes!("../../../../assets/fonts/Vazirmatn-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../../../assets/fonts/Vazirmatn-Bold.ttf");

const A4_W: f32 = 595.28;
const A4_H: f32 = 841.89;
const MARGIN: f32 = 40.0;
const CONTENT_W: f32 = A4_W - 2.0 * MARGIN;

#[derive(Clone, Copy)]
struct Rgb(u8, u8, u8);

const BLUE: Rgb = Rgb(15, 111, 168);
const DARK: Rgb = Rgb(26, 39, 51);
const GRAY: Rgb = Rgb(90, 107, 123);
const RED: Rgb = Rgb(178, 34, 34);
const GREEN: Rgb = Rgb(24, 112, 84);

pub struct Line {
    text: String,
    size: f32,
    color: Rgb,
    weight: f32,
    space_before: f32,
}

impl Line {
    fn new(text: impl Into<String>, size: f32, color: Rgb) -> Self {
        Line {
            text: text.into(),
            size,
            color,
            weight: 400.0,
            space_before: 0.0,
        }
    }
    fn bold(text: impl Into<String>, size: f32, color: Rgb) -> Self {
        Line {
            text: text.into(),
            size,
            color,
            weight: 700.0,
            space_before: 0.0,
        }
    }
    fn sp(mut self, s: f32) -> Self {
        self.space_before = s;
        self
    }
}

fn build_content(project: &Project) -> Vec<Line> {
    let mut v = Vec::new();
    v.push(Line::bold(crate::APP_NAME_FA, 18.0, BLUE).sp(2.0));
    v.push(Line::new(
        format!(
            "گزارش مغایرت‌گیری | پروژه: {} | تاریخ: {} | نسخه {}",
            project.name,
            crate::jalali::today_jalali().to_persian_string(),
            to_persian_digits(crate::VERSION)
        ),
        10.0,
        GRAY,
    ));

    if let Some(r) = &project.result {
        let s = &r.stats;
        v.push(Line::bold("خلاصه وضعیت", 14.0, BLUE).sp(10.0));
        for (k, val) in [
            ("تعداد تراکنش‌های بانکی", s.bank_total.to_string()),
            ("تعداد ثبت‌های دفتری", s.ledger_total.to_string()),
            ("تطبیق با شماره مرجع", s.ref_exact.to_string()),
            ("تطبیق دقیق", s.exact.to_string()),
            ("تطبیق تقریبی (اختلاف تاریخ)", s.fuzzy.to_string()),
            ("مغایرت مبلغ", s.amount_mismatch.to_string()),
            ("ثبت تجمیعی بانک↔دفتر", s.aggregate_b2l.to_string()),
            ("ثبت تجمیعی دفتر↔بانک", s.aggregate_l2b.to_string()),
        ] {
            v.push(Line::new(
                format!("{k}: {}", to_persian_digits(&val)),
                10.5,
                DARK,
            ));
        }
        v.push(Line::new(
            format!(
                "پوشش تراکنش‌های بانکی: {}٪",
                to_persian_digits(&format!("{:.1}", s.bank_coverage_pct).replace('.', "٫"))
            ),
            10.5,
            GREEN,
        ));

        v.push(Line::bold("ریز تطبیق‌ها (با شواهد)", 14.0, BLUE).sp(12.0));
        for m in &r.matches {
            let b = m.bank_ids.first().map(|i| &project.bank_txns[*i]);
            let l = m.ledger_ids.first().map(|i| &project.ledger_entries[*i]);
            let extra = if m.bank_ids.len() > 1 {
                format!(
                    " ({} ردیف بانک)",
                    to_persian_digits(&m.bank_ids.len().to_string())
                )
            } else if m.ledger_ids.len() > 1 {
                format!(
                    " ({} ثبت دفتری)",
                    to_persian_digits(&m.ledger_ids.len().to_string())
                )
            } else {
                String::new()
            };
            let color = match m.kind {
                MatchKind::AmountMismatch => RED,
                _ => DARK,
            };
            v.push(Line::new(
                format!(
                    "{}{} — {} ریال — اطمینان {}٪",
                    m.kind.label_fa(),
                    extra,
                    format_number(m.amount_bank, true),
                    to_persian_digits(&m.confidence.to_string())
                ),
                10.0,
                color,
            ));
            v.push(Line::new(
                format!(
                    "بانک: {} {} | دفتر: {} {}",
                    b.map(|b| b.date.to_string()).unwrap_or_default(),
                    b.map(|b| b.desc.clone()).unwrap_or_default(),
                    l.map(|l| l.date.to_string()).unwrap_or_default(),
                    l.map(|l| l.desc.clone()).unwrap_or_default(),
                ),
                9.0,
                GRAY,
            ));
            for e in &m.evidence {
                v.push(Line::new(format!("• {e}"), 8.5, GRAY));
            }
        }

        v.push(Line::bold("تراکنش‌های بانکی بدون ثبت دفتری", 14.0, BLUE).sp(12.0));
        for b in &r.unmatched_bank {
            v.push(Line::new(
                format!(
                    "{} «{}» — واریز {} / برداشت {}",
                    b.date,
                    b.desc,
                    format_number(b.deposit, true),
                    format_number(b.withdrawal, true)
                ),
                10.0,
                RED,
            ));
        }

        v.push(Line::bold("ثبت‌های دفتری بدون مبنای بانکی", 14.0, BLUE).sp(12.0));
        for l in &r.unmatched_ledger {
            v.push(Line::new(
                format!(
                    "{} «{}» — {} ریال (نیازمند بررسی)",
                    l.date,
                    l.desc,
                    format_number(l.amount(), true)
                ),
                10.0,
                RED,
            ));
        }
    }

    v.push(Line::bold("سندهای پیشنهادی (ثبت‌های مو‌به‌مو)", 14.0, BLUE).sp(12.0));
    for s in &project.suggestions {
        v.push(Line::new(
            format!(
                "{} | {} | {} | {} ریال",
                s.doc_no,
                s.kind.label_fa(),
                s.date,
                format_number(s.amount, true)
            ),
            10.5,
            GREEN,
        ));
        v.push(Line::new(
            format!(
                "بدهکار: {} | بستانکار: {} | منبع: {}",
                s.debit_account, s.credit_account, s.source
            ),
            9.5,
            DARK,
        ));
        for e in s.evidence.iter().take(2) {
            v.push(Line::new(format!("• {e}"), 8.5, GRAY));
        }
    }
    v.push(
        Line::new(
            "این گزارش به‌صورت کاملاً آفلاین تولید شده است؛ هر تطبیق با شواهد مستند همراه است.",
            8.0,
            GRAY,
        )
        .sp(14.0),
    );
    v
}

/// تولید PDF گزارش در مسیر مشخص
pub fn write_pdf(path: &Path, project: &Project) -> Result<(), String> {
    let content = build_content(project);
    render_pdf_lines(path, &content)
}

/// یک خط متن PDF (برای گزارش‌های دیگر: خروجی فایل اسکن‌شده)
#[derive(Clone, Debug)]
pub struct PdfLine {
    pub text: String,
    pub size: f32,
    pub color: (u8, u8, u8),
    pub weight: f32,
    pub space_before: f32,
}

impl From<PdfLine> for Line {
    fn from(l: PdfLine) -> Self {
        Line {
            text: l.text,
            size: l.size,
            color: Rgb(l.color.0, l.color.1, l.color.2),
            weight: l.weight,
            space_before: l.space_before,
        }
    }
}

/// رنگ‌های استاندارد متن گزارش
pub const PDF_DARK: (u8, u8, u8) = (26, 39, 51);
pub const PDF_GRAY: (u8, u8, u8) = (90, 107, 123);
pub const PDF_RED: (u8, u8, u8) = (178, 34, 34);
pub const PDF_GREEN: (u8, u8, u8) = (24, 112, 84);
pub const PDF_BLUE: (u8, u8, u8) = (15, 111, 168);
pub const PDF_AMBER: (u8, u8, u8) = (160, 106, 0);

/// ساخت خط متن PDF
pub fn pdf_line(text: impl Into<String>, size: f32, color: (u8, u8, u8)) -> PdfLine {
    PdfLine {
        text: text.into(),
        size,
        color,
        weight: 400.0,
        space_before: 0.0,
    }
}

/// ساخت خط بولد
pub fn pdf_bold(text: impl Into<String>, size: f32, color: (u8, u8, u8)) -> PdfLine {
    PdfLine {
        text: text.into(),
        size,
        color,
        weight: 700.0,
        space_before: 0.0,
    }
}

impl PdfLine {
    /// فاصلهٔ قبل از خط
    pub fn sp(mut self, s: f32) -> Self {
        self.space_before = s;
        self
    }
}

/// رندر خطوط متن راست‌چین (bidi واقعی با parley) در PDF
pub fn render_pdf_lines(path: &Path, content: &[Line]) -> Result<(), String> {
    let mut font_cx = FontContext::default();
    // ثبت فونت وزیرمتن (معمولی و ضخیم)
    font_cx
        .collection
        .register_fonts(FONT_REGULAR.to_vec().into(), None);
    font_cx
        .collection
        .register_fonts(FONT_BOLD.to_vec().into(), None);

    let mut layout_cx = LayoutContext::new();
    let mut document = Document::new();
    let mut font_cache: HashMap<u64, Font> = HashMap::new();

    let mut page = document.start_page_with(PageSettings::from_wh(A4_W, A4_H).unwrap());
    let mut surface = page.surface();
    let mut y = MARGIN;

    for line in content {
        let text = line.text.clone();
        let mut builder = layout_cx.ranged_builder(&mut font_cx, &text, 1.0, false);
        builder.push_default(parley::StyleProperty::FontFamily(
            parley::FontFamily::named("Vazirmatn"),
        ));
        builder.push_default(parley::StyleProperty::FontSize(line.size));
        builder.push_default(parley::StyleProperty::LineHeight(
            parley::LineHeight::FontSizeRelative(1.45),
        ));
        builder.push_default(parley::StyleProperty::FontWeight(parley::FontWeight::new(
            line.weight,
        )));
        builder.push_default(parley::StyleProperty::Brush(rgb::Color::new(
            line.color.0,
            line.color.1,
            line.color.2,
        )));
        let mut layout = builder.build(&text);
        layout.break_all_lines(Some(CONTENT_W));

        for pline in layout.lines() {
            let lh = pline.metrics().line_height;
            if y + lh > A4_H - MARGIN {
                surface.finish();
                page.finish();
                page = document.start_page_with(PageSettings::from_wh(A4_W, A4_H).unwrap());
                surface = page.surface();
                y = MARGIN;
            }
            let baseline_y = y + pline.metrics().baseline;

            // گذر اول: محاسبه عرض برای تراز راست
            let mut total_advance = 0.0f32;
            for run in pline.runs() {
                for cluster in run.visual_clusters() {
                    for g in cluster.glyphs() {
                        total_advance += g.advance;
                    }
                }
            }
            let mut x = CONTENT_W - total_advance;

            // گذر دوم: ترسیم
            for run in pline.runs() {
                let font = run.font().clone();
                let (font_data, id) = font.data.into_raw_parts();
                let krilla_font = font_cache
                    .entry(id)
                    .or_insert_with(|| Font::new(font_data.into(), font.index).expect("فونت"))
                    .clone();
                let font_size = run.font_size();
                let mut glyphs = Vec::<KrillaGlyph>::new();
                for cluster in run.visual_clusters() {
                    if cluster.is_ligature_continuation() {
                        if let Some(g) = glyphs.last_mut() {
                            g.text_range.end = cluster.text_range().end;
                        }
                        continue;
                    }
                    for g in cluster.glyphs() {
                        glyphs.push(KrillaGlyph::new(
                            GlyphId::new(g.id),
                            g.advance / font_size,
                            g.x / font_size,
                            g.y / font_size,
                            0.0,
                            cluster.text_range(),
                            None,
                        ));
                    }
                }
                surface.set_fill(Some(Fill {
                    paint: rgb::Color::new(line.color.0, line.color.1, line.color.2).into(),
                    opacity: NormalizedF32::ONE,
                    rule: Default::default(),
                }));
                surface.draw_glyphs(
                    Point::from_xy(MARGIN + x, baseline_y),
                    &glyphs,
                    krilla_font,
                    &text,
                    font_size,
                    false,
                );
                let run_advance: f32 = run
                    .visual_clusters()
                    .flat_map(|c| c.glyphs().map(|g| g.advance))
                    .sum();
                x += run_advance;
            }
            y += lh;
        }
        y += line.space_before;
    }

    surface.finish();
    page.finish();
    let pdf = document.finish().map_err(|e| e.to_string())?;
    std::fs::write(path, pdf).map_err(|e| e.to_string())
}

// نگه‌داشتن BaseDirection در محدوده ایمپورت برای نسخه‌های آینده (RTL پایه توسط تشخیص خودکار bidi)
#[allow(unused_imports)]
use parley::BaseDirection as _BaseDirectionAlias;

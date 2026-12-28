//! تولید نمونه PDF واقع‌نمای «گردش حساب بانکی» و «دفتر حسابداری» با krilla+parley.
//!
//! هدف (مصوبه D17): رفت‌وبرگشت «نوشتن با krilla → خواندن با موتور استخراج» با قرارداد
//! رگرسیونِ `expected()`. چیدمان عمداً واقع‌نما و ضدآفاتی است:
//! سربرگ چندخطی، جدول راست‌به‌چپ، تراز مخلوط (تاریخ/شرح راست‌چین، مبالغ/مرجع چپ‌چین)،
//! ارقام فارسی با جداکننده هزارگان، سرستون تکراری در صفحات بعد و ردیف جمع پایان دوره.

use krilla::color::rgb;
use krilla::geom::Point;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use krilla::Document;
use parley::{FontContext, LayoutContext, StyleProperty};

use crate::models::{BankTxn, LedgerEntry};
use crate::persian::{format_number, to_persian_digits};
use crate::sample::SampleDataset;

const FONT_REGULAR: &[u8] = include_bytes!("../../../../assets/fonts/Vazirmatn-Regular.ttf");
const FONT_BOLD: &[u8] = include_bytes!("../../../../assets/fonts/Vazirmatn-Bold.ttf");

const A4_W: f32 = 595.28;
const A4_H: f32 = 841.89;
const MARGIN: f32 = 40.0;

#[derive(Clone, Copy)]
pub(crate) enum Align {
    /// لبه راست متن در x
    Right(f32),
    /// لبه چپ متن در x
    Left(f32),
}

/// ابزار ترسیم متن فارسی تک‌خطی با krilla (الگوی موج ۲: دو گذر برای تراز)
pub(crate) struct Drawer {
    font_cx: FontContext,
    layout_cx: LayoutContext<[u8; 4]>,
    font_cache: std::collections::HashMap<u64, Font>,
}

impl Drawer {
    pub(crate) fn new() -> Self {
        let mut font_cx = FontContext::default();
        font_cx
            .collection
            .register_fonts(FONT_REGULAR.to_vec().into(), None);
        font_cx
            .collection
            .register_fonts(FONT_BOLD.to_vec().into(), None);
        Drawer {
            font_cx,
            layout_cx: LayoutContext::new(),
            font_cache: std::collections::HashMap::new(),
        }
    }

    /// ترسیم یک خط متن؛ خروجی: عرض متن
    pub(crate) fn draw(
        &mut self,
        surface: &mut krilla::surface::Surface,
        text: &str,
        size: f32,
        bold: bool,
        y: f32,
        align: Align,
    ) -> f32 {
        let mut builder = self
            .layout_cx
            .ranged_builder(&mut self.font_cx, text, 1.0, false);
        builder.push_default(StyleProperty::FontFamily(parley::FontFamily::named(
            "Vazirmatn",
        )));
        builder.push_default(StyleProperty::FontSize(size));
        if bold {
            builder.push_default(StyleProperty::FontWeight(parley::FontWeight::new(700.0)));
        }
        let mut layout = builder.build(text);
        layout.break_all_lines(Some(A4_W - 2.0 * MARGIN));
        let mut total = 0.0f32;
        if let Some(pline) = layout.lines().next() {
            for run in pline.runs() {
                for c in run.visual_clusters() {
                    for g in c.glyphs() {
                        total += g.advance;
                    }
                }
            }
            let x0 = match align {
                Align::Right(r) => r - total,
                Align::Left(l) => l,
            };
            let baseline = y + pline.metrics().baseline;
            for run in pline.runs() {
                let font = run.font().clone();
                let (font_data, id) = font.data.into_raw_parts();
                let krilla_font = self
                    .font_cache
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
                    paint: rgb::Color::new(20, 30, 40).into(),
                    opacity: NormalizedF32::ONE,
                    rule: Default::default(),
                }));
                surface.draw_glyphs(
                    Point::from_xy(x0, baseline),
                    &glyphs,
                    krilla_font,
                    text,
                    font_size,
                    false,
                );
                let adv: f32 = run
                    .visual_clusters()
                    .flat_map(|c| c.glyphs().map(|g| g.advance))
                    .sum();
                let _ = adv;
            }
        }
        total
    }
}

/// توصیف چیدمان یک ستون جدول (RTL: ستون ۰ = راست‌ترین)
struct Col {
    right: f32,
    width: f32,
    right_align: bool,
}

impl Col {
    fn align(&self) -> Align {
        if self.right_align {
            Align::Right(self.right)
        } else {
            Align::Left(self.right - self.width)
        }
    }
}

struct TableSpec {
    headers: Vec<&'static str>,
    cols: Vec<Col>,
}

fn bank_cols() -> TableSpec {
    TableSpec {
        headers: vec!["تاریخ", "شرح", "واریز", "برداشت", "شماره پیگیری"],
        cols: vec![
            Col {
                right: 555.0,
                width: 65.0,
                right_align: true,
            }, // تاریخ (راست‌چین)
            Col {
                right: 465.0,
                width: 200.0,
                right_align: true,
            }, // شرح (راست‌چین)
            Col {
                right: 245.0,
                width: 70.0,
                right_align: false,
            }, // واریز (چپ‌چین)
            Col {
                right: 160.0,
                width: 70.0,
                right_align: false,
            }, // برداشت (چپ‌چین)
            Col {
                right: 75.0,
                width: 65.0,
                right_align: false,
            }, // پیگیری (چپ‌چین)
        ],
    }
}

fn ledger_cols() -> TableSpec {
    TableSpec {
        headers: vec!["تاریخ سند", "شماره سند", "شرح سند", "بدهکار", "بستانکار"],
        cols: vec![
            Col {
                right: 555.0,
                width: 62.0,
                right_align: true,
            }, // تاریخ سند (راست‌چین)
            Col {
                right: 480.0,
                width: 55.0,
                right_align: false,
            }, // شماره سند (چپ‌چین)
            Col {
                right: 410.0,
                width: 180.0,
                right_align: true,
            }, // شرح سند (راست‌چین)
            Col {
                right: 210.0,
                width: 70.0,
                right_align: false,
            }, // بدهکار (چپ‌چین)
            Col {
                right: 130.0,
                width: 70.0,
                right_align: false,
            }, // بستانکار (چپ‌چین)
        ],
    }
}

/// چاپ جدول با صفحه‌بندی و تکرار سرستون (D16) و پانوشت صفحه
fn render_pdf(
    title_lines: &[String],
    spec: &TableSpec,
    rows: Vec<Vec<String>>,
    totals: Option<Vec<String>>,
) -> Result<Vec<u8>, String> {
    let mut doc = Document::new();
    let mut page = doc.start_page_with(PageSettings::from_wh(A4_W, A4_H).unwrap());
    let mut surface = page.surface();
    let mut drawer = Drawer::new();

    let row_h = 22.0f32;
    let mut y = A4_H - MARGIN;
    let mut page_no = 1usize;

    // سربرگ سند
    for (i, line) in title_lines.iter().enumerate() {
        drawer.draw(
            &mut surface,
            line,
            if i == 0 { 15.0 } else { 9.5 },
            i == 0,
            y,
            Align::Right(A4_W - MARGIN),
        );
        y -= if i == 0 { 22.0 } else { 15.0 };
    }
    y -= 8.0;

    let draw_header = |drawer: &mut Drawer, surface: &mut krilla::surface::Surface, y: f32| {
        for (c, h) in spec.headers.iter().enumerate() {
            drawer.draw(surface, h, 10.5, true, y, spec.cols[c].align());
        }
        y - 4.0
    };

    y -= 16.0;
    y = draw_header(&mut drawer, &mut surface, y);
    y -= row_h - 4.0;

    for row in rows {
        if y < MARGIN + 40.0 {
            // صفحه جدید: سرستون تکرار می‌شود (D16)
            surface.finish();
            page.finish();
            page = doc.start_page_with(PageSettings::from_wh(A4_W, A4_H).unwrap());
            surface = page.surface();
            page_no += 1;
            let mut yy = A4_H - MARGIN;
            yy = draw_header(&mut drawer, &mut surface, yy);
            y = yy - row_h + 4.0;
        }
        for (c, cell) in row.iter().enumerate() {
            if !cell.is_empty() {
                drawer.draw(&mut surface, cell, 9.5, false, y, spec.cols[c].align());
            }
        }
        y -= row_h;
    }
    if let Some(t) = totals {
        if y < MARGIN + 20.0 {
            surface.finish();
            page.finish();
            page = doc.start_page_with(PageSettings::from_wh(A4_W, A4_H).unwrap());
            surface = page.surface();
            page_no += 1;
            y = A4_H - MARGIN - 20.0;
        }
        y -= 6.0;
        for (c, cell) in t.iter().enumerate() {
            if !cell.is_empty() {
                drawer.draw(&mut surface, cell, 9.5, true, y, spec.cols[c].align());
            }
        }
    }
    // پانوشت
    drawer.draw(
        &mut surface,
        &format!("صفحه {}", to_persian_digits(&page_no.to_string())),
        8.0,
        false,
        MARGIN,
        Align::Left(MARGIN),
    );

    surface.finish();
    page.finish();
    doc.finish().map_err(|e| e.to_string())
}

/// نمونه PDF گردش حساب بانکی (۴۷ تراکنش، سربرگ + جدول RTL + جمع پایان)
pub fn bank_statement_pdf(ds: &SampleDataset) -> Result<Vec<u8>, String> {
    let mut sum_dep = 0i64;
    let mut sum_wdr = 0i64;
    let rows: Vec<Vec<String>> = ds
        .bank
        .iter()
        .map(|b: &BankTxn| {
            sum_dep += b.deposit;
            sum_wdr += b.withdrawal;
            vec![
                b.date.to_persian_string(),
                b.desc.clone(),
                if b.deposit > 0 {
                    format_number(b.deposit, true)
                } else {
                    String::new()
                },
                if b.withdrawal > 0 {
                    format_number(b.withdrawal, true)
                } else {
                    String::new()
                },
                b.reference.clone().unwrap_or_default(),
            ]
        })
        .collect();
    let title = vec![
        "بانک نمونه سامان — شعبه مرکزی".to_string(),
        "گردش حساب جاری ۱۱۰۵۶۷۸۹۰۱۲۳۴۵۶۷۸۹ — دوره: آذر ۱۴۰۵".to_string(),
    ];
    let totals = vec![
        String::new(),
        "جمع کل دوره".to_string(),
        format_number(sum_dep, true),
        format_number(sum_wdr, true),
        String::new(),
    ];
    render_pdf(&title, &bank_cols(), rows, Some(totals))
}

/// نمونه PDF دفتر حسابداری (۳۴ ثبت، بدون ستون مرجع — چیدمان متفاوت برای استنتاج ستون)
pub fn ledger_pdf(ds: &SampleDataset) -> Result<Vec<u8>, String> {
    let rows: Vec<Vec<String>> = ds
        .ledger
        .iter()
        .map(|l: &LedgerEntry| {
            vec![
                l.date.to_persian_string(),
                l.doc_no.clone().unwrap_or_default(),
                l.desc.clone(),
                if l.debit > 0 {
                    format_number(l.debit, true)
                } else {
                    String::new()
                },
                if l.credit > 0 {
                    format_number(l.credit, true)
                } else {
                    String::new()
                },
            ]
        })
        .collect();
    let title = vec![
        "شرکت نمونه پارس داده".to_string(),
        "گزارش دفتر معین حساب بانک — آذر ۱۴۰۵".to_string(),
    ];
    render_pdf(&title, &ledger_cols(), rows, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::dataset;

    #[test]
    fn test_bank_pdf_not_empty_and_valid() {
        let pdf = bank_statement_pdf(&dataset()).expect("ساخت PDF بانک");
        assert!(pdf.starts_with(b"%PDF"));
        assert!(pdf.len() > 10_000, "حجم غیرعادی: {}", pdf.len());
    }

    #[test]
    fn test_ledger_pdf_not_empty_and_valid() {
        let pdf = ledger_pdf(&dataset()).expect("ساخت PDF دفتر");
        assert!(pdf.starts_with(b"%PDF"));
        assert!(pdf.len() > 5_000);
    }
}

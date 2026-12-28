//! خروجی فایل اسکن‌شده به Excel و PDF — با جمع‌ها و ستون وضعیت (موج ۲ب).
//!
//! خواستهٔ کاربر: «خروجی گرفتن اکسل یا PDF از اطلاعات اسکن‌شده که جمع اطلاعات را هم نمایش دهد».

use std::path::Path;

use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Workbook};
use serde::Serialize;

use crate::pdf::writer::{
    pdf_bold, pdf_line, render_pdf_lines, PDF_AMBER, PDF_BLUE, PDF_DARK, PDF_GRAY, PDF_GREEN,
    PDF_RED,
};
use crate::persian::{format_number, to_persian_digits};
use crate::scan::{ScannedFile, ScannedRow, Severity};

/// یک ردیف جدول خروجی (مشترک بین Excel و PDF)
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ExportRow {
    pub row_no: String,
    pub date: String,
    pub desc: String,
    pub credit: Option<i64>,
    pub debit: Option<i64>,
    pub reference: String,
    pub doc_no: String,
    pub balance: Option<i64>,
    pub account: String,
    pub status: &'static str,
    pub issues: String,
    pub edited: bool,
    pub included: bool,
}

fn severity_label(row: &ScannedRow) -> (&'static str, (u8, u8, u8)) {
    match row.worst() {
        Some(Severity::Red) => ("قرمز — باید اصلاح شود", PDF_RED),
        Some(Severity::Amber) => ("کهربا — نیازمند بازبینی", PDF_AMBER),
        Some(Severity::Blue) => ("آبی — اطلاع", PDF_BLUE),
        None => ("سالم", PDF_GREEN),
    }
}

/// ردیف‌های داده برای خروجی (همهٔ ردیف‌ها، حتی نامعتبر)
pub fn export_rows(file: &ScannedFile) -> Vec<ExportRow> {
    file.rows
        .iter()
        .map(|row| {
            let (status, _) = severity_label(row);
            // مبلغ مؤثر: در چیدمان دو ستونه فقط سلول پرشده؛ صفر → خالی؛ صفر → خالی
            let eff = crate::scan::effective_amounts(row, file.overrides.positive_is_debit);
            let nz = |v: i64| if v == 0 { None } else { Some(v) };
            let (credit, debit) = if row.single.is_some() {
                (eff.and_then(|e| nz(e.0)), eff.and_then(|e| nz(e.1)))
            } else {
                (
                    if row.credit.is_empty() {
                        None
                    } else {
                        eff.and_then(|e| nz(e.0))
                    },
                    if row.debit.is_empty() {
                        None
                    } else {
                        eff.and_then(|e| nz(e.1))
                    },
                )
            };
            ExportRow {
                row_no: to_persian_digits(&(row.index + 1).to_string()),
                date: row
                    .date
                    .date
                    .map(|d| d.to_persian_string())
                    .unwrap_or_else(|| row.date.raw.clone()),
                desc: row.desc.clone(),
                credit,
                debit,
                reference: row.reference.clone().unwrap_or_default(),
                doc_no: row.doc_no.clone().unwrap_or_default(),
                balance: row.balance,
                account: row.account.clone().unwrap_or_default(),
                status,
                issues: row
                    .issues
                    .iter()
                    .map(|i| i.message.clone())
                    .collect::<Vec<_>>()
                    .join("؛ "),
                edited: row.edited,
                included: row.included,
            }
        })
        .collect()
}

fn headers(file: &ScannedFile) -> Vec<String> {
    let (c, d) = (file.kind.credit_label(), file.kind.debit_label());
    [
        "ردیف",
        "تاریخ",
        "شرح",
        c,
        d,
        "شماره مرجع",
        "شماره سند",
        "مانده",
        "کد حساب",
        "وضعیت",
        "توضیح",
        "ویرایش‌شده",
        "در مغایرت‌گیری",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

/// خروجی Excel: برگهٔ داده، برگهٔ پرچم‌ها، برگهٔ جمع‌ها
pub fn export_scanned_xlsx(path: &Path, file: &ScannedFile) -> Result<(), String> {
    let mut wb = Workbook::new();
    let rows = export_rows(file);
    let headers = headers(file);
    // --- برگهٔ داده
    {
        let ws = wb.add_worksheet();
        ws.set_name("داده").map(|_| ()).map_err(|e| e.to_string())?;
        ws.set_right_to_left(true);
        let hf = Format::new()
            .set_bold()
            .set_font_color("#FFFFFF")
            .set_background_color("#0F6FA8")
            .set_align(FormatAlign::Center)
            .set_border(FormatBorder::Thin);
        let nf = Format::new().set_num_format("#,##0");
        let tf = Format::new();
        let red = Format::new().set_font_color("#A40E26");
        let amber = Format::new().set_font_color("#7A4B00");
        for (c, h) in headers.iter().enumerate() {
            ws.write_with_format(0, c as u16, h.as_str(), &hf)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            ws.set_column_width(c as u16, 16)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
        }
        let write_num = |ws: &mut rust_xlsxwriter::Worksheet,
                         r: u32,
                         c: u16,
                         v: Option<i64>|
         -> Result<(), String> {
            match v {
                Some(x) => ws
                    .write_with_format(r, c, x as f64, &nf)
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                None => ws
                    .write_with_format(r, c, "", &tf)
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
            }
        };
        for (i, row) in rows.iter().enumerate() {
            let r = (i + 1) as u32;
            let fmt = match file.rows[i].worst() {
                Some(Severity::Red) => &red,
                Some(Severity::Amber) => &amber,
                _ => &tf,
            };
            ws.write_with_format(r, 0, row.row_no.as_str(), &tf)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            ws.write_with_format(r, 1, row.date.as_str(), &tf)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            ws.write_with_format(r, 2, row.desc.as_str(), &tf)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            write_num(ws, r, 3, row.credit)?;
            write_num(ws, r, 4, row.debit)?;
            ws.write_with_format(r, 5, row.reference.as_str(), &tf)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            ws.write_with_format(r, 6, row.doc_no.as_str(), &tf)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            write_num(ws, r, 7, row.balance)?;
            ws.write_with_format(r, 8, row.account.as_str(), &tf)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            ws.write_with_format(r, 9, row.status, fmt)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            ws.write_with_format(r, 10, row.issues.as_str(), fmt)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            ws.write_with_format(r, 11, if row.edited { "بله" } else { "" }, &tf)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            ws.write_with_format(r, 12, if row.included { "بله" } else { "خیر" }, &tf)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
        }
        // ردیف جمع
        let gr = (rows.len() + 2) as u32;
        let bf = Format::new().set_bold();
        ws.write_with_format(gr, 2, "جمع ردیف‌های آماده", &bf)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.write_with_format(gr, 3, file.totals.sum_credit as f64, &nf)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.write_with_format(gr, 4, file.totals.sum_debit as f64, &nf)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.set_freeze_panes(1, 0)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.autofilter(0, 0, rows.len() as u32, (headers.len() - 1) as u16)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
    }
    // --- برگهٔ پرچم‌ها
    {
        let ws = wb.add_worksheet();
        ws.set_name("پرچم‌ها")
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.set_right_to_left(true);
        let hf = Format::new()
            .set_bold()
            .set_font_color("#FFFFFF")
            .set_background_color("#0F6FA8")
            .set_align(FormatAlign::Center)
            .set_border(FormatBorder::Thin);
        let tf = Format::new();
        for (c, h) in ["ردیف", "شدت", "فیلد", "توضیح"].iter().enumerate() {
            ws.write_with_format(0, c as u16, *h, &hf)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            ws.set_column_width(c as u16, 40)
                .map(|_| ())
                .map_err(|e| e.to_string())?;
        }
        let mut r = 1u32;
        for (i, row) in file.rows.iter().enumerate() {
            for is in &row.issues {
                ws.write_with_format(r, 0, rows[i].row_no.as_str(), &tf)
                    .map(|_| ())
                    .map(|_| ())
                    .map_err(|e| e.to_string())?;
                ws.write_with_format(r, 1, is.severity.label_fa(), &tf)
                    .map(|_| ())
                    .map(|_| ())
                    .map_err(|e| e.to_string())?;
                ws.write_with_format(r, 2, format!("{:?}", is.field), &tf)
                    .map(|_| ())
                    .map(|_| ())
                    .map_err(|e| e.to_string())?;
                ws.write_with_format(r, 3, is.message.as_str(), &tf)
                    .map(|_| ())
                    .map(|_| ())
                    .map_err(|e| e.to_string())?;
                r += 1;
            }
        }
    }
    // --- برگهٔ جمع‌ها
    {
        let ws = wb.add_worksheet();
        ws.set_name("جمع‌ها")
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.set_right_to_left(true);
        let bf = Format::new().set_bold();
        let nf = Format::new().set_num_format("#,##0");
        let t = &file.totals;
        let items: Vec<(&str, String)> = vec![
            ("نام فایل", file.file_name.clone()),
            ("نوع", file.kind.label_fa().to_string()),
            ("فرمت فایل", file.format.label_fa().to_string()),
            ("فرمت تاریخ", file.date_style.label_fa().to_string()),
            ("تعداد ردیف‌ها", to_persian_digits(&t.rows.to_string())),
            (
                "ردیف‌های در مغایرت‌گیری",
                to_persian_digits(&t.included.to_string()),
            ),
            ("ردیف‌های آماده", to_persian_digits(&t.ready.to_string())),
            ("ردیف‌های قرمز", to_persian_digits(&t.red_rows.to_string())),
            (
                "ردیف‌های کهربا",
                to_persian_digits(&t.amber_rows.to_string()),
            ),
            (
                "ردیف‌های ویرایش‌شده",
                to_persian_digits(&t.edited_rows.to_string()),
            ),
            ("جمع‌ها", String::new()),
        ];
        for (i, (k, v)) in items.iter().enumerate() {
            ws.write_with_format(i as u32, 0, *k, &bf)
                .map(|_| ())
                .map(|_| ())
                .map_err(|e| e.to_string())?;
            ws.write_with_format(i as u32, 1, v.as_str(), &Format::new())
                .map(|_| ())
                .map(|_| ())
                .map_err(|e| e.to_string())?;
        }
        ws.set_column_width(1, 30)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        let base = items.len() as u32;
        ws.write_with_format(base, 0, file.kind.credit_label(), &bf)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.write_with_format(base, 1, t.sum_credit as f64, &nf)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.write_with_format(base + 1, 0, file.kind.debit_label(), &bf)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.write_with_format(base + 1, 1, t.sum_debit as f64, &nf)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.write_with_format(
            base + 2,
            0,
            format!("تعداد {}", file.kind.credit_label()),
            &bf,
        )
        .map(|_| ())
        .map_err(|e| e.to_string())?;
        ws.write_with_format(base + 2, 1, t.count_credit as f64, &nf)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
        ws.write_with_format(
            base + 3,
            0,
            format!("تعداد {}", file.kind.debit_label()),
            &bf,
        )
        .map(|_| ())
        .map_err(|e| e.to_string())?;
        ws.write_with_format(base + 3, 1, t.count_debit as f64, &nf)
            .map(|_| ())
            .map_err(|e| e.to_string())?;
    }
    wb.save(path).map_err(|e| e.to_string())
}

/// خروجی PDF: جدول ردیف‌ها با وضعیت رنگی + جمع‌ها
pub fn export_scanned_pdf(path: &Path, file: &ScannedFile) -> Result<(), String> {
    let rows = export_rows(file);
    let mut lines: Vec<crate::pdf::writer::PdfLine> = Vec::new();
    lines.push(pdf_bold(
        format!("خروجی فایل اسکن‌شده — {}", file.kind.label_fa()),
        15.0,
        PDF_DARK,
    ));
    lines.push(pdf_line(file.file_name.clone(), 10.0, PDF_GRAY));
    lines.push(pdf_line(
        format!(
            "فرمت: {} — فرمت تاریخ: {}",
            file.format.label_fa(),
            file.date_style.label_fa()
        ),
        9.0,
        PDF_GRAY,
    ));
    lines.push(pdf_bold("جمع‌ها (ردیف‌های آماده)", 12.0, PDF_DARK).sp(6.0));
    let t = &file.totals;
    lines.push(pdf_line(
        format!(
            "ردیف‌ها: {} — در مغایرت‌گیری: {} — آماده: {} — قرمز: {} — کهربا: {} — ویرایش‌شده: {}",
            to_persian_digits(&t.rows.to_string()),
            to_persian_digits(&t.included.to_string()),
            to_persian_digits(&t.ready.to_string()),
            to_persian_digits(&t.red_rows.to_string()),
            to_persian_digits(&t.amber_rows.to_string()),
            to_persian_digits(&t.edited_rows.to_string())
        ),
        9.0,
        PDF_DARK,
    ));
    lines.push(
        pdf_line(
            format!(
                "جمع {}: {} ریال",
                file.kind.credit_label(),
                format_number(t.sum_credit, true)
            ),
            10.0,
            PDF_GREEN,
        )
        .sp(2.0),
    );
    lines.push(
        pdf_line(
            format!(
                "جمع {}: {} ریال",
                file.kind.debit_label(),
                format_number(t.sum_debit, true)
            ),
            10.0,
            PDF_RED,
        )
        .sp(0.0),
    );
    lines.push(pdf_bold("ردیف‌ها", 12.0, PDF_DARK).sp(8.0));
    for (i, row) in rows.iter().enumerate() {
        let (_, color) = severity_label(&file.rows[i]);
        let cr = row
            .credit
            .map(|v| format_number(v, true))
            .unwrap_or_else(|| "—".into());
        let dr = row
            .debit
            .map(|v| format_number(v, true))
            .unwrap_or_else(|| "—".into());
        let line = format!(
            "ردیف {} | {} | {} | {} | {} | {}",
            row.row_no,
            row.date,
            row.desc,
            cr,
            dr,
            if row.issues.is_empty() {
                String::new()
            } else {
                format!("⚠ {}", row.issues)
            }
        );
        lines.push(pdf_line(line, 8.0, color));
    }
    lines.push(pdf_bold("پرچم‌ها", 12.0, PDF_DARK).sp(8.0));
    let mut any = false;
    for (i, row) in file.rows.iter().enumerate() {
        for is in &row.issues {
            any = true;
            lines.push(pdf_line(
                format!(
                    "ردیف {} — {} — {}",
                    rows[i].row_no,
                    is.severity.label_fa(),
                    is.message
                ),
                8.5,
                match is.severity {
                    Severity::Red => PDF_RED,
                    Severity::Amber => PDF_AMBER,
                    Severity::Blue => PDF_BLUE,
                },
            ));
        }
    }
    if !any {
        lines.push(pdf_line("هیچ پرچمی نیست.", 9.0, PDF_GREEN));
    }
    render_pdf_lines(
        path,
        &lines.iter().map(|l| l.clone().into()).collect::<Vec<_>>(),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{scan_bytes, SourceKind};

    fn sample() -> ScannedFile {
        let csv = "تاریخ,شرح,واریز,برداشت,مانده\n\
                   ۱۴۰۳/۰۵/۱۲,واریز کارتخوان ۱۲۳۴۵۶,۵٬۰۰۰٬۰۰۰,,۵٬۰۰۰٬۰۰۰\n\
                   ۱۴۰۳-05-13,برداشت چک,,۴.000.000,۱٬۰۰۰٬۰۰۰\n\
                   ۱۴۰۳/۱۳/۴۵,تاریخ خراب,۵۰۰,,۱٬۰۰۱٬۵۰۰\n\
                   ۱۴۰۳/۰۵/۱۶,بدون مبلغ,,,\n";
        scan_bytes(SourceKind::Bank, csv.as_bytes(), "bank.csv").expect("scan")
    }

    #[test]
    fn export_rows_carry_totals_and_status() {
        let f = sample();
        let rows = export_rows(&f);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].credit, Some(5_000_000));
        assert_eq!(rows[1].debit, Some(4_000_000));
        assert_eq!(rows[0].date, "۱۴۰۳/۰۵/۱۲");
        assert!(rows[2].status.starts_with("قرمز"));
        assert!(!rows[2].issues.is_empty());
        // جمع‌ها فقط ردیف‌های آماده را می‌شمارند (ردیف تاریخ‌خراب و بدون‌مبلغ قرمزند)
        assert_eq!(f.totals.ready, 2);
        assert_eq!(f.totals.sum_credit, 5_000_000);
        assert_eq!(f.totals.sum_debit, 4_000_000);
    }

    #[test]
    fn xlsx_and_pdf_exports_write_valid_files() {
        let f = sample();
        let dir = std::env::temp_dir().join(format!("mghb-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let x = dir.join("scan.xlsx");
        export_scanned_xlsx(&x, &f).expect("xlsx");
        let xb = std::fs::read(&x).unwrap();
        assert!(xb.starts_with(b"PK"), "xlsx باید یک آرشیو ZIP باشد");
        assert!(xb.len() > 3_000);
        let p = dir.join("scan.pdf");
        export_scanned_pdf(&p, &f).expect("pdf");
        let pb = std::fs::read(&p).unwrap();
        assert!(pb.starts_with(b"%PDF"), "PDF باید با %PDF شروع شود");
        assert!(pb.len() > 5_000, "PDF باید فونت تعبیه‌شده داشته باشد");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

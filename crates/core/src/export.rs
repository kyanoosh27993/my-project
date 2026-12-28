//! خروجی‌های استاندارد: Excel راست‌به‌چپ، CSV (UTF-8 + BOM، مصوبه D10)، HTML آماده چاپ.
//!
//! «چاپ مستقیم»: فایل HTML با چاپگر سیستم باز می‌شود؛ «Microsoft Print to PDF» مسیر PDF است.

use rust_xlsxwriter::{Format, FormatAlign, Workbook};
use std::path::Path;

use crate::models::{MatchKind, SuggestKind};
use crate::persian::{format_number, to_persian_digits};
use crate::project::Project;

// ---------- CSV ----------

/// CSV استاندارد با BOM (سازگار با اکسل) و ارقام ASCII
pub fn csv_bytes(headers: &[&str], rows: &[Vec<String>]) -> Vec<u8> {
    let mut wtr = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_writer(Vec::new());
    wtr.write_record(headers).ok();
    for r in rows {
        wtr.write_record(r).ok();
    }
    let mut out = vec![0xEF, 0xBB, 0xBF];
    out.extend_from_slice(&wtr.into_inner().unwrap_or_default());
    out
}

fn match_rows(project: &Project) -> Vec<Vec<String>> {
    let result = project.result.as_ref();
    let Some(result) = result else {
        return Vec::new();
    };
    result
        .matches
        .iter()
        .map(|m| {
            let b = m.bank_ids.first().map(|i| &project.bank_txns[*i]);
            let l = m.ledger_ids.first().map(|i| &project.ledger_entries[*i]);
            vec![
                m.kind.label_fa().to_string(),
                b.map(|b| b.date.to_string()).unwrap_or_default(),
                b.map(|b| b.desc.clone()).unwrap_or_default(),
                format_number(m.amount_bank, false),
                l.map(|l| l.date.to_string()).unwrap_or_default(),
                l.map(|l| l.desc.clone()).unwrap_or_default(),
                format_number(m.amount_ledger, false),
                format_number(m.amount_diff, false),
                format!("{}", m.confidence),
                m.evidence.join(" | "),
            ]
        })
        .collect()
}

fn unmatched_bank_rows(project: &Project) -> Vec<Vec<String>> {
    project
        .result
        .as_ref()
        .map(|r| {
            r.unmatched_bank
                .iter()
                .map(|b| {
                    vec![
                        b.date.to_string(),
                        b.desc.clone(),
                        format_number(b.deposit, false),
                        format_number(b.withdrawal, false),
                        b.reference.clone().unwrap_or_default(),
                        b.warnings.join(" | "),
                    ]
                })
                .collect()
        })
        .unwrap_or_default()
}

fn unmatched_ledger_rows(project: &Project) -> Vec<Vec<String>> {
    project
        .result
        .as_ref()
        .map(|r| {
            r.unmatched_ledger
                .iter()
                .map(|l| {
                    vec![
                        l.date.to_string(),
                        l.doc_no.clone().unwrap_or_default(),
                        l.desc.clone(),
                        format_number(l.debit, false),
                        format_number(l.credit, false),
                        l.account.clone().unwrap_or_default(),
                    ]
                })
                .collect()
        })
        .unwrap_or_default()
}

fn suggestion_rows(project: &Project) -> Vec<Vec<String>> {
    project
        .suggestions
        .iter()
        .map(|s| {
            vec![
                s.doc_no.clone(),
                s.kind.label_fa().to_string(),
                s.date.to_string(),
                s.desc.clone(),
                s.debit_account.clone(),
                s.credit_account.clone(),
                format_number(s.amount, false),
                s.source.clone(),
                format!("{}", s.confidence),
                s.evidence.join(" | "),
            ]
        })
        .collect()
}

/// خروجی کامل CSV در پوشه خروجی — فهرست فایل‌های ساخته‌شده برمی‌گردد
pub fn export_csv_all(dir: &Path, project: &Project) -> Result<Vec<std::path::PathBuf>, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut written = Vec::new();
    let specs: Vec<(&str, Vec<&str>, Vec<Vec<String>>)> = vec![
        (
            "matches.csv",
            vec![
                "نوع تطبیق",
                "تاریخ بانک",
                "شرح بانک",
                "مبلغ بانک (ریال)",
                "تاریخ دفتر",
                "شرح دفتر",
                "مبلغ دفتر (ریال)",
                "اختلاف (ریال)",
                "اطمینان",
                "شواهد",
            ],
            match_rows(project),
        ),
        (
            "unmatched_bank.csv",
            vec![
                "تاریخ",
                "شرح",
                "واریز (ریال)",
                "برداشت (ریال)",
                "شماره مرجع",
                "هشدارها",
            ],
            unmatched_bank_rows(project),
        ),
        (
            "unmatched_ledger.csv",
            vec![
                "تاریخ",
                "شماره سند",
                "شرح",
                "بدهکار (ریال)",
                "بستانکار (ریال)",
                "حساب",
            ],
            unmatched_ledger_rows(project),
        ),
        (
            "suggested_entries.csv",
            vec![
                "شماره سند",
                "نوع",
                "تاریخ",
                "شرح",
                "حساب بدهکار",
                "حساب بستانکار",
                "مبلغ (ریال)",
                "منبع",
                "اطمینان",
                "شواهد",
            ],
            suggestion_rows(project),
        ),
    ];
    for (name, headers, rows) in specs {
        let path = dir.join(name);
        std::fs::write(&path, csv_bytes(&headers, &rows)).map_err(|e| e.to_string())?;
        written.push(path);
    }
    Ok(written)
}

// ---------- Excel ----------

fn header_format() -> Format {
    Format::new()
        .set_bold()
        .set_font_color("#FFFFFF")
        .set_background_color("#0F6FA8")
        .set_align(FormatAlign::Center)
        .set_border(FormatBorder::Thin)
}

fn num_format() -> Format {
    Format::new().set_num_format("#,##0")
}

use rust_xlsxwriter::FormatBorder;

fn write_sheet(
    ws: &mut rust_xlsxwriter::Worksheet,
    title: &str,
    headers: &[&str],
    rows: &[Vec<String>],
) -> Result<(), String> {
    ws.set_name(title).map_err(|e| e.to_string())?;
    ws.set_right_to_left(true);
    let hf = header_format();
    let nf = num_format();
    let tf = Format::new();
    for (c, h) in headers.iter().enumerate() {
        ws.write_with_format(0, c as u16, *h, &hf)
            .map_err(|e| e.to_string())?;
        ws.set_column_width(c as u16, 18)
            .map_err(|e| e.to_string())?;
    }
    for (r, row) in rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            if let Some(v) = parse_for_excel(cell) {
                ws.write_with_format((r + 1) as u32, c as u16, v, &nf)
                    .map_err(|e| e.to_string())?;
            } else {
                ws.write_with_format((r + 1) as u32, c as u16, cell.as_str(), &tf)
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    ws.set_freeze_panes(1, 0).map_err(|e| e.to_string())?;
    Ok(())
}

/// اگر رشته عدد خالص بود (با جداکننده هزارگان)، برای اکسل به عدد تبدیل می‌شود
fn parse_for_excel(s: &str) -> Option<i64> {
    let t = s.trim().replace(",", "").replace('\u{066C}', "");
    if t.is_empty() {
        return None;
    }
    let neg = t.starts_with('(') && t.ends_with(')');
    let body = t.trim_start_matches('(').trim_end_matches(')');
    if body.chars().all(|c| c.is_ascii_digit()) && !body.is_empty() {
        let v: i64 = body.parse().ok()?;
        Some(if neg { -v } else { v })
    } else {
        None
    }
}

/// خروجی Excel کامل با برگه‌های راست‌به‌چپ
pub fn export_xlsx(path: &Path, project: &Project) -> Result<(), String> {
    let s = project
        .result
        .as_ref()
        .map(|r| r.stats.clone())
        .ok_or_else(|| "هنوز مغایرت‌گیری اجرا نشده".to_string())?;
    let mut wb = Workbook::new();
    {
        let ws = wb.add_worksheet();
        let summary_rows: Vec<Vec<String>> = vec![
            vec!["شاخص".into(), "مقدار".into()],
            vec!["نام برنامه".into(), crate::APP_NAME_FA.into()],
            vec!["تعداد تراکنش‌های بانکی".into(), s.bank_total.to_string()],
            vec!["تعداد ثبت‌های دفتری".into(), s.ledger_total.to_string()],
            vec!["تطبیق با مرجع یکسان".into(), s.ref_exact.to_string()],
            vec!["تطبیق دقیق".into(), s.exact.to_string()],
            vec!["تطبیق تقریبی".into(), s.fuzzy.to_string()],
            vec!["مغایرت مبلغ".into(), s.amount_mismatch.to_string()],
            vec!["ثبت تجمیعی بانک↔دفتر".into(), s.aggregate_b2l.to_string()],
            vec!["ثبت تجمیعی دفتر↔بانک".into(), s.aggregate_l2b.to_string()],
            vec!["تراکنش بانکی بدون ثبت".into(), s.unmatched_bank.to_string()],
            vec![
                "واریز بدون ثبت (ریال)".into(),
                s.sum_unmatched_bank_deposit.to_string(),
            ],
            vec![
                "برداشت بدون ثبت (ریال)".into(),
                s.sum_unmatched_bank_withdrawal.to_string(),
            ],
            vec!["ثبت بی‌مبنای دفتری".into(), s.unmatched_ledger.to_string()],
            vec![
                "پوشش بانک (درصد)".into(),
                format!("{:.1}", s.bank_coverage_pct),
            ],
        ];
        write_sheet(ws, "خلاصه", &["شاخص", "مقدار"], &summary_rows[1..])?;
    }
    {
        let ws = wb.add_worksheet();
        write_sheet(
            ws,
            "تطبیق‌ها",
            &[
                "نوع تطبیق",
                "تاریخ بانک",
                "شرح بانک",
                "مبلغ بانک (ریال)",
                "تاریخ دفتر",
                "شرح دفتر",
                "مبلغ دفتر (ریال)",
                "اختلاف (ریال)",
                "اطمینان",
                "شواهد",
            ],
            &match_rows(project),
        )?;
    }
    {
        let ws = wb.add_worksheet();
        write_sheet(
            ws,
            "بانک بی‌ثبت",
            &[
                "تاریخ",
                "شرح",
                "واریز (ریال)",
                "برداشت (ریال)",
                "شماره مرجع",
                "هشدارها",
            ],
            &unmatched_bank_rows(project),
        )?;
    }
    {
        let ws = wb.add_worksheet();
        write_sheet(
            ws,
            "دفتر بی‌مبنا",
            &[
                "تاریخ",
                "شماره سند",
                "شرح",
                "بدهکار (ریال)",
                "بستانکار (ریال)",
                "حساب",
            ],
            &unmatched_ledger_rows(project),
        )?;
    }
    {
        let ws = wb.add_worksheet();
        write_sheet(
            ws,
            "سندهای پیشنهادی",
            &[
                "شماره سند",
                "نوع",
                "تاریخ",
                "شرح",
                "حساب بدهکار",
                "حساب بستانکار",
                "مبلغ (ریال)",
                "منبع",
                "اطمینان",
                "شواهد",
            ],
            &suggestion_rows(project),
        )?;
    }
    wb.save(path).map_err(|e| format!("ذخیره Excel: {e}"))
}

// ---------- HTML (چاپ مستقیم / چاپ به PDF) ----------

const FONT_WOFF2: &[u8] = include_bytes!("../../../assets/fonts/Vazirmatn-Regular.woff2");

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// گزارش HTML کامل RTL با فونت تعبیه‌شده و استایل چاپ (A4)
pub fn render_html(project: &Project) -> String {
    let b64 = b64_encode(FONT_WOFF2);
    let mut html = String::new();
    html.push_str("<!DOCTYPE html><html dir=\"rtl\" lang=\"fa\"><head><meta charset=\"utf-8\">");
    html.push_str("<title>گزارش مغایرت‌گیری هوشمند بانکی</title><style>");
    html.push_str("@font-face{font-family:'Vazirmatn';src:url(data:font/woff2;base64,");
    html.push_str(&b64);
    html.push_str(") format('woff2');}");
    html.push_str(
        r#"
*{box-sizing:border-box;font-family:'Vazirmatn',Tahoma,sans-serif;}
body{margin:0;padding:24px;background:#f4f6f8;color:#1a2733;line-height:1.7;}
.page{max-width:1000px;margin:0 auto;background:#fff;padding:28px;border-radius:10px;box-shadow:0 2px 8px rgba(0,0,0,.08);}
h1{font-size:20px;color:#0F6FA8;margin:0 0 4px;}
.sub{color:#5a6b7b;font-size:12px;margin-bottom:18px;}
.cards{display:flex;flex-wrap:wrap;gap:10px;margin:14px 0;}
.card{flex:1 1 150px;background:#eef4f9;border:1px solid #d3e2ef;border-radius:8px;padding:10px 14px;}
.card .v{font-size:16px;font-weight:bold;color:#0F6FA8;}
.card .t{font-size:11px;color:#5a6b7b;}
table{width:100%;border-collapse:collapse;margin:10px 0 22px;font-size:12px;}
th{background:#0F6FA8;color:#fff;padding:6px 8px;border:1px solid #0d618f;}
td{padding:5px 8px;border:1px solid #cfd8e0;vertical-align:top;}
tr:nth-child(even) td{background:#f6f9fc;}
td.num{white-space:nowrap;font-variant-numeric:tabular-nums;text-align:left;direction:ltr;}
.badge{display:inline-block;padding:1px 8px;border-radius:10px;font-size:11px;color:#fff;}
.k-exact{background:#2e7d32}.k-ref{background:#0F6FA8}.k-fuzzy{background:#f59f00}
.k-agg{background:#7048e8}.k-mis{background:#c92a2a}
.warn{color:#c92a2a;font-size:11px;}
h2{font-size:15px;color:#173d5c;border-right:4px solid #0F6FA8;padding-right:8px;margin:22px 0 8px;}
footer{margin-top:26px;font-size:10px;color:#8a97a3;text-align:center;}
@page{size:A4;margin:12mm;}
@media print{body{background:#fff;padding:0}.page{box-shadow:none;border-radius:0;padding:0;max-width:none}
table{page-break-inside:auto}tr{page-break-inside:avoid}h2{page-break-after:avoid}}
"#,
    );
    html.push_str("</style></head><body><div class=\"page\">");
    html.push_str("<h1>گزارش مغایرت‌گیری هوشمند بانکی</h1>");
    html.push_str(&format!(
        "<div class=\"sub\">پروژه: {} | تاریخ گزارش: {} | نسخه {}</div>",
        esc(&project.name),
        crate::jalali::today_jalali().to_persian_string(),
        to_persian_digits(crate::VERSION)
    ));

    let s = project
        .result
        .as_ref()
        .map(|r| r.stats.clone())
        .ok_or(())
        .ok();
    if let Some(s) = s {
        html.push_str(&format!(
            "<div class=\"cards\">{}{}{}{}{}{}</div>",
            card("تراکنش بانکی", &s.bank_total),
            card("ثبت دفتری", &s.ledger_total),
            card("تطبیق‌های دقیق", &(s.ref_exact + s.exact)),
            card("تطبیق تقریبی", &s.fuzzy),
            card("ثبت تجمیعی", &(s.aggregate_b2l + s.aggregate_l2b)),
            card("مغایرت مبلغ", &s.amount_mismatch),
        ));
        html.push_str(&format!(
            "<div class=\"cards\">{}{}{}</div>",
            card("بانک بدون ثبت", &s.unmatched_bank),
            card("دفتر بدون مبنا", &s.unmatched_ledger),
            card("پوشش بانک", &format!("{:.0}٪", s.bank_coverage_pct)),
        ));

        // جدول تطبیق‌ها
        html.push_str("<h2>ریز تطبیق‌ها</h2><table><tr><th>نوع</th><th>تاریخ بانک</th><th>شرح بانک</th><th>مبلغ (ریال)</th><th>تاریخ دفتر</th><th>شرح دفتر</th><th>اطمینان</th><th>شواهد</th></tr>");
        let result = project.result.as_ref().unwrap();
        for m in &result.matches {
            let b = m.bank_ids.first().map(|i| &project.bank_txns[*i]);
            let l = m.ledger_ids.first().map(|i| &project.ledger_entries[*i]);
            let cls = match m.kind {
                MatchKind::RefExact => "k-ref",
                MatchKind::Exact => "k-exact",
                MatchKind::Fuzzy => "k-fuzzy",
                MatchKind::AmountMismatch => "k-mis",
                _ => "k-agg",
            };
            let extra = if m.bank_ids.len() > 1 {
                format!(" ({} ردیف بانک)", m.bank_ids.len())
            } else if m.ledger_ids.len() > 1 {
                format!(" ({} ثبت دفتری)", m.ledger_ids.len())
            } else {
                String::new()
            };
            html.push_str(&format!(
                "<tr><td><span class=\"badge {cls}\">{}</span>{extra}</td><td>{}</td><td>{}</td><td class=\"num\">{}</td><td>{}</td><td>{}</td><td>{}٪</td><td>{}</td></tr>",
                esc(m.kind.label_fa()),
                b.map(|b| esc(&b.date.to_string())).unwrap_or_default(),
                b.map(|b| esc(&b.desc)).unwrap_or_default(),
                esc(&format_number(m.amount_bank, true)),
                l.map(|l| esc(&l.date.to_string())).unwrap_or_default(),
                l.map(|l| esc(&l.desc)).unwrap_or_default(),
                to_persian_digits(&m.confidence.to_string()),
                esc(&m.evidence.join(" | "))
            ));
        }
        html.push_str("</table>");

        // باز بانک
        html.push_str("<h2>تراکنش‌های بانکی بدون ثبت دفتری (نیازمند ثبت)</h2><table><tr><th>تاریخ</th><th>شرح</th><th>واریز (ریال)</th><th>برداشت (ریال)</th><th>مرجع</th></tr>");
        for b in &result.unmatched_bank {
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td><td>{}</td></tr>",
                esc(&b.date.to_string()),
                esc(&b.desc),
                esc(&format_number(b.deposit, true)),
                esc(&format_number(b.withdrawal, true)),
                esc(b.reference.as_deref().unwrap_or("—"))
            ));
        }
        html.push_str("</table>");

        // باز دفتر
        html.push_str("<h2>ثبت‌های دفتری بدون مبنای بانکی (نیازمند بررسی)</h2><table><tr><th>تاریخ</th><th>شماره سند</th><th>شرح</th><th>بدهکار (ریال)</th><th>بستانکار (ریال)</th></tr>");
        for l in &result.unmatched_ledger {
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"num\">{}</td><td class=\"num\">{}</td></tr>",
                esc(&l.date.to_string()),
                esc(l.doc_no.as_deref().unwrap_or("—")),
                esc(&l.desc),
                esc(&format_number(l.debit, true)),
                esc(&format_number(l.credit, true))
            ));
        }
        html.push_str("</table>");
    }

    // سندهای پیشنهادی
    html.push_str("<h2>سندهای پیشنهادی (ثبت‌های مو‌به‌مو برای رفع مغایرت)</h2><table><tr><th>شماره</th><th>نوع</th><th>تاریخ</th><th>شرح</th><th>حساب بدهکار</th><th>حساب بستانکار</th><th>مبلغ (ریال)</th><th>منبع</th></tr>");
    for s in &project.suggestions {
        html.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}<br><span class=\"warn\">{}</span></td><td>{}</td><td>{}</td><td class=\"num\">{}</td><td>{}</td></tr>",
            esc(&s.doc_no),
            esc(s.kind.label_fa()),
            esc(&s.date.to_string()),
            esc(&s.desc),
            esc(&s.evidence.join(" | ")),
            esc(&s.debit_account),
            esc(&s.credit_account),
            esc(&format_number(s.amount, true)),
            esc(&s.source)
        ));
    }
    html.push_str("</table>");
    html.push_str(&format!(
        "<footer>{} — اجرای کاملاً آفلاین؛ تمام شواهد در همین گزارش مستند است.</footer>",
        crate::APP_NAME_FA
    ));
    html.push_str("</div></body></html>");
    html
}

fn card(title: &str, value: &impl std::fmt::Display) -> String {
    format!(
        "<div class=\"card\"><div class=\"v\">{}</div><div class=\"t\">{}</div></div>",
        to_persian_digits(&value.to_string()),
        esc(title)
    )
}

/// کدگذاری base64 استاندارد بدون وابستگی خارجی
fn b64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[((n >> 18) & 63) as usize]);
        out.push(TABLE[((n >> 12) & 63) as usize]);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize]
        } else {
            b'='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize]
        } else {
            b'='
        });
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn write_html(path: &Path, project: &Project) -> Result<(), String> {
    std::fs::write(path, render_html(project)).map_err(|e| e.to_string())
}

#[allow(dead_code)]
fn _unused_kind(k: SuggestKind) -> &'static str {
    k.label_fa()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_csv_bom_and_content() {
        let bytes = csv_bytes(
            &["تاریخ", "شرح"],
            &[vec!["1405/09/01".into(), "واریز".into()]],
        );
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
        let text = String::from_utf8_lossy(&bytes[3..]);
        assert!(text.contains("تاریخ"));
        assert!(text.contains("واریز"));
    }

    #[test]
    fn test_html_contains_font_and_rtl() {
        let ds = crate::sample::dataset();
        let mut p = Project::new("تست");
        p.bank_txns = ds.bank;
        p.ledger_entries = ds.ledger;
        let cfg = p.config.clone();
        p.result = Some(crate::matching::reconcile(
            &p.bank_txns,
            &p.ledger_entries,
            &cfg,
        ));
        p.suggestions = crate::suggest::suggest_entries(
            p.result.as_ref().unwrap(),
            &crate::suggest::default_rules(),
            &p.bank_txns,
            &p.ledger_entries,
        );
        let html = render_html(&p);
        assert!(html.contains("dir=\"rtl\""));
        assert!(html.contains("@font-face"));
        assert!(html.contains("سندهای پیشنهادی"));
        assert!(html.contains("ثبت تجمیعی"));
        assert!(FONT_WOFF2.len() > 30_000);
    }
}

//! خط فرمان «مغایرت‌گیری هوشمند بانکی» — تست بیرونی برنامه و استفاده پیشرفته.
//!
//! نکته ویندوز: برای نمایش درست فارسی، `chcp 65001` را اجرا کنید.

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use mghb_core::import::{import_bank, import_ledger};
use mghb_core::matching::{reconcile, MatchConfig};
use mghb_core::persian::{format_number, to_persian_digits};
use mghb_core::report::summary_text;
use mghb_core::suggest::{default_rules, suggest_entries};

#[derive(Parser)]
#[command(
    name = "mghb",
    version,
    about = "مغایرت‌گیری هوشمند بانکی — موتور تطبیق گردش حساب بانکی با دفاتر حسابداری"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// تولید فایل‌های نمونه واقع‌نما (بانک + دفتر، شامل PDF فارسی) برای آزمایش
    MakeSamples {
        #[arg(long, default_value = "samples")]
        out: String,
    },
    /// نمایش استنتاج ستون‌ها و کدگذاری یک فایل (بدون مغایرت‌گیری)
    Inspect {
        file: String,
        #[arg(long, default_value = "bank")]
        kind: String,
    },
    /// اجرای کامل مغایرت‌گیری روی دو فایل و تولید گزارش‌ها
    Run {
        #[arg(long)]
        bank: String,
        #[arg(long)]
        ledger: String,
        #[arg(long, default_value = "out")]
        out: String,
        #[arg(long)]
        json: Option<String>,
        #[arg(long)]
        window: Option<i32>,
        #[arg(long)]
        back: Option<i32>,
        #[arg(long)]
        tolerance: Option<i64>,
    },
}

fn make_samples(out: &str) -> Result<(), String> {
    let dir = Path::new(out);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let ds = mghb_core::sample::dataset();

    use rust_xlsxwriter::Workbook;
    let mut wb = Workbook::new();
    {
        let ws = wb.add_worksheet();
        ws.set_right_to_left(true);
        for (c, h) in ["تاریخ", "شرح", "واریز", "برداشت", "شماره پیگیری"]
            .iter()
            .enumerate()
        {
            ws.write(0, c as u16, *h).map_err(|e| e.to_string())?;
            ws.set_column_width(c as u16, 22)
                .map_err(|e| e.to_string())?;
        }
        for (r, b) in ds.bank.iter().enumerate() {
            ws.write((r + 1) as u32, 0, b.date.to_string())
                .map_err(|e| e.to_string())?;
            ws.write((r + 1) as u32, 1, &b.desc)
                .map_err(|e| e.to_string())?;
            ws.write((r + 1) as u32, 2, b.deposit)
                .map_err(|e| e.to_string())?;
            ws.write((r + 1) as u32, 3, b.withdrawal)
                .map_err(|e| e.to_string())?;
            if let Some(rf) = &b.reference {
                ws.write((r + 1) as u32, 4, rf).map_err(|e| e.to_string())?;
            }
        }
    }
    let bank_xlsx = dir.join("bank_statement.xlsx");
    wb.save(&bank_xlsx).map_err(|e| e.to_string())?;

    let mut wb = Workbook::new();
    {
        let ws = wb.add_worksheet();
        ws.set_right_to_left(true);
        for (c, h) in ["تاریخ سند", "شماره سند", "شرح سند", "بدهکار", "بستانکار"]
            .iter()
            .enumerate()
        {
            ws.write(0, c as u16, *h).map_err(|e| e.to_string())?;
            ws.set_column_width(c as u16, 26)
                .map_err(|e| e.to_string())?;
        }
        for (r, l) in ds.ledger.iter().enumerate() {
            ws.write((r + 1) as u32, 0, l.date.to_string())
                .map_err(|e| e.to_string())?;
            if let Some(doc) = &l.doc_no {
                ws.write((r + 1) as u32, 1, doc)
                    .map_err(|e| e.to_string())?;
            }
            ws.write((r + 1) as u32, 2, &l.desc)
                .map_err(|e| e.to_string())?;
            ws.write((r + 1) as u32, 3, l.debit)
                .map_err(|e| e.to_string())?;
            ws.write((r + 1) as u32, 4, l.credit)
                .map_err(|e| e.to_string())?;
        }
    }
    let ledger_xlsx = dir.join("ledger.xlsx");
    wb.save(&ledger_xlsx).map_err(|e| e.to_string())?;

    // CSV با BOM (UTF-8)
    let mut csv = String::from("تاریخ,شرح,واریز,برداشت,شماره پیگیری\n");
    for b in &ds.bank {
        csv.push_str(&format!(
            "{},{},{},{},{}\n",
            b.date,
            b.desc,
            b.deposit,
            b.withdrawal,
            b.reference.clone().unwrap_or_default()
        ));
    }
    let bank_csv = dir.join("bank_statement.csv");
    std::fs::write(&bank_csv, format!("\u{feff}{csv}")).map_err(|e| e.to_string())?;

    // CP1256 (نمونه خروجی نرم‌افزارهای قدیمی حسابداری)
    let (bytes, _, _) = encoding_rs::WINDOWS_1256.encode(&csv);
    let cp1256 = dir.join("bank_statement_windows1256.csv");
    std::fs::write(&cp1256, bytes).map_err(|e| e.to_string())?;

    // PDF فارسی (بانک + دفتر) — همان داده با چیدمان گردش حساب واقعی (موج ۶)
    let bank_pdf = dir.join("bank_statement.pdf");
    let pdf_bytes = mghb_core::pdf::sample_pdf::bank_statement_pdf(&ds)?;
    std::fs::write(&bank_pdf, pdf_bytes).map_err(|e| e.to_string())?;
    let ledger_pdf = dir.join("ledger.pdf");
    let pdf_bytes = mghb_core::pdf::sample_pdf::ledger_pdf(&ds)?;
    std::fs::write(&ledger_pdf, pdf_bytes).map_err(|e| e.to_string())?;

    println!("فایل‌های نمونه ساخته شد:");
    for p in [
        bank_xlsx,
        ledger_xlsx,
        bank_csv,
        cp1256,
        bank_pdf,
        ledger_pdf,
    ] {
        println!("  {}", p.display());
    }
    Ok(())
}

fn inspect(file: &str, kind: &str) -> Result<(), String> {
    let path = PathBuf::from(file);
    let parsed_bank = if kind == "ledger" {
        None
    } else {
        Some(import_bank(&path).map_err(|e| e.to_string())?)
    };
    if let Some(b) = parsed_bank {
        print_report(
            &b.mapping,
            &b.warnings,
            &b.encoding,
            &b.delimiter,
            &b.source_file,
            b.txns.len(),
            b.skipped_rows,
        );
        return Ok(());
    }
    let l = import_ledger(&path).map_err(|e| e.to_string())?;
    print_report(
        &l.mapping,
        &l.warnings,
        &l.encoding,
        &l.delimiter,
        &l.source_file,
        l.entries.len(),
        l.skipped_rows,
    );
    Ok(())
}

fn print_report(
    mapping: &mghb_core::import::ColumnMapping,
    warnings: &[String],
    encoding: &Option<mghb_core::encoding::Encoding>,
    delimiter: &Option<char>,
    source: &str,
    rows: usize,
    skipped: usize,
) {
    println!("── تحلیل فایل: {source} ──");
    if let Some(e) = encoding {
        println!("کدگذاری: {}", e.label_fa());
    } else if source.to_lowercase().ends_with(".pdf") {
        println!("منبع: PDF (استخراج جدول با موتور داخلی)");
    }
    if let Some(d) = delimiter {
        println!("جداکننده: {d:?}");
    }
    println!(
        "ردیف سرستون: {}",
        mapping
            .header_row
            .map(|r| to_persian_digits(&(r + 1).to_string()))
            .unwrap_or_else(|| "یافت نشد (استنتاج از محتوا)".into())
    );
    let name = |c: Option<usize>| c.map(|c| (c + 1).to_string()).unwrap_or_else(|| "—".into());
    println!("نقشه ستون‌ها (شماره ستون):");
    println!("  تاریخ: {} | شرح: {} | واریز/بستانکار: {} | برداشت/بدهکار: {} | مبلغ واحد: {} | جهت: {} | مرجع: {} | سند: {} | مانده: {} | حساب: {}",
        name(mapping.date), name(mapping.desc), name(mapping.deposit), name(mapping.withdrawal),
        name(mapping.single_amount), name(mapping.direction), name(mapping.reference), name(mapping.doc_no),
        name(mapping.balance), name(mapping.account));
    println!("اطمینان استنتاج: {:.0}٪", mapping.confidence * 100.0);
    println!("دلایل استنتاج:");
    for r in &mapping.rationale {
        println!("  • {r}");
    }
    println!(
        "ردیف‌های معتبر: {} | نادیده‌شده: {}",
        to_persian_digits(&rows.to_string()),
        to_persian_digits(&skipped.to_string())
    );
    if !warnings.is_empty() {
        println!("هشدارها:");
        for w in warnings {
            println!("  ! {w}");
        }
    }
}

fn run(
    bank: &str,
    ledger: &str,
    out: &str,
    json: Option<&str>,
    window: Option<i32>,
    back: Option<i32>,
    tolerance: Option<i64>,
) -> Result<(), String> {
    println!("ورود گردش حساب بانکی: {bank}");
    let b = import_bank(Path::new(bank)).map_err(|e| format!("بانک: {e}"))?;
    let bank_kind = if bank.to_lowercase().ends_with(".pdf") {
        "PDF"
    } else {
        b.encoding.map(|e| e.label_fa()).unwrap_or("Excel")
    };
    println!(
        "  → {} تراکنش | منبع: {} | اطمینان استنتاج: {:.0}٪",
        to_persian_digits(&b.txns.len().to_string()),
        bank_kind,
        b.mapping.confidence * 100.0
    );
    for w in &b.mapping.rationale {
        println!("  • {w}");
    }
    for w in &b.warnings {
        println!("  ◦ {w}");
    }
    println!("ورود گردش حساب دفتری: {ledger}");
    let l = import_ledger(Path::new(ledger)).map_err(|e| format!("دفتر: {e}"))?;
    let ledger_kind = if ledger.to_lowercase().ends_with(".pdf") {
        "PDF"
    } else {
        l.encoding.map(|e| e.label_fa()).unwrap_or("Excel")
    };
    println!(
        "  → {} ثبت | منبع: {} | اطمینان استنتاج: {:.0}٪",
        to_persian_digits(&l.entries.len().to_string()),
        ledger_kind,
        l.mapping.confidence * 100.0
    );
    for w in &l.mapping.rationale {
        println!("  • {w}");
    }
    for w in &l.warnings {
        println!("  ◦ {w}");
    }

    let mut cfg = MatchConfig::default();
    if let Some(w) = window {
        cfg.date_window_fuzzy = w;
    }
    if let Some(v) = back {
        cfg.aggregate_back_days = v;
    }
    if let Some(t) = tolerance {
        cfg.amount_tolerance = t;
    }
    let result = reconcile(&b.txns, &l.entries, &cfg);
    let suggestions = suggest_entries(&result, &default_rules(), &b.txns, &l.entries);

    println!();
    println!("{}", summary_text(&result));
    println!();
    println!(
        "── سندهای پیشنهادی ({} مورد) ──",
        to_persian_digits(&suggestions.len().to_string())
    );
    for s in &suggestions {
        println!(
            "{} | {} | {} | بدهکار: {} / بستانکار: {} | {} | منبع: {}",
            s.doc_no,
            s.kind.label_fa(),
            s.date,
            s.debit_account,
            s.credit_account,
            format_number(s.amount, true),
            s.source
        );
    }

    // خروجی‌ها
    let out_dir = Path::new(out);
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let mut project = mghb_core::project::Project::new("مغایرت‌گیری خط فرمان");
    project.bank_source = bank.to_string();
    project.ledger_source = ledger.to_string();
    project.config = cfg;
    project.bank_txns = b.txns.clone();
    project.ledger_entries = l.entries.clone();
    project.result = Some(result);
    project.suggestions = suggestions;

    let mut files = mghb_core::export::export_csv_all(out_dir, &project)?;
    let xlsx = out_dir.join("report.xlsx");
    mghb_core::export::export_xlsx(&xlsx, &project)?;
    files.push(xlsx);
    let html = out_dir.join("report.html");
    mghb_core::export::write_html(&html, &project)?;
    files.push(html);
    let pdf = out_dir.join("report.pdf");
    mghb_core::pdf::write_pdf(&pdf, &project)?;
    files.push(pdf);
    if let Some(j) = json {
        project.save_to(Path::new(j))?;
        files.push(PathBuf::from(j));
    }
    println!();
    println!("خروجی‌ها:");
    for f in &files {
        println!("  {}", f.display());
    }
    println!("برای چاپ مستقیم: فایل report.html را در مرورگر باز کنید و از «چاپ» استفاده کنید (Microsoft Print to PDF). خروجی PDF بومی هم تولید شد.");
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    let res = match cli.cmd {
        Commands::MakeSamples { out } => make_samples(&out),
        Commands::Inspect { file, kind } => inspect(&file, &kind),
        Commands::Run {
            bank,
            ledger,
            out,
            json,
            window,
            back,
            tolerance,
        } => run(
            &bank,
            &ledger,
            &out,
            json.as_deref(),
            window,
            back,
            tolerance,
        ),
    };
    if let Err(e) = res {
        eprintln!("خطا: {e}");
        std::process::exit(1);
    }
}

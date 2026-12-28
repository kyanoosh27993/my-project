//! تست بیرونی E2E: اجرای واقعی باینری CLI روی فایل‌های نمونه.

use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_mghb")
}

#[test]
fn test_e2e_make_samples_and_run() {
    let tmp = std::env::temp_dir().join(format!("mghb-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let samples = tmp.join("samples");
    let out = tmp.join("out");

    // ۱) ساخت نمونه‌ها
    let r = Command::new(bin())
        .args(["make-samples", "--out", samples.to_str().unwrap()])
        .output()
        .expect("اجرای make-samples");
    assert!(
        r.status.success(),
        "make-samples شکست خورد: {}",
        String::from_utf8_lossy(&r.stderr)
    );
    let bank_xlsx = samples.join("bank_statement.xlsx");
    let ledger_xlsx = samples.join("ledger.xlsx");
    let bank_csv = samples.join("bank_statement.csv");
    let cp1256 = samples.join("bank_statement_windows1256.csv");
    for f in [&bank_xlsx, &ledger_xlsx, &bank_csv, &cp1256] {
        assert!(f.exists(), "فایل نمونه ساخته نشد: {}", f.display());
    }

    // ۲) اجرای کامل روی xlsx
    let r = Command::new(bin())
        .args([
            "run",
            "--bank",
            bank_xlsx.to_str().unwrap(),
            "--ledger",
            ledger_xlsx.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
        ])
        .output()
        .expect("اجرای run");
    let stdout = String::from_utf8_lossy(&r.stdout).into_owned();
    assert!(
        r.status.success(),
        "run شکست خورد: {}",
        String::from_utf8_lossy(&r.stderr)
    );
    assert!(stdout.contains("گزارش مغایرت‌گیری هوشمند بانکی"));
    assert!(
        stdout.contains("ثبت تجمیعی"),
        "خروجی باید تجمیعی را نشان دهد:\n{stdout}"
    );
    assert!(stdout.contains("سندهای پیشنهادی"));

    // ۳) خروجی‌ها
    for f in [
        "report.xlsx",
        "report.html",
        "report.pdf",
        "matches.csv",
        "unmatched_bank.csv",
        "unmatched_ledger.csv",
        "suggested_entries.csv",
    ] {
        let p = out.join(f);
        assert!(p.exists(), "خروجی ساخته نشد: {}", p.display());
        assert!(
            std::fs::metadata(&p).unwrap().len() > 100,
            "خروجی خالی است: {}",
            p.display()
        );
    }
    let html = std::fs::read_to_string(out.join("report.html")).unwrap();
    assert!(html.contains("dir=\"rtl\""));
    assert!(html.contains("سندهای پیشنهادی"));

    // ۴) اجرا روی CSV با BOM
    let out2 = tmp.join("out2");
    let r = Command::new(bin())
        .args([
            "run",
            "--bank",
            bank_csv.to_str().unwrap(),
            "--ledger",
            ledger_xlsx.to_str().unwrap(),
            "--out",
            out2.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let stdout2 = String::from_utf8_lossy(&r.stdout).into_owned();
    assert!(r.status.success(), "run(CSV) شکست خورد");
    assert!(stdout2.contains("تطبیق دقیق"), "{stdout2}");

    // ۵) inspect استنتاج ستون‌ها را نشان می‌دهد
    let r = Command::new(bin())
        .args(["inspect", cp1256.to_str().unwrap()])
        .output()
        .unwrap();
    let stdout3 = String::from_utf8_lossy(&r.stdout).into_owned();
    assert!(r.status.success(), "inspect شکست خورد");
    assert!(stdout3.contains("کدگذاری"), "{stdout3}");
    assert!(stdout3.contains("نقشه ستون‌ها"));

    // پاک‌سازی
    std::fs::remove_dir_all(&tmp).ok();
}

#[test]
fn test_e2e_pdf_inputs_all_combinations() {
    let tmp = std::env::temp_dir().join(format!("mghb-e2e-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let samples = tmp.join("samples");

    // نمونه‌ها (شامل PDF)
    let r = Command::new(bin())
        .args(["make-samples", "--out", samples.to_str().unwrap()])
        .output()
        .expect("make-samples");
    assert!(
        r.status.success(),
        "make-samples: {}",
        String::from_utf8_lossy(&r.stderr)
    );
    let bank_pdf = samples.join("bank_statement.pdf");
    let ledger_pdf = samples.join("ledger.pdf");
    let ledger_xlsx = samples.join("ledger.xlsx");
    let bank_xlsx = samples.join("bank_statement.xlsx");
    for f in [&bank_pdf, &ledger_pdf] {
        assert!(f.exists(), "نمونه PDF ساخته نشد: {}", f.display());
    }

    // هر سه ترکیب ورودی (خواسته کاربر — DOD موج ۷)
    for (i, (bank, ledger)) in [
        (bank_pdf.as_path(), ledger_xlsx.as_path()), // PDF + XLSX
        (bank_xlsx.as_path(), ledger_pdf.as_path()), // XLSX + PDF
        (bank_pdf.as_path(), ledger_pdf.as_path()),  // PDF + PDF
    ]
    .into_iter()
    .enumerate()
    {
        let out = tmp.join(format!("out-{i}"));
        let r = Command::new(bin())
            .args([
                "run",
                "--bank",
                bank.to_str().unwrap(),
                "--ledger",
                ledger.to_str().unwrap(),
                "--out",
                out.to_str().unwrap(),
            ])
            .output()
            .expect("run");
        let stdout = String::from_utf8_lossy(&r.stdout).into_owned();
        assert!(
            r.status.success(),
            "ترکیب {i} شکست خورد: {}",
            String::from_utf8_lossy(&r.stderr)
        );
        assert!(
            stdout.contains("۴۷ تراکنش"),
            "ترکیب {i}: تعداد تراکنش:\n{stdout}"
        );
        assert!(stdout.contains("۳۴ ثبت"), "ترکیب {i}: تعداد ثبت:\n{stdout}");
        assert!(
            stdout.contains("ثبت تجمیعی"),
            "ترکیب {i}: تجمیعی:\n{stdout}"
        );
        assert!(
            stdout.contains("سندهای پیشنهادی"),
            "ترکیب {i}: سند پیشنهادی:\n{stdout}"
        );
        assert!(
            stdout.contains("حکم کیفیت استخراج"),
            "ترکیب {i}: شواهد PDF در خروجی نیست:\n{stdout}"
        );
        for f in ["report.xlsx", "report.html", "report.pdf", "matches.csv"] {
            let p = out.join(f);
            assert!(p.exists(), "ترکیب {i}: خروجی {f} ساخته نشد");
        }
    }

    // inspect روی PDF
    let r = Command::new(bin())
        .args(["inspect", bank_pdf.to_str().unwrap()])
        .output()
        .expect("inspect");
    let stdout = String::from_utf8_lossy(&r.stdout).into_owned();
    assert!(r.status.success());
    assert!(
        stdout.contains("PDF"),
        "inspect باید منبع PDF را نشان دهد:\n{stdout}"
    );
    assert!(stdout.contains("۴۷"), "inspect تعداد ردیف:\n{stdout}");

    let _ = std::fs::remove_dir_all(&tmp);
}

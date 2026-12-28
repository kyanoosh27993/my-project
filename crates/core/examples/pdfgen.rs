fn main() {
    let ds = mghb_core::sample::dataset();
    let mut p = mghb_core::project::Project::new("نمونه آزمایشی شرکت پارس");
    p.bank_txns = ds.bank;
    p.ledger_entries = ds.ledger;
    let cfg = p.config.clone();
    p.result = Some(mghb_core::matching::reconcile(
        &p.bank_txns,
        &p.ledger_entries,
        &cfg,
    ));
    p.suggestions = mghb_core::suggest::suggest_entries(
        p.result.as_ref().unwrap(),
        &mghb_core::suggest::default_rules(),
        &p.bank_txns,
        &p.ledger_entries,
    );
    mghb_core::pdf::write_pdf(std::path::Path::new("/tmp/out-evidence/report.pdf"), &p)
        .expect("pdf");
    println!("PDF written");
}

//! صفحهٔ «فایل‌های اسکن‌شده»: بازبینی و ویرایش درجا با پرچم‌های رنگی، جمع زنده، فیلتر، «مورد بعدی»،
//! اصلاح گروهی (Override ستون) و جزئیات ردیف انتخاب‌شده.
//!
//! جریان کار حسابدار: ورود ← بازبینی (این صفحه) ← مغایرت‌گیری ← خروجی. هیچ ردیفی حذف نمی‌شود؛
//! هر سلول مشکوک رنگی است و با یک کلیک/دوکلیک اصلاح می‌شود؛ جمع‌ها همان لحظه به‌روز می‌شوند.

use eframe::egui::{self, Rect, Ui};
use mghb_core::amounts::{self, Conv};
use mghb_core::dates::{self, DateStatus, DateStyle};
use mghb_core::persian::to_persian_digits;
use mghb_core::scan::{
    self, ColumnRole, Edit, EditField, EditValue, IssueCode, ScannedFile, ScannedRow, Severity,
    SourceKind,
};

use crate::app::{App, ToastKind};
use crate::editors::{EditOut, NumEditor, NumKind, TextEditor};
use crate::icons::Icon;
use crate::rtl;
use crate::shell::Breakpoint;
use crate::table::{self, Cell, Col, ColWidth, TableState};
use crate::theme::{self, Tone};
use crate::widgets as w;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Red,
    Amber,
    Blue,
    Edited,
}

impl Filter {
    fn label(self) -> &'static str {
        match self {
            Filter::All => "همه",
            Filter::Red => "قرمز",
            Filter::Amber => "کهربا",
            Filter::Blue => "آبی",
            Filter::Edited => "ویرایش‌شده",
        }
    }
    fn tone(self) -> Tone {
        match self {
            Filter::All => Tone::Neutral,
            Filter::Red => Tone::Bad,
            Filter::Amber => Tone::Fix,
            Filter::Blue => Tone::Info,
            Filter::Edited => Tone::Accent,
        }
    }
    fn matches(self, row: &ScannedRow) -> bool {
        match self {
            Filter::All => true,
            Filter::Red => row.worst() == Some(Severity::Red),
            Filter::Amber => row.worst() == Some(Severity::Amber),
            Filter::Blue => row.worst() == Some(Severity::Blue),
            Filter::Edited => row.edited,
        }
    }
}

/// هدف ویرایشگر فعال: (ردیف، فیلد)
pub type Target = (usize, EditField);

pub struct ReviewState {
    pub selected: Option<usize>,
    pub filter: Filter,
    pub search: String,
    pub table: TableState,
    /// ویرایشگر عددی/تاریخی فعال
    pub num: Option<NumEditor>,
    /// ویرایشگر متن فعال
    pub text: Option<TextEditor>,
    pub target: Option<Target>,
    /// شمارندهٔ «مورد بعدی»
    pub cursor: usize,
    /// برگهٔ پایین جزئیات (گوشی)
    pub sheet: bool,
    /// برگهٔ پایین «اصلاح‌های گروهی» (گوشی)
    pub banner_sheet: bool,
}

impl Default for ReviewState {
    fn default() -> Self {
        ReviewState {
            selected: None,
            filter: Filter::All,
            search: String::new(),
            table: TableState::default(),
            num: None,
            text: None,
            target: None,
            cursor: 0,
            sheet: false,
            banner_sheet: false,
        }
    }
}

/// افزودن فایل با گفت‌وگو و اسکن در رشتهٔ کاری
/// اندروید: SAF (نتیجه به‌صورت ناهمگام با JobMsg::Scanned می‌رسد)
pub fn pick_and_scan(app: &mut App, kind: SourceKind, ctx: &egui::Context) {
    #[cfg(target_os = "android")]
    {
        let _ = ctx;
        crate::android::open_for_scan(kind);
        app.push_toast("انتخاب فایل…", crate::app::ToastKind::Info);
        return;
    }
    #[cfg(not(target_os = "android"))]
    {
        let filters: &[(&str, &[&str])] = if kind == SourceKind::Bank {
            &[("فایل بانک", &["csv", "xlsx", "xls", "pdf", "txt"])]
        } else {
            &[("فایل دفتر", &["csv", "xlsx", "xls", "txt"])]
        };
        let dir = app.settings.last_dir.clone();
        let Some(path) = crate::pages::files::pick_file(&dir, filters) else {
            if cfg!(target_os = "android") {
                crate::pages::files::unavailable(app);
            }
            return;
        };
        crate::pages::files::remember_dir(app, ctx, &path);
        app.scan_file(kind, &path, ctx);
    }
}

/// چه ستون‌هایی نمایش داده می‌شوند (از نقش‌های ستون‌های فایل)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spec {
    RowNo,
    Date,
    Desc,
    Credit,
    Debit,
    Single,
    Direction,
    Reference,
    DocNo,
    Balance,
    Account,
    Status,
}

fn spec_for(role: ColumnRole) -> Option<(Spec, ColWidth)> {
    Some(match role {
        ColumnRole::Date => (Spec::Date, ColWidth::Fixed(96.0)),
        ColumnRole::Description => (Spec::Desc, ColWidth::Fill(3.0)),
        ColumnRole::Credit => (Spec::Credit, ColWidth::Fill(1.2)),
        ColumnRole::Debit => (Spec::Debit, ColWidth::Fill(1.2)),
        ColumnRole::SingleAmount => (Spec::Single, ColWidth::Fill(1.2)),
        ColumnRole::Direction => (Spec::Direction, ColWidth::Fixed(84.0)),
        ColumnRole::Reference => (Spec::Reference, ColWidth::Fixed(110.0)),
        ColumnRole::Balance => (Spec::Balance, ColWidth::Fixed(110.0)),
        ColumnRole::DocNo => (Spec::DocNo, ColWidth::Fixed(90.0)),
        ColumnRole::Account => (Spec::Account, ColWidth::Fixed(110.0)),
        ColumnRole::Ignore => return None,
    })
}

/// ساخت سرستون‌های جدول برای یک فایل
fn build_cols(file: &ScannedFile) -> (Vec<Col>, Vec<Spec>) {
    let mut cols = vec![Col::fixed("ردیف", 56.0)];
    let mut specs = vec![Spec::RowNo];
    let mut has_amount = false;
    for c in &file.columns {
        if let Some((spec, width)) = spec_for(c.role) {
            let title = match spec {
                Spec::Credit => file.kind.credit_label().to_string(),
                Spec::Debit => file.kind.debit_label().to_string(),
                Spec::Date => "تاریخ".into(),
                Spec::Desc => "شرح".into(),
                Spec::Single => "مبلغ".into(),
                Spec::Direction => "جهت".into(),
                Spec::Reference => "مرجع".into(),
                Spec::Balance => "مانده".into(),
                Spec::DocNo => "سند".into(),
                Spec::Account => "کد حساب".into(),
                _ => String::new(),
            };
            cols.push(Col {
                title,
                width,
                sortable: matches!(
                    spec,
                    Spec::Date | Spec::Credit | Spec::Debit | Spec::Single | Spec::Status
                ),
            });
            specs.push(spec);
            if matches!(spec, Spec::Credit | Spec::Debit | Spec::Single) {
                has_amount = true;
            }
        }
    }
    let _ = has_amount;
    cols.push(Col::fixed("وضعیت", 104.0).sortable());
    specs.push(Spec::Status);
    (cols, specs)
}

/// ردیف‌های قابل‌دید (فیلتر + جستجو)
fn visible_rows(file: &ScannedFile, filter: Filter, search: &str) -> Vec<usize> {
    let q = mghb_core::persian::normalize_text(search);
    let v: Vec<usize> = file
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| filter.matches(row))
        .filter(|(_, row)| {
            q.is_empty()
                || mghb_core::persian::normalize_text(&row.desc).contains(&q)
                || mghb_core::persian::normalize_text(&row.date.raw).contains(&q)
                || row
                    .reference
                    .as_deref()
                    .map(|r| mghb_core::persian::normalize_text(r).contains(&q))
                    .unwrap_or(false)
        })
        .map(|(i, _)| i)
        .collect();
    v
}

/// رنگ وضعیت یک سلول
fn date_tone(row: &ScannedRow) -> Option<Tone> {
    match row.date.status {
        DateStatus::Ok => None,
        DateStatus::Repaired | DateStatus::Ambiguous => Some(Tone::Fix),
        DateStatus::Invalid => Some(Tone::Bad),
    }
}

fn amount_tone(row: &ScannedRow, field: EditField) -> (Option<i64>, Option<Tone>, String, bool) {
    let owned = mghb_core::scan::AmountCell::empty();
    let cell = match field {
        EditField::Credit => &row.credit,
        EditField::Debit => &row.debit,
        _ => row.single.as_ref().unwrap_or(&owned),
    };
    let tone = match cell.status {
        mghb_core::amounts::AmountStatus::Ok => None,
        mghb_core::amounts::AmountStatus::Repaired
        | mghb_core::amounts::AmountStatus::Ambiguous => Some(Tone::Fix),
        mghb_core::amounts::AmountStatus::Invalid => Some(Tone::Bad),
    };
    (cell.value, tone, cell.raw.clone(), cell.edited)
}

fn status_tone(row: &ScannedRow) -> Tone {
    match row.worst() {
        Some(Severity::Red) => Tone::Bad,
        Some(Severity::Amber) => Tone::Fix,
        Some(Severity::Blue) => Tone::Info,
        None => Tone::Ok,
    }
}

fn status_text(row: &ScannedRow) -> String {
    match row.worst() {
        Some(Severity::Red) => "قرمز".into(),
        Some(Severity::Amber) => "کهربا".into(),
        Some(Severity::Blue) => "اطلاع".into(),
        None => "سالم".into(),
    }
}

/// نمایش صفحه
pub fn show(app: &mut App, ui: &mut Ui, bp: Breakpoint, t: crate::theme::Tokens) {
    let ctx = ui.ctx().clone();
    let phone = bp == Breakpoint::Phone;
    let Some(fidx) = app
        .review
        .selected
        .filter(|i| *i < app.project.scanned.len())
    else {
        empty_state(app, ui, bp, t);
        return;
    };
    // --- نوار فایل‌ها + اقدام‌ها
    let names: Vec<String> = app
        .project
        .scanned
        .iter()
        .map(|f| f.file_name.clone())
        .collect();
    let mut actions: Vec<Action> = Vec::new();
    let h_touch = t.touch;
    // ردیف ۱: چیپ‌های فایل (با سقف عرض) + افزودن/حذف + خروجی این فایل
    let nfiles = names.len().max(1) as f32;
    let icon_slots = if bp == Breakpoint::Phone { 3.0 } else { 7.0 };
    let chip_cap = (((ui.available_width() - icon_slots * 36.0) / nfiles).max(72.0)).min(260.0);
    w::row(ui, h_touch, |ui| {
        if bp == Breakpoint::Phone {
            // گوشی: چیپ فایل جاری + منوی انتخاب فایل‌های دیگر
            let cur = names.get(fidx).cloned().unwrap_or_default();
            let btn = w::button_sized(
                ui,
                egui::vec2(170.0, h_touch - 4.0),
                &truncate_middle(ui.ctx(), &cur, t.type_.body, 110.0),
                Some(Icon::Doc),
                w::Btn::Secondary,
            );
            let mut pick: Option<usize> = None;
            egui::Popup::menu(&btn)
                .id(egui::Id::unique("phone-files"))
                .frame(t.frame_float())
                .show(|ui| {
                    ui.set_width(220.0);
                    for (i, name) in names.iter().enumerate() {
                        if w::button(
                            ui,
                            name,
                            if i == fidx {
                                Some(Icon::Check)
                            } else {
                                Some(Icon::Doc)
                            },
                            if i == fidx {
                                w::Btn::Selected
                            } else {
                                w::Btn::Secondary
                            },
                        )
                        .clicked()
                        {
                            pick = Some(i);
                            ui.close();
                        }
                    }
                });
            if let Some(i) = pick {
                actions.push(Action::SelectFile(i));
            }
            ui.add_space(4.0);
            if w::icon_button_kind(
                ui,
                Icon::Plus,
                w::Btn::Secondary,
                "افزودن فایل بانک (CSV/Excel/PDF)",
            )
            .clicked()
            {
                actions.push(Action::AddBank);
            }
            if w::icon_button_kind(
                ui,
                Icon::Book,
                w::Btn::Secondary,
                "افزودن فایل دفتر (CSV/Excel)",
            )
            .clicked()
            {
                actions.push(Action::AddLedger);
            }
            if w::icon_button_kind(ui, Icon::Trash, w::Btn::Danger, "حذف فایل از پروژه").clicked()
            {
                actions.push(Action::RemoveFile(fidx));
            }
            return;
        }
        for (i, name) in names.iter().enumerate() {
            let sel = i == fidx;
            if w::chip_max(ui, name, Tone::Neutral, sel, chip_cap)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                actions.push(Action::SelectFile(i));
            }
            ui.add_space(2.0);
        }
        ui.add_space(4.0);
        if w::icon_button_kind(
            ui,
            Icon::Plus,
            w::Btn::Secondary,
            "افزودن فایل بانک (CSV/Excel/PDF)",
        )
        .clicked()
        {
            actions.push(Action::AddBank);
        }
        if w::icon_button_kind(
            ui,
            Icon::Book,
            w::Btn::Secondary,
            "افزودن فایل دفتر (CSV/Excel)",
        )
        .clicked()
        {
            actions.push(Action::AddLedger);
        }
        if w::icon_button_kind(ui, Icon::Trash, w::Btn::Danger, "حذف فایل از پروژه").clicked()
        {
            actions.push(Action::RemoveFile(fidx));
        }
        if !phone {
            if w::icon_button_kind(
                ui,
                Icon::Sheet,
                w::Btn::Secondary,
                "خروجی Excel از این فایل",
            )
            .clicked()
            {
                actions.push(Action::ExportXlsx);
            }
            if w::icon_button_kind(ui, Icon::Pdf, w::Btn::Secondary, "خروجی PDF از این فایل")
                .clicked()
            {
                actions.push(Action::ExportPdf);
            }
        }
    });
    // --- نوار ابزار ۱: فیلترها + «مورد بعدی»
    let (nred, namber, nblue, nedit) = {
        let f = &app.project.scanned[fidx];
        (
            f.totals.red_rows,
            f.totals.amber_rows,
            f.totals.blue_rows,
            f.totals.edited_rows,
        )
    };
    let filter = app.review.filter;
    let vis_len = visible_rows(&app.project.scanned[fidx], filter, &app.review.search).len();
    let mut new_filter: Option<Filter> = None;
    let search = app.review.search.clone();
    let mut search_new = search.clone();
    let h_chip: f32 = if bp == Breakpoint::Phone { 36.0 } else { 32.0 };
    let sel_row = app.review.table.selected;
    let pos = sel_row.and_then(|s| vis_pos(app, s)).unwrap_or(0);
    let counter = format!(
        "{} از {}",
        w::fmt_num(pos as i64),
        w::fmt_num(vis_len as i64)
    );
    w::row(ui, h_chip.max(t.touch - 2.0), |ui| {
        for (f, n) in [
            (Filter::All, app.project.scanned[fidx].rows.len()),
            (Filter::Red, nred),
            (Filter::Amber, namber),
            (Filter::Blue, nblue),
            (Filter::Edited, nedit),
        ] {
            if w::chip(
                ui,
                &format!("{} {}", f.label(), w::fmt_num(n as i64)),
                f.tone(),
                filter == f,
            )
            .clicked()
            {
                new_filter = Some(f);
            }
        }
        if !phone {
            ui.add_space(6.0);
            if w::button(
                ui,
                "مورد بعدی (F8)",
                Some(Icon::ChevronDown),
                w::Btn::Secondary,
            )
            .clicked()
            {
                actions.push(Action::NextIssue);
            }
            ui.add_space(6.0);
            w::label_s(ui, &counter, t.type_.small, t.text3);
        }
    });
    // --- نوار ابزار ۲: جستجو + جزئیات
    w::row(ui, t.touch, |ui| {
        w::search_box(ui, &mut search_new, "جستجو در شرح/تاریخ/مرجع…");
        if sel_row.is_some()
            && w::icon_button_kind(ui, Icon::Eye, w::Btn::Secondary, "جزئیات ردیف").clicked()
        {
            app.review.sheet = true;
        }
        if sel_row.is_some() {
            let row = &app.project.scanned[fidx].rows[sel_row.unwrap()];
            w::status(
                ui,
                &format!("ردیف {}", table::row_no(row.index)),
                status_tone(row),
            );
        }
    });
    if search_new != search {
        app.review.search = search_new;
    }
    if let Some(f) = new_filter {
        app.review.filter = f;
        app.review.table.selected = None;
        app.review.cursor = 0;
    }
    // --- بنرهای اصلاح گروهی (دسکتاپ: ردیف‌های کامل؛ گوشی: یک چیپ فشرده → برگه)
    let mut banners: Vec<(String, Vec<(String, Banner)>)> =
        group_fixes(&app.project.scanned[fidx], fidx);
    if phone {
        let n = banners.len();
        if n > 0 {
            let mut open = false;
            w::row(ui, 36.0, |ui| {
                Icon::Warn.show(ui, 18.0, t.fix);
                if w::button(
                    ui,
                    &format!("{} پیشنهاد اصلاح گروهی", w::fmt_num(n as i64)),
                    Some(Icon::ChevronDown),
                    w::Btn::Secondary,
                )
                .clicked()
                {
                    open = true;
                }
            });
            if open {
                app.review.banner_sheet = true;
            }
        }
    } else {
        for (text, buttons) in banners.drain(..) {
            w::row(ui, 44.0, |ui| {
                Icon::Warn.show(ui, 20.0, t.fix);
                ui.add_space(6.0);
                w::label_s(ui, &text, t.type_.small, t.text2);
                for (label, b) in buttons {
                    if w::button(ui, &label, None, w::Btn::Secondary).clicked() {
                        actions.push(Action::Banner(b));
                    }
                }
            });
        }
    }
    // --- بدنه: جدول (دسکتاپ/تبلت) یا کارت‌ها (گوشی)
    let vis = visible_rows(
        &app.project.scanned[fidx],
        app.review.filter,
        &app.review.search,
    );
    let (cols, specs) = build_cols(&app.project.scanned[fidx]);
    let fidx2 = fidx;
    // فضا: نوار جمع (48) رزرو می‌شود
    let reserved = if t.mobile { 62.0 + 6.0 } else { 48.0 + 8.0 };
    // ارتفاع از max_rect (available_height در Ui تو در تو ممکن است «باز» شده باشد)
    let body_h = (ui.max_rect().bottom() - ui.cursor().min.y - reserved).max(140.0);
    let details_w = if bp == Breakpoint::Desktop && ui.available_width() >= 900.0 {
        330.0
    } else {
        0.0
    };
    // RTL: جدول در سمت راست، جزئیات در سمت چپ
    let full = Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), body_h));
    let body_rect = Rect::from_min_max(egui::pos2(full.left() + details_w, full.top()), full.max);
    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    // قیچی به مستطیل بدنه (وگرنه محتوای اسکرول زیر نوار جمع دیده می‌شود)
    body.set_clip_rect(body_rect.intersect(ui.clip_rect()));
    if phone {
        cards(app, &mut body, &vis, fidx2, t, &mut actions);
        ui.allocate_rect(body_rect, egui::Sense::hover());
    } else {
        desktop_table(
            app,
            &mut body,
            &vis,
            &cols,
            &specs,
            fidx2,
            bp,
            t,
            &mut actions,
        );
        ui.allocate_rect(body_rect, egui::Sense::hover());
    }
    if details_w > 0.0 {
        let drect = Rect::from_min_max(full.min, egui::pos2(body_rect.left(), body_rect.bottom()));
        let mut dui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(drect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        details_pane(app, &mut dui, fidx2, t, &mut actions);
        // جداکنندهٔ عمودی
        ui.painter().rect_filled(
            Rect::from_min_max(
                egui::pos2(drect.right(), drect.top()),
                egui::pos2(drect.right() + 1.0, drect.bottom()),
            ),
            0.0,
            t.card_border,
        );
    } else if app.review.sheet {
        sheet(app, &ctx, fidx2, t, &mut actions);
    }
    // --- برگهٔ اصلاح‌های گروهی (گوشی)
    if app.review.banner_sheet {
        banner_sheet(app, &ctx, fidx2, t, &mut actions);
    }
    // --- نوار جمع (چسبان پایین صفحه)
    let bar_h = if t.mobile { 62.0 } else { 48.0 };
    let mr = ui.max_rect();
    let bar_rect = Rect::from_min_max(
        egui::pos2(mr.left(), mr.bottom() - bar_h),
        egui::pos2(mr.right(), mr.bottom()),
    );
    let _ = ui.allocate_rect(bar_rect, egui::Sense::hover());
    let mut bui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    totals_bar(app, &mut bui, fidx2, vis_len, t);
    // --- میان‌بر صفحه‌کلید
    if !phone && !ctx.input(|i| i.focused) {
        if ctx.input(|i| i.key_pressed(egui::Key::F8)) {
            actions.push(Action::NextIssue);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F2)) && app.review.table.selected.is_some() {
            actions.push(Action::StartEditDate);
        }
    }
    handle_actions(app, &ctx, actions, fidx2);
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Banner {
    DateStyle(DateStyle),
    AcceptAll(DateStatus),
    AcceptAllAmount(EditField),
    Conv(EditField, Option<Conv>),
    ClearDateStyle,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    SelectFile(usize),
    AddBank,
    AddLedger,
    RemoveFile(usize),
    ExportXlsx,
    ExportPdf,
    Banner(Banner),
    NextIssue,
    StartEditDate,
    BeginEdit(usize, EditField),
    AcceptRepaired(usize, EditField),
    SetDirection(usize, bool),
    ToggleInclude(usize),
    DateStyle(Option<DateStyle>),
    Role(usize, ColumnRole),
    PrevRow,
    NextRow,
    CloseSheet,
}

/// پیشنهادهای اصلاح گروهی ستون (متن + دکمه‌ها)
fn group_fixes(file: &ScannedFile, _fidx: usize) -> Vec<(String, Vec<(String, Banner)>)> {
    let counts = scan::issue_counts(file);
    let mut out = Vec::new();
    let n = |code: IssueCode| {
        counts
            .iter()
            .find(|(c, _)| *c == code)
            .map(|(_, n)| *n)
            .unwrap_or(0)
    };
    // تاریخ: سبک ستون دو معنا دارد؟
    if n(IssueCode::DateAmbiguous) > 0 {
        let raws: Vec<String> = file.rows.iter().map(|r| r.date.raw.clone()).collect();
        let refs: Vec<&str> = raws.iter().map(String::as_str).collect();
        let mut opts: Vec<(DateStyle, usize)> = Vec::new();
        for st in [
            DateStyle::JalaliYmd,
            DateStyle::JalaliDmy,
            DateStyle::JalaliYmd2,
            DateStyle::JalaliDmy2,
        ] {
            let col = dates::resolve_column_with(&refs, Some(st));
            let ok = col
                .cells
                .iter()
                .filter(|c| c.date.is_some() && c.status == DateStatus::Ok)
                .count();
            opts.push((st, ok));
        }
        let mut text = format!(
            "{} ردیف تاریخ دو معنا دارد.",
            w::fmt_num(n(IssueCode::DateAmbiguous) as i64)
        );
        for (st, ok) in &opts {
            if *ok > 0 {
                text.push_str(&format!(
                    " با «{}»: {} تاریخ معتبر؛",
                    st.label_fa(),
                    w::fmt_num(*ok as i64)
                ));
            }
        }
        let buttons: Vec<(String, Banner)> = opts
            .iter()
            .filter(|(_, ok)| *ok > 0)
            .map(|(st, _)| (format!("با {}", st.label_fa()), Banner::DateStyle(*st)))
            .collect();
        out.push((text, buttons));
        if file.date_style_forced {
            out.push((
                "سبک تاریخ ستون به‌صورت دستی تثبیت شده است.".into(),
                vec![("بازگشت به تشخیص خودکار".into(), Banner::ClearDateStyle)],
            ));
        }
    }
    // تاریخ‌های اصلاح‌شده (۳۰ اسفند/ روز و ماه جابه‌جا): پذیرش گروهی
    if n(IssueCode::DateRepaired) > 0 {
        out.push((
            format!(
                "{} تاریخ به‌صورت خودکار اصلاح شده است (مثل ۳۰ اسفند غیرکبیسه یا روز/ماه جابه‌جا).",
                w::fmt_num(n(IssueCode::DateRepaired) as i64)
            ),
            vec![("پذیرش همه".into(), Banner::AcceptAll(DateStatus::Repaired))],
        ));
    }
    // مبالغ اصلاح‌شده/مبهم: قرارداد جداکنندهٔ ستون
    for role in [
        ColumnRole::Credit,
        ColumnRole::Debit,
        ColumnRole::SingleAmount,
    ] {
        if !file.columns.iter().any(|c| c.role == role) {
            continue;
        }
        let field = match role {
            ColumnRole::Credit => EditField::Credit,
            ColumnRole::Debit => EditField::Debit,
            _ => EditField::Single,
        };
        let rows_with = |code: IssueCode| {
            file.rows
                .iter()
                .filter(|r| {
                    r.issues
                        .iter()
                        .any(|i| i.code == code && i.field == field_to_issue_field(field))
                })
                .count()
        };
        let rep = rows_with(IssueCode::AmountRepaired);
        let amb = rows_with(IssueCode::AmountAmbiguous);
        if amb > 0 {
            let (raws, col_idx) = amount_column_raws(file, field);
            let refs: Vec<&str> = raws.iter().map(String::as_str).collect();
            let mut buttons = Vec::new();
            for conv in [
                Conv::CommaDot,
                Conv::DotComma,
                Conv::Plain,
                Conv::CommaThousands,
                Conv::DotThousands,
                Conv::SpaceThousands,
            ] {
                let ac = amounts::resolve_column(&refs, Some(conv), false);
                let valid = ac.cells.iter().filter(|c| c.value.is_some()).count();
                let sum: i64 = ac.cells.iter().filter_map(|c| c.value).sum();
                if valid == refs.len() || valid >= refs.len().saturating_mul(9) / 10 {
                    let _ = col_idx;
                    buttons.push((
                        format!("با {} (جمع {})", conv.label_fa(), w::fmt_num(sum)),
                        Banner::Conv(field, Some(conv)),
                    ));
                }
            }
            if file.overrides.convs.values().any(|c| *c == Conv::Plain) {
                buttons.push(("بازگشت به تشخیص خودکار".into(), Banner::Conv(field, None)));
            }
            out.push((
                format!(
                    "{} مبلغ در ستون {} مبهم است (مثل ۱۲۳٫۴۵۶ یا ۱.۲۳۴).",
                    w::fmt_num(amb as i64),
                    field_label(field)
                ),
                buttons,
            ));
        }
        if rep > 0 {
            out.push((
                format!(
                    "{} مبلغ در ستون {} به‌صورت خودکار اصلاح شده (ترتیب گروه‌ها یا جداکننده).",
                    w::fmt_num(rep as i64),
                    field_label(field)
                ),
                vec![("پذیرش همه".into(), Banner::AcceptAllAmount(field))],
            ));
        }
    }
    out
}

fn field_label(f: EditField) -> &'static str {
    match f {
        EditField::Date => "تاریخ",
        EditField::Credit => "واریز/بستانکار",
        EditField::Debit => "برداشت/بدهکار",
        EditField::Single => "مبلغ",
        EditField::Direction => "جهت",
        EditField::Desc => "شرح",
        EditField::Reference => "مرجع",
        EditField::Included => "در مغایرت‌گیری",
    }
}

fn field_to_issue_field(f: EditField) -> scan::Field {
    match f {
        EditField::Date => scan::Field::Date,
        EditField::Credit | EditField::Debit | EditField::Single => scan::Field::Amount,
        EditField::Direction => scan::Field::Direction,
        _ => scan::Field::Row,
    }
}

fn amount_column_raws(file: &ScannedFile, field: EditField) -> (Vec<String>, usize) {
    let role = match field {
        EditField::Credit => ColumnRole::Credit,
        EditField::Debit => ColumnRole::Debit,
        _ => ColumnRole::SingleAmount,
    };
    let col_idx = file
        .columns
        .iter()
        .find(|c| c.role == role)
        .map(|c| c.index)
        .unwrap_or(usize::MAX);
    let raws: Vec<String> = file
        .rows
        .iter()
        .map(|r| amount_tone(r, field).2.clone())
        .collect();
    (raws, col_idx)
}

/// اعمال اقدام‌های صفحه (پس از رسم، بدون تداخل وام‌گیری)
fn handle_actions(app: &mut App, ctx: &egui::Context, actions: Vec<Action>, fidx: usize) {
    for a in actions {
        match a {
            Action::SelectFile(i) => {
                app.review.selected = Some(i);
                app.review.table.selected = None;
                app.review.filter = Filter::All;
                app.review.cursor = 0;
                app.review.num = None;
                app.review.text = None;
                app.review.target = None;
            }
            Action::AddBank => pick_and_scan(app, SourceKind::Bank, ctx),
            Action::AddLedger => pick_and_scan(app, SourceKind::Ledger, ctx),
            Action::RemoveFile(i) => {
                if i < app.project.scanned.len() {
                    app.project.scanned.remove(i);
                    app.project.sync_from_scanned();
                    app.review.selected = app.project.scanned.len().checked_sub(1);
                    app.review.table.selected = None;
                    app.review.num = None;
                    app.review.text = None;
                    app.review.target = None;
                    app.push_toast("فایل از پروژه حذف شد.", ToastKind::Info);
                }
            }
            Action::ExportXlsx => {
                let name = format!(
                    "{}.xlsx",
                    app.project.scanned[fidx]
                        .file_name
                        .trim_end_matches(".csv")
                        .trim_end_matches(".xlsx")
                        .trim_end_matches(".pdf")
                        .trim_end_matches(".txt")
                );
                let dir = app.settings.last_dir.clone();
                if let Some(p) =
                    crate::pages::files::pick_save(&dir, &name, &[("Excel", &["xlsx"])])
                {
                    crate::pages::files::remember_dir(app, ctx, &p);
                    let rows = app.project.scanned[fidx].rows.len();
                    match mghb_core::scan_export::export_scanned_xlsx(
                        &p,
                        &app.project.scanned[fidx],
                    ) {
                        Ok(()) => app.push_toast(
                            format!(
                                "خروجی Excel ذخیره شد ({} ردیف): {}",
                                w::fmt_num(rows as i64),
                                p.display()
                            ),
                            ToastKind::Success,
                        ),
                        Err(e) => {
                            app.push_toast(format!("خطای خروجی Excel: {e}"), ToastKind::Error)
                        }
                    }
                }
            }
            Action::ExportPdf => {
                let name = format!(
                    "{}.pdf",
                    app.project.scanned[fidx]
                        .file_name
                        .trim_end_matches(".csv")
                        .trim_end_matches(".xlsx")
                        .trim_end_matches(".pdf")
                        .trim_end_matches(".txt")
                );
                let dir = app.settings.last_dir.clone();
                if let Some(p) = crate::pages::files::pick_save(&dir, &name, &[("PDF", &["pdf"])]) {
                    crate::pages::files::remember_dir(app, ctx, &p);
                    match mghb_core::scan_export::export_scanned_pdf(&p, &app.project.scanned[fidx])
                    {
                        Ok(()) => app.push_toast(
                            format!("خروجی PDF ذخیره شد: {}", p.display()),
                            ToastKind::Success,
                        ),
                        Err(e) => app.push_toast(format!("خطای خروجی PDF: {e}"), ToastKind::Error),
                    }
                }
            }
            Action::Banner(b) => apply_banner(app, fidx, b),
            Action::NextIssue => next_issue(app),
            Action::BeginEdit(r, f) => begin_edit(app, fidx, r, f),
            Action::AcceptRepaired(r, f) => accept_repaired(app, fidx, r, f),
            Action::SetDirection(r, debit) => {
                if let Some(file) = app.project.scanned.get_mut(fidx) {
                    match scan::apply_edits(
                        file,
                        &[Edit {
                            row: r,
                            field: EditField::Direction,
                            value: EditValue::Direction(debit),
                        }],
                    ) {
                        Ok(()) => {
                            app.project.sync_from_scanned();
                            app.push_toast(
                                if debit {
                                    "جهت: برداشت/بدهکار ثبت شد."
                                } else {
                                    "جهت: واریز/بستانکار ثبت شد."
                                },
                                ToastKind::Success,
                            );
                        }
                        Err(e) => {
                            app.push_toast(format!("ثبت جهت ممکن نشد: {e}"), ToastKind::Error)
                        }
                    }
                }
            }
            Action::ToggleInclude(r) => {
                if let Some(file) = app.project.scanned.get_mut(fidx) {
                    let inc = !file.rows[r].included;
                    match scan::apply_edits(
                        file,
                        &[Edit {
                            row: r,
                            field: EditField::Included,
                            value: EditValue::Included(inc),
                        }],
                    ) {
                        Ok(()) => {
                            app.project.sync_from_scanned();
                            app.push_toast(
                                if inc {
                                    "ردیف دوباره در مغایرت‌گیری وارد شد."
                                } else {
                                    "ردیف از مغایرت‌گیری خارج شد (حذف نمی‌شود)."
                                },
                                ToastKind::Info,
                            );
                        }
                        Err(e) => {
                            app.push_toast(format!("تغییر وضعیت ممکن نشد: {e}"), ToastKind::Error)
                        }
                    }
                }
            }
            Action::DateStyle(st) => {
                if let Some(file) = app.project.scanned.get_mut(fidx) {
                    let r = match st {
                        Some(s) => scan::set_date_style(file, s)
                            .map(|_| format!("سبک تاریخ ستون روی «{}» تثبیت شد.", s.label_fa())),
                        None => scan::clear_date_style(file)
                            .map(|_| "سبک تاریخ به تشخیص خودکار برگشت.".to_string()),
                    };
                    match r {
                        Ok(m) => {
                            app.project.sync_from_scanned();
                            app.push_toast(m, ToastKind::Success);
                        }
                        Err(e) => app
                            .push_toast(format!("تغییر سبک تاریخ ممکن نشد: {e}"), ToastKind::Error),
                    }
                }
            }
            Action::Role(col, role) => {
                if let Some(file) = app.project.scanned.get_mut(fidx) {
                    file.overrides.roles.insert(col, role);
                    app.rescan_file_async(fidx, ctx);
                }
            }
            Action::PrevRow => step_row(app, false),
            Action::NextRow => step_row(app, true),
            Action::CloseSheet => app.review.sheet = false,
            Action::StartEditDate => {
                if let Some(r) = app.review.table.selected {
                    app.review.target = Some((r, EditField::Date));
                    let raw = app.project.scanned[fidx].rows[r].date.raw.clone();
                    app.review.num = Some(NumEditor::new(
                        NumKind::Date,
                        &raw,
                        egui::Id::unique("edit-date").with(r),
                    ));
                }
            }
        }
    }
}

/// «مورد بعدی»: اولین ردیف نیازمند بازبینی پس از ردیف انتخاب‌شده (یا از ابتدا)
fn next_issue(app: &mut App) {
    let Some(fidx) = app.review.selected else {
        return;
    };
    let Some(file) = app.project.scanned.get(fidx) else {
        return;
    };
    let vis = visible_rows(file, app.review.filter, &app.review.search);
    let sel = app.review.table.selected;
    let start = sel
        .and_then(|s| vis.iter().position(|r| *r == s))
        .map(|p| p + 1)
        .unwrap_or(0);
    let n = vis.len();
    for k in 0..n {
        let pos = (start + k) % n.max(1);
        let r = vis[pos];
        if file.rows[r].needs_review() {
            app.review.table.selected = Some(r);
            app.review.table.selected_col = None;
            app.review.table.scroll_to = Some(r);
            return;
        }
    }
    app.push_toast(
        "هیچ مورد نیازمند بازبینی در این فیلتر نیست.",
        ToastKind::Success,
    );
}

/// اعمال اصلاح گروهی
fn apply_banner(app: &mut App, fidx: usize, b: Banner) {
    let Some(file) = app.project.scanned.get_mut(fidx) else {
        return;
    };
    let r = match b {
        Banner::DateStyle(st) => scan::set_date_style(file, st)
            .map(|_| format!("سبک تاریخ ستون روی «{}» تثبیت شد.", st.label_fa())),
        Banner::ClearDateStyle => {
            scan::clear_date_style(file).map(|_| "سبک تاریخ به تشخیص خودکار برگشت.".to_string())
        }
        Banner::AcceptAll(st) => {
            let edits: Vec<Edit> = file
                .rows
                .iter()
                .filter(|r| r.date.status == st && r.date.date.is_some())
                .map(|r| Edit {
                    row: r.index,
                    field: EditField::Date,
                    value: EditValue::Date(r.date.date.unwrap()),
                })
                .collect();
            let n = edits.len();
            apply_edits_rows(file, edits)
                .map(|_| format!("{} تاریخ پذیرفته شد.", w::fmt_num(n as i64)))
        }
        Banner::AcceptAllAmount(field) => {
            let edits: Vec<Edit> = file
                .rows
                .iter()
                .filter(|r| {
                    r.issues.iter().any(|i| {
                        i.code == IssueCode::AmountRepaired
                            && i.field == field_to_issue_field(field)
                    })
                })
                .filter_map(|r| {
                    amount_tone(r, field).0.map(|v| Edit {
                        row: r.index,
                        field,
                        value: EditValue::Amount(v),
                    })
                })
                .collect();
            let n = edits.len();
            apply_edits_rows(file, edits)
                .map(|_| format!("{} مبلغ پذیرفته شد.", w::fmt_num(n as i64)))
        }
        Banner::Conv(field, conv) => {
            let (_, col_idx) = amount_column_raws(file, field);
            scan::set_amount_conv(file, col_idx, conv)
                .map(|_| format!("قرارداد مبلغ ستون {} به‌روز شد.", field_label(field)))
        }
    };
    match r {
        Ok(msg) => {
            app.project.sync_from_scanned();
            app.push_toast(msg, ToastKind::Success);
        }
        Err(e) => app.push_toast(format!("اصلاح گروهی ممکن نشد: {e}"), ToastKind::Error),
    }
}

fn apply_edits_rows(file: &mut ScannedFile, edits: Vec<Edit>) -> Result<(), String> {
    if edits.is_empty() {
        return Ok(());
    }
    scan::apply_edits(file, &edits)
}

/// جدول دسکتاپ/تبلت
fn desktop_table(
    app: &mut App,
    ui: &mut Ui,
    vis: &[usize],
    cols: &[Col],
    specs: &[Spec],
    fidx: usize,
    bp: Breakpoint,
    t: crate::theme::Tokens,
    actions: &mut Vec<Action>,
) {
    let _ = bp;
    let (mut tui, _) = w::sub_ui(ui, egui::vec2(ui.available_width(), ui.available_height()));
    let mut state = std::mem::take(&mut app.review.table);
    let target = app.review.target;
    let mut num = app.review.num.take();
    let mut text = app.review.text.take();
    let mut edits: Vec<Edit> = Vec::new();
    let mut start: Vec<Target> = Vec::new();
    let mut select: Vec<(usize, Option<usize>)> = Vec::new();
    let mut cancel = false;
    let file = &app.project.scanned[fidx];
    let out = table::show(
        &mut tui,
        "review",
        cols,
        vis.len(),
        &mut state,
        t.row_height,
        |ui, vr, c, rect, sel| {
            let r = vis[vr];
            let row = &file.rows[r];
            let spec = specs[c];
            let is_target = spec_target(spec).is_some_and(|f| target == Some((r, f)));
            if is_target {
                match spec {
                    Spec::Date | Spec::Credit | Spec::Debit | Spec::Single => {
                        if let Some(ed) = num.as_mut() {
                            let o = ed.show(ui, rect.shrink2(egui::vec2(2.0, 2.0)));
                            if o.committed {
                                edits.push(make_edit(r, spec, &ed.buffer, file));
                                start.clear();
                            }
                            if o.cancelled {
                                cancel = true;
                            }
                            if o.blurred {
                                if ed.valid() {
                                    edits.push(make_edit(r, spec, &ed.buffer, file));
                                } else {
                                    cancel = true;
                                }
                            }
                        }
                    }
                    _ => {
                        if let Some(ed) = text.as_mut() {
                            let o = ed.show(ui, rect.shrink2(egui::vec2(2.0, 2.0)));
                            if o.committed || o.blurred {
                                edits.push(Edit {
                                    row: r,
                                    field: spec_field(spec),
                                    value: EditValue::Text(ed.buffer.clone()),
                                });
                            }
                            if o.cancelled {
                                cancel = true;
                            }
                        }
                    }
                }
            } else {
                let cell = cell_for(spec, row, t);
                let resp =
                    table::draw_cell(ui, rect, egui::Id::unique("rc").with(r).with(c), &cell, sel);
                if resp.double_clicked() && editable(spec) {
                    start.push((r, spec_field(spec)));
                }
                if resp.clicked() {
                    select.push((r, Some(c)));
                }
            }
        },
    );
    let _ = bp;
    // انتخاب با کلیک روی ردیف (نه سلول) هم ردیف را انتخاب می‌کند
    for (vr, c) in &out.cell_clicks {
        if *c == usize::MAX {
            select.push((vis[*vr], None));
        }
    }
    app.review.table = state;
    app.review.num = num;
    app.review.text = text;
    if cancel {
        app.review.target = None;
        app.review.num = None;
        app.review.text = None;
    }
    if !edits.is_empty() {
        if let Some(f) = app.project.scanned.get_mut(fidx) {
            let n = edits.len();
            match scan::apply_edits(f, &edits) {
                Ok(()) => {
                    app.project.sync_from_scanned();
                    app.review.target = None;
                    app.review.num = None;
                    app.review.text = None;
                    app.push_toast(
                        format!("{} سلول اصلاح شد؛ جمع‌ها به‌روز شد.", w::fmt_num(n as i64)),
                        ToastKind::Success,
                    );
                }
                Err(e) => app.push_toast(format!("ثبت ویرایش ممکن نشد: {e}"), ToastKind::Error),
            }
        }
    }
    for (r, f) in start {
        begin_edit(app, fidx, r, f);
    }
    if let Some((r, c)) = select.last().copied() {
        app.review.table.selected = Some(r);
        app.review.table.selected_col = c;
    }
    let _ = actions;
}

/// موقعیت ردیف در فهرست قابل‌دید (۱-محور؛ ۰ اگر نه)
/// بریدن متن از انتها با «…» تا عرض (برای برچسب دکمه‌ها)
fn truncate_middle(ctx: &egui::Context, text: &str, size: f32, max_w: f32) -> String {
    let fid = crate::app::font(size);
    if crate::rtl::measure(ctx, text, fid.clone()).x <= max_w {
        return text.to_string();
    }
    let mut end = text.len();
    while end > 0 {
        if crate::rtl::measure(ctx, &text[..end], fid.clone()).x + 14.0 <= max_w {
            break;
        }
        end -= 1;
        while end > 0 && !text.is_char_boundary(end) {
            end -= 1;
        }
    }
    format!("{}…", &text[..end])
}

/// برگهٔ پایین: فهرست اصلاح‌های گروهی با دکمه‌های اجرا (گوشی)
fn banner_sheet(
    app: &mut App,
    ctx: &egui::Context,
    fidx: usize,
    t: crate::theme::Tokens,
    actions: &mut Vec<Action>,
) {
    let Some(f) = app.project.scanned.get(fidx) else {
        return;
    };
    let banners = group_fixes(f, fidx);
    egui::Area::new(egui::Id::unique("mghb-banner-sheet"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -8.0))
        .show(ctx, |ui| {
            let width = (ctx.content_rect().width() - 16.0).clamp(280.0, 520.0);
            let max_h = (ctx.content_rect().height() * 0.7).max(200.0);
            t.frame_float()
                .inner_margin(egui::Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.set_max_height(max_h);
                    w::row(ui, 40.0, |ui| {
                        w::h3(ui, "اصلاح‌های گروهی");
                        if w::icon_button_kind(ui, Icon::Close, w::Btn::Ghost, "بستن").clicked()
                        {
                            app.review.banner_sheet = false;
                        }
                    });
                    egui::ScrollArea::vertical()
                        .id_salt(egui::Id::unique("banner-sheet-body"))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (text, buttons) in banners {
                                w::row(ui, 64.0, |ui| {
                                    Icon::Warn.show(ui, 18.0, t.fix);
                                    let (r, _) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width().min(200.0), 50.0),
                                        egui::Sense::hover(),
                                    );
                                    let lines = rtl::wrap(
                                        ui.ctx(),
                                        &text,
                                        crate::app::font(t.type_.small),
                                        t.text2,
                                        r.width(),
                                    );
                                    let mut y = r.top();
                                    for (_, ln) in &lines {
                                        rtl::paint_line_at(
                                            &ui.painter().with_clip_rect(r),
                                            egui::pos2(r.right() - ln.size.x, y),
                                            ln,
                                        );
                                        y += ln.size.y + 2.0;
                                    }
                                    for (label, b) in buttons {
                                        if w::button(ui, &label, None, w::Btn::Secondary).clicked()
                                        {
                                            actions.push(Action::Banner(b));
                                            app.review.banner_sheet = false;
                                        }
                                    }
                                });
                            }
                        });
                });
        });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.review.banner_sheet = false;
    }
}

fn vis_pos(app: &App, r: usize) -> Option<usize> {
    let f = app.project.scanned.get(app.review.selected?)?;
    visible_rows(f, app.review.filter, &app.review.search)
        .iter()
        .position(|x| *x == r)
        .map(|p| p + 1)
}

fn spec_target(spec: Spec) -> Option<EditField> {
    Some(match spec {
        Spec::Date => EditField::Date,
        Spec::Credit => EditField::Credit,
        Spec::Debit => EditField::Debit,
        Spec::Single => EditField::Single,
        Spec::Desc => EditField::Desc,
        Spec::Reference => EditField::Reference,
        _ => return None,
    })
}

fn spec_field(spec: Spec) -> EditField {
    spec_target(spec).unwrap_or(EditField::Desc)
}

fn editable(spec: Spec) -> bool {
    spec_target(spec).is_some()
}

/// شروع ویرایش یک سلول (دوکلیک/F2/دکمه)
pub fn begin_edit(app: &mut App, fidx: usize, row: usize, field: EditField) {
    let Some(file) = app.project.scanned.get(fidx) else {
        return;
    };
    let Some(r) = file.rows.get(row) else { return };
    let (buf, numeric) = match field {
        EditField::Date => (r.date.raw.clone(), true),
        EditField::Credit => (r.credit.raw.clone(), true),
        EditField::Debit => (r.debit.raw.clone(), true),
        EditField::Single => (
            r.single.as_ref().map(|s| s.raw.clone()).unwrap_or_default(),
            true,
        ),
        EditField::Desc => (r.desc.clone(), false),
        EditField::Reference => (r.reference.clone().unwrap_or_default(), false),
        EditField::Direction | EditField::Included => return,
    };
    let id = egui::Id::unique("edit").with(row).with(field as u8);
    app.review.target = Some((row, field));
    if numeric {
        let kind = if field == EditField::Date {
            NumKind::Date
        } else {
            NumKind::Amount
        };
        app.review.num = Some(NumEditor::new(kind, &buf, id));
        app.review.text = None;
    } else {
        app.review.text = Some(TextEditor::new(&buf, id));
        app.review.num = None;
    }
}

/// ساخت Edit از بافر ویرایشگر
fn make_edit(r: usize, spec: Spec, buf: &str, file: &ScannedFile) -> Edit {
    match spec {
        Spec::Date => {
            let p = if file.date_style_forced {
                dates::parse_with_style(buf, file.date_style)
            } else {
                dates::parse_one(buf)
            };
            match p.date {
                Some(d) => Edit {
                    row: r,
                    field: EditField::Date,
                    value: EditValue::Date(d),
                },
                None => Edit {
                    row: r,
                    field: EditField::Date,
                    value: EditValue::Text(buf.to_string()),
                },
            }
        }
        Spec::Credit | Spec::Debit | Spec::Single => {
            let p = amounts::parse_one(buf);
            let v = p.value.unwrap_or(0);
            Edit {
                row: r,
                field: spec_field(spec),
                value: EditValue::Amount(v),
            }
        }
        _ => Edit {
            row: r,
            field: spec_field(spec),
            value: EditValue::Text(buf.to_string()),
        },
    }
}

/// سلول جدول از داده‌های ردیف
fn cell_for(spec: Spec, row: &ScannedRow, t: crate::theme::Tokens) -> Cell {
    let dim = row.user_excluded;
    let text3 = t.text3;
    let mut c = match spec {
        Spec::RowNo => Cell::num(table::row_no(row.index)),
        Spec::Date => {
            let shown = row
                .date
                .date
                .map(|d| d.to_persian_string())
                .unwrap_or_else(|| row.date.raw.clone());
            Cell::num(shown)
                .tone_or(date_tone(row))
                .edited_if(row.date.edited)
        }
        Spec::Desc => Cell::text(row.desc.clone()),
        Spec::Credit | Spec::Debit | Spec::Single => {
            let field = spec_field(spec);
            let (v, tone, raw, edited) = amount_tone(row, field);
            match v {
                Some(x) if !raw.is_empty() => {
                    Cell::num(w::fmt_num(if negative_in(row, field) { -x } else { x }))
                        .tone_or(tone)
                        .edited_if(edited)
                }
                Some(_) => Cell::num("۰"),
                None => Cell::text(raw.clone()).tone_or(tone.or(Some(Tone::Bad))),
            }
        }
        Spec::Direction => {
            let raw = row
                .direction
                .as_ref()
                .map(|d| d.raw.clone())
                .unwrap_or_default();
            let tone = if row
                .issues
                .iter()
                .any(|i| i.code == IssueCode::DirectionUnknown)
            {
                Some(Tone::Fix)
            } else if row
                .issues
                .iter()
                .any(|i| i.code == IssueCode::DirectionAssumed)
            {
                Some(Tone::Info)
            } else {
                None
            };
            Cell::text(raw)
                .tone_or(tone)
                .edited_if(row.direction.as_ref().map(|d| d.edited).unwrap_or(false))
        }
        Spec::Reference => Cell::text(row.reference.clone().unwrap_or_default()),
        Spec::DocNo => Cell::num(row.doc_no.clone().unwrap_or_default()),
        Spec::Balance => {
            let tone = row
                .issues
                .iter()
                .any(|i| i.code == IssueCode::BalanceMismatch)
                .then_some(Tone::Fix);
            match row.balance {
                Some(b) => Cell::num(w::fmt_num(b)).tone_or(tone),
                None => Cell::text("—"),
            }
        }
        Spec::Account => Cell::text(row.account.clone().unwrap_or_default()),
        Spec::Status => Cell::text(status_text(row)).tone(status_tone(row)),
    };
    if dim {
        c = c.color(text3);
    }
    c
}

impl Cell {
    fn tone_or(mut self, tone: Option<Tone>) -> Self {
        if let Some(t) = tone {
            self.tone = Some(t);
        }
        self
    }
}

/// منفی بودن یک سلول مبلغ (برداشت با علامت)
fn negative_in(row: &ScannedRow, field: EditField) -> bool {
    match field {
        EditField::Credit => row.credit.negative,
        EditField::Debit => row.debit.negative,
        EditField::Single => row.single.as_ref().map(|s| s.negative).unwrap_or(false),
        _ => false,
    }
}

/// نوار جمع (چسبان): جمع واریز/برداشت با شمارش بالارونده
fn totals_bar(app: &mut App, ui: &mut Ui, fidx: usize, vis_len: usize, t: crate::theme::Tokens) {
    let ctx = ui.ctx().clone();
    let Some(f) = app.project.scanned.get(fidx) else {
        return;
    };
    let (credit, debit) = (f.totals.sum_credit, f.totals.sum_debit);
    let ready = f.totals.ready;
    let rows = f.rows.len();
    let id = egui::Id::unique("totals").with(fidx);
    let credit_a = ctx.animate_value_with_time(id, credit as f32, 0.7) as i64;
    let debit_a = ctx.animate_value_with_time(id.with("d"), debit as f32, 0.7) as i64;
    let single = f.columns.iter().any(|c| c.role == ColumnRole::SingleAmount);
    let p = ui.painter().clone();
    // گوشی: دو سطر (واریز/برداشت) + آماده در سطر دوم؛ دسکتاپ: یک سطر با جداکننده
    if t.mobile {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 62.0), egui::Sense::hover());
        p.rect_filled(rect, t.r_card(), t.panel_fill);
        p.rect_stroke(
            rect,
            t.r_card(),
            egui::Stroke::new(1.0, t.card_border),
            egui::StrokeKind::Middle,
        );
        let c_line = rtl::layout_line(
            &ctx,
            &format!(
                "{}: {} ریال",
                f.kind.credit_label(),
                w::fmt_num(if single { credit } else { credit_a })
            ),
            crate::app::font_bold(t.type_.body),
            t.ok,
        );
        let d_line = rtl::layout_line(
            &ctx,
            &format!(
                "{}: {} ریال",
                f.kind.debit_label(),
                w::fmt_num(if single { debit } else { debit_a })
            ),
            crate::app::font_bold(t.type_.body),
            t.bad,
        );
        let r_line = rtl::layout_line(
            &ctx,
            &format!(
                "آماده {} از {}",
                w::fmt_num(ready as i64),
                w::fmt_num(rows as i64)
            ),
            crate::app::font(t.type_.small),
            t.text2,
        );
        let x0 = rect.right() - 12.0;
        let y1 = rect.top() + 4.0;
        let y2 = rect.top() + 30.0;
        rtl::paint_line_at(&p, egui::pos2(x0 - c_line.size.x, y1), &c_line);
        rtl::paint_line_at(&p, egui::pos2(x0 - d_line.size.x, y2), &d_line);
        // «آماده» در سطر اول، سمت چپ عدد واریز (فقط اگر جا باشد)
        let rx = x0 - c_line.size.x - 16.0 - r_line.size.x;
        if rx >= rect.left() + 12.0 {
            rtl::paint_line_at(
                &p,
                egui::pos2(rx, y1 + (c_line.size.y - r_line.size.y) / 2.0),
                &r_line,
            );
        }
        return;
    }
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::hover());
    p.rect_filled(rect, t.r_card(), theme::with_alpha(t.text3, 0.06));
    let mut x = rect.right() - 16.0;
    let mut items: Vec<(String, egui::Color32, bool)> = vec![
        (
            format!(
                "جمع {}: {} ریال",
                f.kind.credit_label(),
                w::fmt_num(if single { credit } else { credit_a })
            ),
            t.ok,
            true,
        ),
        (
            format!(
                "جمع {}: {} ریال",
                f.kind.debit_label(),
                w::fmt_num(if single { debit } else { debit_a })
            ),
            t.bad,
            true,
        ),
        (
            format!(
                "آماده {} از {}",
                w::fmt_num(ready as i64),
                w::fmt_num(rows as i64)
            ),
            t.text2,
            false,
        ),
        (
            format!("نمایش {} ردیف", w::fmt_num(vis_len as i64)),
            t.text3,
            false,
        ),
    ];
    if f.totals.edited_rows > 0 {
        items.push((
            format!("ویرایش‌شده {}", w::fmt_num(f.totals.edited_rows as i64)),
            t.accent,
            false,
        ));
    }
    for (text, color, bold) in items.iter() {
        let fid = if *bold {
            crate::app::font_bold(t.type_.body)
        } else {
            crate::app::font(t.type_.small)
        };
        let line = rtl::layout_line(&ctx, text, fid, *color);
        if x - line.size.x < rect.left() + 8.0 {
            break;
        }
        x -= line.size.x;
        rtl::paint_line_at(
            &p,
            egui::pos2(x, rect.center().y - line.size.y / 2.0),
            &line,
        );
        x -= 18.0;
        if x < rect.left() + 8.0 {
            break;
        }
        p.circle_filled(egui::pos2(x, rect.center().y), 2.0, t.text3);
        x -= 18.0;
    }
    let _ = items.len();
}

/// پذیرش مقدار اصلاح‌شدهٔ یک سلول (تبدیل به ویرایش کاربر → دیگر پرچم ندارد)
fn accept_repaired(app: &mut App, fidx: usize, r: usize, field: EditField) {
    let Some(file) = app.project.scanned.get_mut(fidx) else {
        return;
    };
    let Some(row) = file.rows.get(r) else { return };
    let edit = match field {
        EditField::Date => row.date.date.map(|d| Edit {
            row: r,
            field,
            value: EditValue::Date(d),
        }),
        EditField::Credit => row.credit.value.map(|v| Edit {
            row: r,
            field,
            value: EditValue::Amount(v),
        }),
        EditField::Debit => row.debit.value.map(|v| Edit {
            row: r,
            field,
            value: EditValue::Amount(v),
        }),
        EditField::Single => row.single.as_ref().and_then(|c| c.value).map(|v| Edit {
            row: r,
            field,
            value: EditValue::Amount(v),
        }),
        _ => None,
    };
    let Some(edit) = edit else {
        app.push_toast("مقدار اصلاح‌شده‌ای برای پذیرش نیست.", ToastKind::Info);
        return;
    };
    match scan::apply_edits(file, &[edit]) {
        Ok(()) => {
            app.project.sync_from_scanned();
            app.push_toast("مقدار اصلاح‌شده پذیرفته شد.", ToastKind::Success);
        }
        Err(e) => app.push_toast(format!("ثبت ممکن نشد: {e}"), ToastKind::Error),
    }
}

/// حرکت انتخاب ردیف در فهرست قابل‌دید (قبلی/بعدی)
fn step_row(app: &mut App, forward: bool) {
    let Some(fidx) = app.review.selected else {
        return;
    };
    let Some(file) = app.project.scanned.get(fidx) else {
        return;
    };
    let vis = visible_rows(file, app.review.filter, &app.review.search);
    if vis.is_empty() {
        return;
    }
    let cur = app
        .review
        .table
        .selected
        .and_then(|s| vis.iter().position(|r| *r == s));
    let next = match cur {
        Some(p) => {
            if forward {
                (p + 1).min(vis.len() - 1)
            } else {
                p.saturating_sub(1)
            }
        }
        None => 0,
    };
    app.review.table.selected = Some(vis[next]);
    app.review.table.scroll_to = Some(vis[next]);
    app.review.target = None;
    app.review.num = None;
    app.review.text = None;
}

/// بدنهٔ جزئیات یک ردیف (مشترک بین پنل دسکتاپ و برگهٔ گوشی)
fn details_body(
    app: &mut App,
    ui: &mut Ui,
    fidx: usize,
    t: crate::theme::Tokens,
    compact: bool,
    actions: &mut Vec<Action>,
) {
    let ctx = ui.ctx().clone();
    let Some(r) = app.review.table.selected else {
        w::label_weak(ui, "یک ردیف را برای دیدن جزئیات انتخاب کنید.");
        return;
    };
    let (
        date_shown,
        status,
        included,
        edited,
        credit,
        debit,
        reference,
        desc,
        balance,
        direction,
        codes,
    ) = {
        let Some(file) = app.project.scanned.get(fidx) else {
            return;
        };
        let Some(row) = file.rows.get(r) else { return };
        let (c, d) =
            scan::effective_amounts(row, file.overrides.positive_is_debit).unwrap_or((0, 0));
        (
            row.date
                .date
                .map(|x| x.to_persian_string())
                .unwrap_or_else(|| "—".into()),
            status_text(row),
            row.included,
            row.edited,
            c,
            d,
            row.reference.clone().unwrap_or_default(),
            row.desc.clone(),
            row.balance,
            row.direction.as_ref().map(|x| (x.raw.clone(), x.debit)),
            row.issues
                .iter()
                .map(|i| (i.code, i.severity, i.message.clone()))
                .collect::<Vec<_>>(),
        )
    };
    let single_layout = app.project.scanned[fidx]
        .columns
        .iter()
        .any(|c| c.role == ColumnRole::SingleAmount);
    let amount_field = if single_layout {
        EditField::Single
    } else if credit != 0 {
        EditField::Credit
    } else {
        EditField::Debit
    };
    // عنوان: ردیف + وضعیت + شامل
    w::row(ui, t.touch, |ui| {
        w::h3(ui, &format!("ردیف {}", table::row_no(r)));
        ui.add_space(4.0);
        w::status(ui, &status, status_tone(&app.project.scanned[fidx].rows[r]));
        if edited {
            Icon::Edit.paint(
                ui.painter(),
                egui::Rect::from_center_size(
                    egui::pos2(ui.cursor().max.x - 8.0, ui.cursor().center().y),
                    egui::vec2(16.0, 16.0),
                ),
                t.accent,
                1.75,
            );
            ui.add_space(16.0);
        }
        if !compact {
            let mut inc = included;
            w::label_s(ui, "در مغایرت‌گیری", t.type_.small, t.text2);
            w::switch(ui, &mut inc);
            if inc != included {
                actions.push(Action::ToggleInclude(r));
            }
        }
    });
    // مسئله‌ها
    if codes.is_empty() {
        w::row(ui, 28.0, |ui| {
            Icon::Ok.show(ui, 18.0, t.ok);
            w::label_s(ui, "این ردیف مشکلی ندارد.", t.type_.small, t.text2);
        });
    }
    for (code, sev, msg) in &codes {
        let tone = match sev {
            Severity::Red => Tone::Bad,
            Severity::Amber => Tone::Fix,
            Severity::Blue => Tone::Info,
        };
        w::row(ui, if compact { 40.0 } else { 28.0 }, |ui| {
            Icon::paint(
                match tone {
                    Tone::Bad => Icon::Error,
                    Tone::Fix => Icon::Warn,
                    _ => Icon::Info,
                },
                ui.painter(),
                egui::Rect::from_center_size(
                    egui::pos2(ui.cursor().max.x - 10.0, ui.cursor().center().y),
                    egui::vec2(16.0, 16.0),
                ),
                t.tone(tone),
                1.75,
            );
            ui.add_space(12.0);
            let wmax = (ui.available_width() - 120.0).max(120.0);
            let mut shown = msg.clone();
            let fid = crate::app::font(t.type_.small);
            while !shown.is_empty()
                && rtl::measure(&ctx, &format!("{shown}…"), fid.clone()).x > wmax
            {
                shown.pop();
            }
            if shown != *msg {
                shown.push('…');
            }
            let lab = w::label_s(ui, &shown, t.type_.small, t.text1);
            w::tip(&lab, msg);
            match code {
                IssueCode::DateInvalid | IssueCode::DateAmbiguous | IssueCode::DateRepaired => {
                    if w::button(ui, "ویرایش", Some(Icon::Edit), w::Btn::Secondary).clicked()
                    {
                        actions.push(Action::BeginEdit(r, EditField::Date));
                    }
                    if *code == IssueCode::DateRepaired
                        && w::button(ui, "پذیرش", Some(Icon::Check), w::Btn::Secondary).clicked()
                    {
                        actions.push(Action::AcceptRepaired(r, EditField::Date));
                    }
                }
                IssueCode::AmountInvalid
                | IssueCode::AmountAmbiguous
                | IssueCode::AmountRepaired
                | IssueCode::AmountMissing
                | IssueCode::AmountZero
                | IssueCode::AmountBoth => {
                    if w::button(ui, "ویرایش", Some(Icon::Edit), w::Btn::Secondary).clicked()
                    {
                        actions.push(Action::BeginEdit(r, amount_field));
                    }
                    if *code == IssueCode::AmountRepaired
                        && w::button(ui, "پذیرش", Some(Icon::Check), w::Btn::Secondary).clicked()
                    {
                        actions.push(Action::AcceptRepaired(r, amount_field));
                    }
                }
                IssueCode::DirectionUnknown | IssueCode::DirectionAssumed => {
                    if w::button(ui, "واریز", Some(Icon::Import), w::Btn::Secondary).clicked()
                    {
                        actions.push(Action::SetDirection(r, false));
                    }
                    if w::button(ui, "برداشت", Some(Icon::Export), w::Btn::Secondary).clicked()
                    {
                        actions.push(Action::SetDirection(r, true));
                    }
                }
                _ => {}
            }
        });
    }
    w::divider(ui);
    // فیلدها: هر فیلد یک ردیف (برچسب + مقدار/ویرایشگر + دکمهٔ ویرایش)
    let mut fields: Vec<(EditField, &'static str, String, bool)> = Vec::new();
    fields.push((EditField::Date, "تاریخ", date_shown.clone(), false));
    if !single_layout {
        fields.push((
            EditField::Credit,
            app.project.scanned[fidx].kind.credit_label(),
            if credit == 0 {
                "—".into()
            } else {
                w::fmt_num(credit)
            },
            true,
        ));
        fields.push((
            EditField::Debit,
            app.project.scanned[fidx].kind.debit_label(),
            if debit == 0 {
                "—".into()
            } else {
                w::fmt_num(debit)
            },
            true,
        ));
    } else {
        let v = if credit != 0 { credit } else { debit };
        fields.push((
            EditField::Single,
            "مبلغ",
            if v == 0 { "—".into() } else { w::fmt_num(v) },
            true,
        ));
    }
    fields.push((EditField::Desc, "شرح", desc.clone(), false));
    if !reference.is_empty() || !app.project.scanned[fidx].rows[r].reference.is_none() {
        fields.push((EditField::Reference, "شماره مرجع", reference.clone(), false));
    }
    let target = app.review.target;
    let mut start: Vec<EditField> = Vec::new();
    let mut edits: Vec<Edit> = Vec::new();
    let mut done = false;
    for (field, label, value, numeric) in fields {
        let editing = target == Some((r, field));
        w::row(ui, if compact { 52.0 } else { 40.0 }, |ui| {
            w::label_s(ui, label, t.type_.small, t.text3);
            let field_w = (ui.available_width() - 50.0).max(120.0);
            if editing {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(field_w, if compact { 44.0 } else { 34.0 }),
                    egui::Sense::click(),
                );
                let mut out = EditOut::default();
                if numeric {
                    if let Some(ed) = app.review.num.as_mut() {
                        out = ed.show(ui, rect);
                    }
                } else if let Some(ed) = app.review.text.as_mut() {
                    out = ed.show(ui, rect);
                }
                if out.committed
                    || (out.blurred && (app.review.num.as_ref().map(|e| e.valid()).unwrap_or(true)))
                {
                    edits.push(make_edit(
                        r,
                        spec_of(field),
                        &app.review
                            .num
                            .as_ref()
                            .map(|e| e.buffer.clone())
                            .or_else(|| app.review.text.as_ref().map(|e| e.buffer.clone()))
                            .unwrap_or_default(),
                        &app.project.scanned[fidx],
                    ));
                    done = true;
                }
                if out.cancelled {
                    done = true;
                }
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    done = true;
                }
            } else {
                let color = match field {
                    EditField::Date => {
                        date_tone(&app.project.scanned[fidx].rows[r]).map(|tn| t.tone(tn))
                    }
                    EditField::Credit | EditField::Debit | EditField::Single => {
                        amount_tone(&app.project.scanned[fidx].rows[r], field)
                            .1
                            .map(|tn| t.tone(tn))
                    }
                    _ => None,
                }
                .unwrap_or(t.text1);
                let lab = if numeric {
                    w::num_text(ui, &value, t.type_.body, color)
                } else {
                    w::label_s(ui, &value, t.type_.body, color)
                };
                w::tip(
                    &lab,
                    &format!("مقدار اصلی: {}", raw_of(app, fidx, r, field)),
                );
                lab.context_menu(|ui| {
                    if ui.button("ویرایش").clicked() {
                        start.push(field);
                        ui.close();
                    }
                });
                if w::icon_button(ui, Icon::Edit, "ویرایش").clicked() {
                    start.push(field);
                }
            }
        });
    }
    if done {
        app.review.target = None;
        app.review.num = None;
        app.review.text = None;
    }
    if let Some(f) = start.first().copied() {
        begin_edit(app, fidx, r, f);
    }
    if !edits.is_empty() {
        if let Some(file) = app.project.scanned.get_mut(fidx) {
            match scan::apply_edits(file, &edits) {
                Ok(()) => {
                    app.project.sync_from_scanned();
                    app.push_toast("تغییر ثبت شد؛ جمع‌ها به‌روز شد.", ToastKind::Success);
                }
                Err(e) => app.push_toast(format!("ثبت ویرایش ممکن نشد: {e}"), ToastKind::Error),
            }
        }
    }
    // مانده و جهت (نمایش)
    if let Some(b) = balance {
        w::row(ui, 28.0, |ui| {
            w::label_s(ui, "مانده", t.type_.small, t.text3);
            w::num_text(ui, &w::fmt_num(b), t.type_.small, t.text2);
        });
    }
    if let Some((raw, _)) = &direction {
        w::row(ui, 28.0, |ui| {
            w::label_s(ui, "جهت", t.type_.small, t.text3);
            w::label_s(ui, raw, t.type_.small, t.text2);
            if w::button(ui, "واریز", None, w::Btn::Ghost).clicked() {
                actions.push(Action::SetDirection(r, false));
            }
            if w::button(ui, "برداشت", None, w::Btn::Ghost).clicked() {
                actions.push(Action::SetDirection(r, true));
            }
        });
    }
    // اطلاعات فایل (سبک تاریخ و نقش ستون‌ها)
    w::divider(ui);
    w::section_title(ui, "تنظیمات ستون‌های فایل");
    let (date_style, date_forced, columns, file_meta) = {
        let f = &app.project.scanned[fidx];
        (
            f.date_style,
            f.date_style_forced,
            f.columns.clone(),
            format!(
                "{} · {} · ردیف سرستون {}",
                f.format.label_fa(),
                f.encoding.clone().unwrap_or_default(),
                f.header_row
                    .map(|h| to_persian_digits(&(h + 1).to_string()))
                    .unwrap_or_else(|| "—".into())
            ),
        )
    };
    w::label_weak(ui, &file_meta);
    w::row(ui, t.touch, |ui| {
        w::label_s(ui, "سبک تاریخ", t.type_.small, t.text3);
        let styles = dates::DateStyle::ALL;
        let labels: Vec<String> = styles.iter().map(|s| s.label_fa().to_string()).collect();
        let mut sel = styles.iter().position(|s| *s == date_style).unwrap_or(0);
        w::select(ui, &labels, &mut sel, "date-style");
        if styles[sel] != date_style || !date_forced {
            actions.push(Action::DateStyle(Some(styles[sel])));
        }
        if date_forced && w::icon_button(ui, Icon::Refresh, "تشخیص خودکار").clicked() {
            actions.push(Action::DateStyle(None));
        }
    });
    // نقش ستون‌ها
    for c in &columns {
        let col_idx = c.index;
        let header = if c.header.is_empty() {
            format!("ستون {}", to_persian_digits(&(c.index + 1).to_string()))
        } else {
            c.header.clone()
        };
        let role = c.role;
        w::row(ui, t.touch, |ui| {
            w::label_right(ui, &header, 120.0, t.type_.small, t.text2);
            let roles = [
                ColumnRole::Date,
                ColumnRole::Description,
                ColumnRole::Credit,
                ColumnRole::Debit,
                ColumnRole::SingleAmount,
                ColumnRole::Direction,
                ColumnRole::Reference,
                ColumnRole::Balance,
                ColumnRole::DocNo,
                ColumnRole::Account,
                ColumnRole::Ignore,
            ];
            let labels: Vec<String> = roles
                .iter()
                .map(|r| role_label(*r, fidx, app).to_string())
                .collect();
            let mut sel = roles
                .iter()
                .position(|x| *x == role)
                .unwrap_or(roles.len() - 1);
            w::select(ui, &labels, &mut sel, "role");
            if roles[sel] != role {
                actions.push(Action::Role(col_idx, roles[sel]));
            }
        });
    }
}

fn spec_of(field: EditField) -> Spec {
    match field {
        EditField::Date => Spec::Date,
        EditField::Credit => Spec::Credit,
        EditField::Debit => Spec::Debit,
        EditField::Single => Spec::Single,
        _ => Spec::Desc,
    }
}

fn raw_of(app: &App, fidx: usize, r: usize, field: EditField) -> String {
    let Some(row) = app.project.scanned.get(fidx).and_then(|f| f.rows.get(r)) else {
        return "—".into();
    };
    match field {
        EditField::Date => row.date.raw.clone(),
        EditField::Credit => row.credit.raw.clone(),
        EditField::Debit => row.debit.raw.clone(),
        EditField::Single => row
            .single
            .as_ref()
            .map(|s| s.raw.clone())
            .unwrap_or_default(),
        EditField::Desc => row.desc.clone(),
        EditField::Reference => row.reference.clone().unwrap_or_default(),
        _ => "—".into(),
    }
}

fn role_label(role: ColumnRole, fidx: usize, app: &App) -> String {
    let kind = app
        .project
        .scanned
        .get(fidx)
        .map(|f| f.kind)
        .unwrap_or(SourceKind::Bank);
    match role {
        ColumnRole::Date => "تاریخ".into(),
        ColumnRole::Description => "شرح".into(),
        ColumnRole::Credit => kind.credit_label().into(),
        ColumnRole::Debit => kind.debit_label().into(),
        ColumnRole::SingleAmount => "مبلغ واحد".into(),
        ColumnRole::Direction => "جهت".into(),
        ColumnRole::Reference => "شماره مرجع".into(),
        ColumnRole::Balance => "مانده".into(),
        ColumnRole::DocNo => "شماره سند".into(),
        ColumnRole::Account => "کد حساب".into(),
        ColumnRole::Ignore => "نادیده".into(),
    }
}

/// پنل جزئیات ردیف انتخاب‌شده (دسکتاپ): پنل شیشه‌ای با اسکرول
fn details_pane(
    app: &mut App,
    ui: &mut Ui,
    fidx: usize,
    t: crate::theme::Tokens,
    actions: &mut Vec<Action>,
) {
    let p = ui.painter().clone();
    let rect = ui.max_rect();
    p.rect_filled(rect, t.r_card(), theme::with_alpha(t.text3, 0.04));
    // ناوبری قبلی/بعدی
    w::row(ui, t.touch, |ui| {
        w::label_b(ui, "جزئیات ردیف", t.type_.body, t.text2);
        if w::icon_button(ui, Icon::ChevronUp, "ردیف قبلی").clicked() {
            actions.push(Action::PrevRow);
        }
        if w::icon_button(ui, Icon::ChevronDown, "ردیف بعدی").clicked() {
            actions.push(Action::NextRow);
        }
    });
    egui::ScrollArea::vertical()
        .id_salt(egui::Id::unique("details"))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            details_body(app, ui, fidx, t, false, actions);
        });
}

/// برگهٔ پایین جزئیات (گوشی): ۷۰٪ ارتفاع، دکمه‌های بزرگ
fn sheet(
    app: &mut App,
    ctx: &egui::Context,
    fidx: usize,
    t: crate::theme::Tokens,
    actions: &mut Vec<Action>,
) {
    let screen = ctx.content_rect();
    let h = (screen.height() * 0.72).min(560.0);
    egui::Area::new(egui::Id::unique("mghb-sheet"))
        .order(egui::Order::Middle)
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -64.0))
        .fade_in(true)
        .constrain(true)
        .show(ctx, |ui| {
            let frame = t
                .frame_float()
                .inner_margin(egui::Margin::symmetric(14, 12));
            let resp = frame.show(ui, |ui| {
                ui.set_max_width(screen.width() - 16.0);
                ui.set_max_height(h);
                w::row(ui, 52.0, |ui| {
                    w::h3(ui, "جزئیات ردیف");
                    if w::icon_button(ui, Icon::ChevronUp, "ردیف قبلی").clicked() {
                        actions.push(Action::PrevRow);
                    }
                    if w::icon_button(ui, Icon::ChevronDown, "ردیف بعدی").clicked() {
                        actions.push(Action::NextRow);
                    }
                    if w::icon_button_kind(ui, Icon::Close, w::Btn::Secondary, "بستن").clicked()
                    {
                        actions.push(Action::CloseSheet);
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt(egui::Id::unique("sheet-body"))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        details_body(app, ui, fidx, t, true, actions);
                    });
            });
            let rect = resp.response.rect;
            w::paint_shine(ui, rect, t.r_float(), t);
        });
}

/// فهرست کارتی (گوشی): هر ردیف یک کارت ۷۲pt با تاریخ/شرح/مبلغ/وضعیت
fn cards(
    app: &mut App,
    ui: &mut Ui,
    vis: &[usize],
    fidx: usize,
    t: crate::theme::Tokens,
    actions: &mut Vec<Action>,
) {
    let row_h = 88.0;
    let card_h = row_h - 8.0;
    let file = &app.project.scanned[fidx];
    let single = file
        .columns
        .iter()
        .any(|c| c.role == ColumnRole::SingleAmount);
    let mut select: Option<usize> = None;
    let p = ui.painter().clone();
    egui::ScrollArea::vertical()
        .id_salt(egui::Id::unique("review-cards"))
        .auto_shrink([false, false])
        .show_rows(ui, row_h, vis.len(), |ui, range| {
            let width = ui.available_width().min(ui.max_rect().width());
            for vr in range {
                let r = vis[vr];
                let row = &file.rows[r];
                let sel = app.review.table.selected == Some(r);
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(width, card_h), egui::Sense::click());
                let hov = ui
                    .ctx()
                    .animate_bool_with_time(resp.id, resp.hovered(), 0.08);
                let fill = if sel {
                    theme::with_alpha(t.accent, 0.16)
                } else {
                    theme::mix(theme::with_alpha(t.text3, 0.05), t.pressed, hov)
                };
                p.rect_filled(rect, t.r_card(), fill);
                p.rect_stroke(
                    rect,
                    t.r_card(),
                    egui::Stroke::new(1.0, if sel { t.accent } else { t.card_border }),
                    egui::StrokeKind::Middle,
                );
                let tone = status_tone(row);
                // نوار وضعیت در لبهٔ راست
                p.rect_filled(
                    Rect::from_min_max(
                        egui::pos2(rect.right() - 3.0, rect.top() + 6.0),
                        egui::pos2(rect.right(), rect.bottom() - 6.0),
                    ),
                    egui::CornerRadius::same(2),
                    t.tone(tone),
                );
                let (c, d) = scan::effective_amounts(row, file.overrides.positive_is_debit)
                    .unwrap_or((0, 0));
                let pad = 14.0;
                let x_right = rect.right() - pad;
                // سطر ۱: تاریخ (راست) + وضعیت (کنار آن)
                let date = row
                    .date
                    .date
                    .map(|x| x.to_persian_string())
                    .unwrap_or_else(|| row.date.raw.clone());
                let date_fid = crate::widgets::num_font(t.type_.small, false);
                let dl = rtl::layout_line(
                    ui.ctx(),
                    &date,
                    date_fid.clone(),
                    date_tone(row).map(|tn| t.tone(tn)).unwrap_or(t.text2),
                );
                let y1 = rect.top() + 7.0;
                rtl::paint_line_at(&p, egui::pos2(x_right - dl.size.x, y1), &dl);
                let st = status_text(row);
                let sl = rtl::layout_line(
                    ui.ctx(),
                    &st,
                    crate::app::font(t.type_.caption),
                    t.tone(tone),
                );
                rtl::paint_line_at(
                    &p,
                    egui::pos2(
                        x_right - dl.size.x - 10.0 - sl.size.x,
                        y1 + (dl.size.y - sl.size.y) / 2.0,
                    ),
                    &sl,
                );
                // سطر ۲: شرح (بریده) در مستطیل صریح
                let desc_r = Rect::from_min_max(
                    egui::pos2(rect.left() + pad, rect.top() + 27.0),
                    egui::pos2(x_right, rect.top() + 27.0 + t.type_.body * 1.5),
                );
                w::paint_text_right(
                    ui,
                    desc_r,
                    &row.desc,
                    crate::app::font(t.type_.body),
                    t.text1,
                );
                // سطر ۳: مبلغ
                let amt = if single {
                    if c != 0 {
                        w::fmt_num(c)
                    } else {
                        w::fmt_num(d)
                    }
                } else {
                    let mut s = String::new();
                    if c != 0 {
                        s.push_str(&format!("+{}", w::fmt_num(c)));
                    }
                    if d != 0 {
                        if !s.is_empty() {
                            s.push(' ');
                        }
                        s.push_str(&format!("−{}", w::fmt_num(d)));
                    }
                    s
                };
                let amt = if amt.is_empty() {
                    "—".to_string()
                } else {
                    amt
                };
                let al = rtl::layout_line(
                    ui.ctx(),
                    &amt,
                    crate::widgets::num_font(t.type_.body, true),
                    t.text1,
                );
                rtl::paint_line_at(
                    &p,
                    egui::pos2(x_right - al.size.x, rect.bottom() - 7.0 - al.size.y),
                    &al,
                );
                if resp.clicked() {
                    select = Some(r);
                }
                w::tip(
                    &resp,
                    &row.issues
                        .iter()
                        .map(|i| i.message.as_str())
                        .collect::<Vec<_>>()
                        .join("؛ "),
                );
            }
        });
    if let Some(r) = select {
        app.review.table.selected = Some(r);
        app.review.sheet = true;
    }
    let _ = actions;
}

/// حالت خالی: هیچ فایلی اسکن نشده
fn empty_state(app: &mut App, ui: &mut Ui, bp: Breakpoint, t: crate::theme::Tokens) {
    let ctx = ui.ctx().clone();
    let w_avail = ui.available_width();
    let mut add_bank = false;
    let mut add_ledger = false;
    let mut demo = false;
    w::row_w(ui, w_avail.min(560.0), 240.0, |ui| {
        w::card(
            ui,
            w_avail.min(560.0) - 8.0,
            240.0,
            Some("فایل‌های اسکن‌شده"),
            Some("هر فایل جداگانه بازبینی و ویرایش می‌شود"),
            |ui| {
                ui.set_width(ui.available_width());
                Icon::Import.paint(
                    ui.painter(),
                    egui::Rect::from_center_size(
                        egui::pos2(ui.cursor().max.x - 24.0, ui.cursor().min.y + 24.0),
                        egui::vec2(36.0, 36.0),
                    ),
                    t.accent,
                    1.75,
                );
                ui.add_space(44.0);
                w::label_wrap(ui, "هنوز فایلی وارد نشده است. گردش حساب بانک (CSV/Excel/PDF) یا دفتر روزنامه را اضافه کنید؛ همه چیز فقط روی دستگاه شما پردازش می‌شود.", t.type_.body, t.text2);
                ui.add_space(8.0);
                w::row(ui, t.touch, |ui| {
                    if w::button(ui, "افزودن فایل بانک", Some(Icon::Plus), w::Btn::Primary)
                        .clicked()
                    {
                        add_bank = true;
                    }
                    if w::button(ui, "افزودن فایل دفتر", Some(Icon::Book), w::Btn::Secondary)
                        .clicked()
                    {
                        add_ledger = true;
                    }
                    if w::button(ui, "دادهٔ نمونه", Some(Icon::Spark), w::Btn::Ghost).clicked()
                    {
                        demo = true;
                    }
                });
                ui.add_space(4.0);
                w::label_weak(ui, "پشتیبانی: ارقام فارسی/انگلیسی، تاریخ‌های شمسی با هر جداکننده، اعشار و هزارگان، مانده و شماره مرجع.");
            },
        );
    });
    let _ = bp;
    if add_bank {
        pick_and_scan(app, SourceKind::Bank, &ctx);
    }
    if add_ledger {
        pick_and_scan(app, SourceKind::Ledger, &ctx);
    }
    if demo {
        app.load_review_sample();
        app.review.filter = Filter::All;
    }
}

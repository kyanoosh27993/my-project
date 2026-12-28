//! موتور متن راست‌به‌چپ — چیدمان صحیح ترکیب «فارسی + عدد + لاتین».
//!
//! چرا این ماژول وجود دارد؟ egui 0.38 **هیچ الگوریتم bidi (UAX#9) ندارد**: کل رشته با harfrust در یک
//! run شکل می‌گیرد و گلیف‌ها به ترتیب بصری چاپ می‌شوند. نتیجه در ترکیب‌های واقعی بانکی غلط است؛
//! مثلاً «۵٬۰۰۰٬۰۰۰ ریال» به شکل «۵٬۰۰۰٬۰۰۰,ریال» یا گروه‌های عدد جابه‌جا («۰۰۰٬۰۰۰٬۵») نمایش
//! داده می‌شود و «۱۴۰۳/۰۵/۱۲» در جمله با «۱۲/۰۵/۱۴۰۳» جابه‌جا می‌شود (شواهد: اسکرین‌شات‌های
//! ریلیز v2.1.0 و بازتولید محلی زیر Xvfb).
//!
//! راه‌حل: متن به «قطعه» (Segment) شکسته می‌شود — هر قطعه یا **راست‌به‌چپ** (حروف فارسی/عربی و
//! نویسه‌های خنثی) است یا **چپ‌به‌راست** (ارقام و حروف لاتین به‌همراه اتصال‌دهنده‌های میان‌شان مثل
//! `,` `.` `/` `-` `:` `٬` `٫`). هر قطعه جداگانه شکل می‌گیرد (قطعهٔ فارسی RTL، قطعهٔ عددی LTR) و
//! سپس قطعه‌ها از راست به چپ (یا چپ به راست برای متن با پایهٔ لاتین) کنار هم گذاشته می‌شوند.
//! این دقیقاً رفتار bidi استاندارد برای متن تک‌سطحی است و به هیچ bidi داخلی موتور وابسته نیست.

use eframe::egui;
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Color32, FontId, Pos2, Rect, Response, Sense, Ui, Vec2};

// ---------------------------------------------------------------------------
// قطعه‌بندی (منطق خالص — بدون egui — و قابل آزمون واحد)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// راست‌به‌چپ: حروف فارسی/عربی و خنثی‌های پیرامون
    Rtl,
    /// چپ‌به‌راست: عدد/لاتین + اتصال‌دهنده‌های میان‌شان
    Ltr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Segment<'a> {
    pub text: &'a str,
    pub dir: Dir,
}

fn is_rtl_letter(c: char) -> bool {
    let u = c as u32;
    let in_rtl_block = (0x0590..=0x08FF).contains(&u)   // Hebrew, Arabic, Syriac, Thaana, N'Ko…
        || (0xFB1D..=0xFB4F).contains(&u)               // Hebrew presentation forms
        || (0xFB50..=0xFDFF).contains(&u)               // Arabic presentation forms A
        || (0xFE70..=0xFEFF).contains(&u)               // Arabic presentation forms B
        || (0x10800..=0x10FFF).contains(&u)             // other RTL scripts
        || (0x1E800..=0x1EFFF).contains(&u);
    in_rtl_block && c.is_alphabetic() && !c.is_numeric()
}

fn is_digit(c: char) -> bool {
    c.is_numeric() && !c.is_alphabetic()
}

fn is_ltr_letter(c: char) -> bool {
    c.is_alphabetic() && !is_rtl_letter(c) && !c.is_numeric()
}

/// اتصال‌دهندهٔ عدد/لاتین: فقط وقتی بین دو نویسهٔ «رقم/حرف» بیاید قطعهٔ LTR را می‌سازد.
fn is_connector(c: char) -> bool {
    matches!(
        c,
        ',' | '.'
            | '/'
            | '\\'
            | '-'
            | ':'
            | '_'
            | '+'
            | '%'
            | '\''
            | '\u{2019}'
            | '\u{066C}'
            | '\u{066B}' // ٬ ٫
    )
}

/// فاصلهٔ ساده بین دو گروه رقمی به شکل «۴ ۰۰۰ ۰۰۰» به‌عنوان جداکنندهٔ هزارگان در نظر گرفته می‌شود
/// (فقط اگر گروه بعد دقیقاً سه رقمی باشد — تا جمله‌های عادی تغییر نکنند).
fn is_thousand_space(text: &[char], i: usize) -> bool {
    if i == 0 || i + 1 >= text.len() {
        return false;
    }
    if !is_digit(text[i - 1]) || !is_digit(text[i + 1]) {
        return false;
    }
    // طول گروه بعدی
    let mut next_len = 0usize;
    let mut j = i + 1;
    while j < text.len() && is_digit(text[j]) {
        next_len += 1;
        j += 1;
    }
    // طول گروه قبلی حداکثر ۳
    let mut prev_len = 0usize;
    let mut k = i;
    while k > 0 && is_digit(text[k - 1]) && prev_len < 4 {
        prev_len += 1;
        k -= 1;
    }
    next_len == 3 && prev_len <= 3
}

fn is_letter_any(c: char) -> bool {
    is_rtl_letter(c) || is_ltr_letter(c)
}

/// متن را به قطعه‌های جهت‌دار می‌شکند (طول کل قطعه‌ها = متن اصلی، بدون گپ و هم‌پوشانی).
pub fn segments(text: &str) -> Vec<Segment<'_>> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    if n == 0 {
        return Vec::new();
    }
    let mut byte_of: Vec<usize> = Vec::with_capacity(n + 1);
    byte_of.push(0);
    for c in &chars {
        byte_of.push(byte_of.last().unwrap() + c.len_utf8());
    }

    // پرچم LTR برای هر نویسه
    let mut ltr = vec![false; n];

    // یونیت‌های LTR: رقم/حرف لاتین + اتصال‌دهنده‌های بین دو عضو
    let mut i = 0usize;
    while i < n {
        let c = chars[i];
        let alnum = is_digit(c) || is_ltr_letter(c);
        if !alnum {
            i += 1;
            continue;
        }
        // شروع یک یونیت
        let start = i;
        let mut last_member_end = i + 1; // انتهای آخرین عضو (رقم/حرف)
        let mut j = i + 1;
        loop {
            // عضو‌های بعدی: اتصال‌دهنده‌های متوالی فقط وقتی بعد از آن‌ها عضو دیگری بیاید
            let conn_start = j;
            while j < n
                && (is_connector(chars[j]) || (chars[j] == ' ' && is_thousand_space(&chars, j)))
            {
                j += 1;
            }
            if j > conn_start && j < n && (is_digit(chars[j]) || is_ltr_letter(chars[j])) {
                for f in &mut ltr[conn_start..j] {
                    *f = true;
                }
            } else {
                break;
            }
            while j < n && (is_digit(chars[j]) || is_ltr_letter(chars[j])) {
                j += 1;
            }
            last_member_end = j;
            if j >= n {
                break;
            }
        }
        for f in &mut ltr[start..last_member_end] {
            *f = true;
        }
        // پسوند متصل: ٪ % ) ] }
        let mut e = last_member_end;
        while e < n && matches!(chars[e], '%' | '\u{066A}' | ')' | ']' | '}') {
            ltr[e] = true;
            e += 1;
        }
        // پیشوند متصل: ( [ ] و علامت - + فقط اگر قبل از آن حرف نباشد
        let mut s = start;
        while s > 0
            && matches!(chars[s - 1], '(' | '[' | '{' | '-' | '+')
            && (s - 1 == 0 || !is_letter_any(chars[s - 2]))
        {
            s -= 1;
            ltr[s] = true;
        }
        i = last_member_end.max(i + 1);
    }

    // جهت پایه: اولین حرف قوی (عربی → RTL، لاتین → LTR). بدون حرف قوی → RTL.
    let mut base = Dir::Rtl;
    for c in &chars {
        if is_rtl_letter(*c) {
            base = Dir::Rtl;
            break;
        }
        if is_ltr_letter(*c) {
            base = Dir::Ltr;
            break;
        }
    }

    // جهت هر نویسه: قوی‌ها صریح، خنثی‌ها با قاعدهٔ N1 (جهت دو طرف یکسان → همان جهت؛ وگرنه جهت پایه)
    let mut dirs: Vec<Option<Dir>> = (0..n)
        .map(|i| {
            if ltr[i] {
                Some(Dir::Ltr)
            } else if is_rtl_letter(chars[i]) {
                Some(Dir::Rtl)
            } else {
                None
            }
        })
        .collect();
    let mut i = 0usize;
    while i < n {
        if dirs[i].is_none() {
            let mut j = i;
            while j < n && dirs[j].is_none() {
                j += 1;
            }
            let prev = if i == 0 { None } else { dirs[i - 1] };
            let next = if j == n { None } else { dirs[j] };
            let fill = match (prev, next) {
                (Some(a), Some(b)) if a == b => a,
                (Some(a), None) => a,
                (None, Some(b)) => b,
                _ => base,
            };
            for d in &mut dirs[i..j] {
                *d = Some(fill);
            }
            i = j;
        } else {
            i += 1;
        }
    }

    // ادغام نویسه‌های هم‌جهت
    let mut out: Vec<Segment> = Vec::new();
    let mut seg_start = 0usize;
    let mut cur = dirs[0].unwrap_or(base);
    for i in 0..n {
        let d = dirs[i].unwrap_or(base);
        if i > 0 && d != cur {
            out.push(Segment {
                text: &text[byte_of[seg_start]..byte_of[i]],
                dir: cur,
            });
            seg_start = i;
        }
        cur = d;
    }
    out.push(Segment {
        text: &text[byte_of[seg_start]..byte_of[n]],
        dir: cur,
    });
    out
}

/// جهت پایهٔ متن (برای ترتیب چیدمان قطعه‌ها)
pub fn base_dir(text: &str) -> Dir {
    for c in text.chars() {
        if is_rtl_letter(c) {
            return Dir::Rtl;
        }
        if is_ltr_letter(c) {
            return Dir::Ltr;
        }
    }
    Dir::Rtl
}

// ---------------------------------------------------------------------------
// شکل‌دهی با جهت تضمینی
// ---------------------------------------------------------------------------

/// ارقام غیر ASCII (فارسی/عربی و هر رقم دیگر) → ASCII
pub fn ascii_digits(s: &str) -> String {
    if s.is_ascii() {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        // char::to_digit فقط ASCII را می‌شناسد → بازه‌های رقم فارسی/عربی صریح
        let d = match c {
            '\u{06F0}'..='\u{06F9}' => Some(c as u32 - 0x06F0),
            '\u{0660}'..='\u{0669}' => Some(c as u32 - 0x0660),
            // جداکننده‌ها و درصد عربی هم «اسکریپت عربی» هستند و جهت RTL را تحریک می‌کنند
            '\u{066C}' => {
                out.push(',');
                continue;
            }
            '\u{066B}' => {
                out.push('.');
                continue;
            }
            '\u{066A}' => {
                out.push('%');
                continue;
            }
            _ => None,
        };
        match d.map(|d| d) {
            Some(d) => out.push(char::from_digit(d, 10).unwrap_or(c)),
            None => out.push(c),
        }
    }
    out
}

/// فونت «Num» معادل یک فونت (گلیف رقم ASCII → رقم فارسی). `None` اگر معادلی ثبت نشده باشد.
pub fn num_font_id(font_id: &FontId) -> Option<FontId> {
    use egui::FontFamily::Name;
    let fam = match &font_id.family {
        Name(n) => match n.as_ref() {
            crate::app::FAMILY_BOLD => crate::app::FAMILY_NUM_BOLD,
            crate::app::FAMILY_REGULAR => crate::app::FAMILY_NUM_REGULAR,
            // فونت Num خودش هم باید به تبدیل ASCII برسد (وگرنه harfrust رشتهٔ فقط-رقمی را معکوس می‌کند)
            crate::app::FAMILY_NUM_BOLD => crate::app::FAMILY_NUM_BOLD,
            crate::app::FAMILY_NUM_REGULAR => crate::app::FAMILY_NUM_REGULAR,
            _ => return None,
        },
        egui::FontFamily::Proportional => crate::app::FAMILY_NUM_REGULAR,
        _ => return None,
    };
    Some(FontId::new(font_id.size, Name(fam.into())))
}

/// متنِ شکل‌دهی‌شده و فونتِ هر قطعه:
/// - قطعهٔ LTR با رقم غیر ASCII → متن با رقم ASCII + فونت Num (جهت LTR تضمینی، گلیف فارسی)
/// - بقیه → متن اصلی + فونت اصلی
fn shaping_of(text: &str, dir: Dir, font_id: &FontId) -> (String, FontId) {
    if dir == Dir::Ltr {
        let ascii = ascii_digits(text);
        if ascii != text {
            if let Some(nf) = num_font_id(font_id) {
                return (ascii, nf);
            }
        }
    }
    (text.to_string(), font_id.clone())
}

// ---------------------------------------------------------------------------
// چیدمان یک خط (بدون شکست خط) و نقاشی
// ---------------------------------------------------------------------------

/// یک قطعهٔ چیده‌شده: گلی + مکان افقی داخل خط
#[derive(Clone)]
pub struct PlacedRun {
    pub galley: std::sync::Arc<egui::Galley>,
    pub x: f32,
    pub dir: Dir,
    /// بایت آغاز قطعه در متن اصلی (برای ویرایشگر)
    pub byte_start: usize,
    pub byte_end: usize,
}

/// یک خط چیده‌شده (بدون شکست)
#[derive(Clone)]
pub struct LaidLine {
    pub runs: Vec<PlacedRun>,
    pub size: Vec2,
    /// جهت پایه
    pub base: Dir,
}

impl LaidLine {
    pub fn width(&self) -> f32 {
        self.size.x
    }
    pub fn height(&self) -> f32 {
        self.size.y
    }
}

fn no_wrap_job(text: String, font_id: FontId, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::single_section(text, TextFormat::simple(font_id, color));
    job.wrap = TextWrapping::no_max_width();
    job
}

/// چیدمان یک خط متن (بدون شکست) — هر قطعه جداگانه شکل می‌گیرد.
pub fn layout_line(ctx: &egui::Context, text: &str, font_id: FontId, color: Color32) -> LaidLine {
    layout_line_offset(ctx, text, font_id, color, 0)
}

/// مثل [`layout_line`] با افست بایتی شروع (برای کلمه‌ای از یک متن بزرگ‌تر).
pub fn layout_line_offset(
    ctx: &egui::Context,
    text: &str,
    font_id: FontId,
    color: Color32,
    byte_offset: usize,
) -> LaidLine {
    let mut runs = Vec::new();
    let mut x = 0.0f32;
    let mut height = 0.0f32;
    let segs = segments(text);
    let base = base_dir(text);
    // ترتیب بصری: RTL → معکوس؛ LTR → منطقی
    let order: Vec<Segment<'_>> = if base == Dir::Rtl {
        segs.iter().rev().copied().collect()
    } else {
        segs.clone()
    };
    for seg in order {
        if seg.text.is_empty() {
            continue;
        }
        let (shaped_text, seg_font) = shaping_of(seg.text, seg.dir, &font_id);
        let galley = ctx.fonts_mut(|f| f.layout_job(no_wrap_job(shaped_text, seg_font, color)));
        let w = galley.rect.width();
        let h = galley.rect.height();
        let byte_start = seg.text.as_ptr() as usize - text.as_ptr() as usize + byte_offset;
        let byte_end = byte_start + seg.text.len();
        runs.push(PlacedRun {
            galley,
            x,
            dir: seg.dir,
            byte_start,
            byte_end,
        });
        x += w;
        height = height.max(h);
    }
    LaidLine {
        runs,
        size: Vec2::new(x, height),
        base,
    }
}

/// نقاشی یک خط چیده‌شده در مختصات داده‌شده (بالا-چپ خط)
pub fn paint_line(ui: &Ui, pos: Pos2, line: &LaidLine) {
    let painter = ui.painter_at(Rect::from_min_size(pos, line.size));
    for run in &line.runs {
        painter.galley(
            pos + Vec2::new(run.x, 0.0),
            run.galley.clone(),
            Color32::PLACEHOLDER,
        );
    }
}

/// نقاشی با رنگ جایگزین (برای حالت disabled/weak) — رنگ داخل گلی اعمال می‌شود، پس برای رنگ‌های
/// متفاوت باید [`layout_line`] با آن رنگ صدا زده شود.
pub fn paint_line_at(painter: &egui::Painter, pos: Pos2, line: &LaidLine) {
    for run in &line.runs {
        painter.galley(
            pos + Vec2::new(run.x, 0.0),
            run.galley.clone(),
            Color32::PLACEHOLDER,
        );
    }
}

/// اندازهٔ یک خط متن
pub fn measure(ctx: &egui::Context, text: &str, font_id: FontId) -> Vec2 {
    if text.is_empty() {
        return Vec2::ZERO;
    }
    let h = ctx.fonts_mut(|f| f.row_height(&font_id));
    layout_line(ctx, text, font_id, Color32::PLACEHOLDER)
        .size
        .max(Vec2::new(0.0, h))
}

/// ویجت برچسب تک‌خطی (بدون شکست) — درست مثل `ui.label` اما با موتور RTL خودم.
pub fn label(ui: &mut Ui, text: &str, font_id: FontId, color: Color32) -> Response {
    let line = layout_line(ui.ctx(), text, font_id, color);
    let (rect, resp) = ui.allocate_exact_size(line.size, Sense::hover());
    paint_line(ui, rect.min, &line);
    resp
}

/// برچسب تک‌خطی با سقف عرض و «…» در صورت سرریز
pub fn label_truncated(
    ui: &mut Ui,
    text: &str,
    font_id: FontId,
    color: Color32,
    max_width: f32,
) -> Response {
    let h = ctx_row_height(ui.ctx(), &font_id);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(max_width, h), Sense::hover());
    let line = layout_line(ui.ctx(), text, font_id.clone(), color);
    if line.width() <= max_width {
        paint_line(ui, rect.min, &line);
    } else {
        let ell = layout_line(ui.ctx(), "…", font_id, color);
        let avail = (max_width - ell.width()).max(0.0);
        // از ابتدای بصری (سمت شروع) قطعه‌ها را می‌گذاریم تا جا شویم
        let mut x = 0.0f32;
        let mut visible = 0usize;
        for run in &line.runs {
            let w = run.galley.rect.width();
            if x + w <= avail {
                x += w;
                visible += 1;
            } else {
                break;
            }
        }
        let painter = ui.painter_at(rect);
        for run in &line.runs[..visible] {
            painter.galley(
                rect.min + Vec2::new(run.x, 0.0),
                run.galley.clone(),
                Color32::PLACEHOLDER,
            );
        }
        // «…» در سمت پایان بصری (چپ برای RTL، راست برای LTR)
        let ex = if line.base == Dir::Rtl {
            max_width - ell.width()
        } else {
            x
        };
        for r in &ell.runs {
            painter.galley(
                rect.min + Vec2::new(ex + r.x, 0.0),
                r.galley.clone(),
                Color32::PLACEHOLDER,
            );
        }
    }
    resp
}

pub fn ctx_row_height(ctx: &egui::Context, font_id: &FontId) -> f32 {
    ctx.fonts_mut(|f| f.row_height(font_id))
}

// ---------------------------------------------------------------------------
// شکست خط (wrap) — کلمه‌به‌کلمه، راست‌چین برای پایهٔ RTL
// ---------------------------------------------------------------------------

/// کلمه‌ها با فاصلهٔ انتهایی‌شان
fn words(text: &str) -> Vec<(usize, &str)> {
    // (بایت شروع، برش) — فاصله‌ها به کلمهٔ قبل می‌چسبند
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let c = text[i..].chars().next().unwrap();
        let is_ws = c.is_whitespace();
        if is_ws {
            // انتهای کلمه + فاصله‌های متوالی
            let mut j = i + c.len_utf8();
            while j < bytes.len() {
                let cj = text[j..].chars().next().unwrap();
                if cj.is_whitespace() {
                    j += cj.len_utf8();
                } else {
                    break;
                }
            }
            out.push((start, &text[start..j]));
            start = j;
            i = j;
        } else {
            i += c.len_utf8();
        }
    }
    if start < bytes.len() {
        out.push((start, &text[start..]));
    }
    out
}

/// شکست خط روی سقف عرض. خروجی: خطوط چیده‌شده + بایت شروع هر خط.
pub fn wrap(
    ctx: &egui::Context,
    text: &str,
    font_id: FontId,
    color: Color32,
    max_width: f32,
) -> Vec<(usize, LaidLine)> {
    let mut out = Vec::new();
    if text.is_empty() {
        let line = layout_line(ctx, "", font_id, color);
        return vec![(0, line)];
    }
    let row_h = ctx_row_height(ctx, &font_id);
    let ws = words(text);
    if ws.is_empty() {
        return out;
    }
    let mut cur_start = ws[0].0;
    let mut cur_end = ws[0].0;
    let mut cur_width = 0.0f32;
    fn push_line(
        ctx: &egui::Context,
        text: &str,
        font_id: &FontId,
        color: Color32,
        start: usize,
        end: usize,
        row_h: f32,
        out: &mut Vec<(usize, LaidLine)>,
    ) {
        let s = &text[start..end];
        let mut line = layout_line_offset(ctx, s, font_id.clone(), color, start);
        line.size.y = row_h;
        out.push((start, line));
    }
    for &(bstart, w) in &ws {
        let line_w = measure(ctx, w, font_id.clone()).x;
        if cur_width + line_w > max_width && cur_end > cur_start {
            push_line(
                ctx, text, &font_id, color, cur_start, cur_end, row_h, &mut out,
            );
            cur_start = bstart;
            cur_width = 0.0;
        }
        cur_end = bstart + w.len();
        cur_width += line_w;
    }
    if cur_end > cur_start {
        push_line(
            ctx, text, &font_id, color, cur_start, cur_end, row_h, &mut out,
        );
    }
    out
}

/// ویجت برچسب چندخطی با شکست کلمه‌ای و راست‌چینی (پایهٔ RTL) یا چپ‌چینی (LTR).
pub fn label_wrapped(
    ui: &mut Ui,
    text: &str,
    font_id: FontId,
    color: Color32,
    halign: egui::Align,
) -> Response {
    let max_width = ui.available_width().max(1.0);
    label_wrapped_width(ui, text, font_id, color, max_width, halign)
}

pub fn label_wrapped_width(
    ui: &mut Ui,
    text: &str,
    font_id: FontId,
    color: Color32,
    max_width: f32,
    halign: egui::Align,
) -> Response {
    let lines = wrap(ui.ctx(), text, font_id.clone(), color, max_width);
    let row_h = ctx_row_height(ui.ctx(), &font_id);
    let n = lines.len().max(1);
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(max_width, row_h * n as f32), Sense::hover());
    let painter = ui.painter_at(rect);
    for (i, (_, line)) in lines.iter().enumerate() {
        let y = rect.top() + row_h * i as f32;
        let x = match halign {
            egui::Align::Min => rect.left(),
            egui::Align::Center => rect.left() + (max_width - line.width()) * 0.5,
            _ => rect.right() - line.width(),
        };
        paint_line_at(&painter, Pos2::new(x, y), line);
    }
    resp
}

// ---------------------------------------------------------------------------
// آزمون‌ها
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn seg_strs(text: &str) -> Vec<(Dir, String)> {
        segments(text)
            .into_iter()
            .map(|s| (s.dir, s.text.to_string()))
            .collect()
    }

    #[test]
    fn amount_with_rial_splits_into_three_segments() {
        assert_eq!(
            seg_strs("جمع واریز: ۵٬۰۰۰٬۰۰۰ ریال"),
            vec![
                (Dir::Rtl, "جمع واریز: ".into()),
                (Dir::Ltr, "۵٬۰۰۰٬۰۰۰".into()),
                (Dir::Rtl, " ریال".into()),
            ]
        );
    }

    #[test]
    fn segments_cover_text_exactly() {
        for t in [
            "جمع واریز: ۵٬۰۰۰٬۰۰۰ ریال",
            "تاریخ: ۱۴۰۳/۰۵/۱۲ ثبت شد",
            "ABC123 واریز",
            "a",
            "",
            "۱۴۰۳/۰۵/۱۲",
            "واریز ۱۲۳ و ۴۵۶ و abc-def",
            "(۵۰۰,۰۰۰) و -۲۵۰٬۰۰۰",
        ] {
            let joined: String = segments(t).iter().map(|s| s.text).collect();
            assert_eq!(joined, t, "segments must cover the text: {t:?}");
        }
    }

    #[test]
    fn date_is_one_ltr_unit() {
        assert_eq!(
            seg_strs("۱۴۰۳/۰۵/۱۲"),
            vec![(Dir::Ltr, "۱۴۰۳/۰۵/۱۲".into())]
        );
        assert_eq!(seg_strs("1403-5-12"), vec![(Dir::Ltr, "1403-5-12".into())]);
        assert_eq!(
            seg_strs("2024-08-12T10:30:00"),
            vec![(Dir::Ltr, "2024-08-12T10:30:00".into())]
        );
    }

    #[test]
    fn digits_in_description_stay_in_order() {
        assert_eq!(
            seg_strs("واریز کارتخوان ۱۲۳۴۵۶ شعبه ۳"),
            vec![
                (Dir::Rtl, "واریز کارتخوان ".into()),
                (Dir::Ltr, "۱۲۳۴۵۶".into()),
                (Dir::Rtl, " شعبه ".into()),
                (Dir::Ltr, "۳".into()),
            ]
        );
    }

    #[test]
    fn neutral_between_arabic_words_stays_rtl() {
        assert_eq!(
            seg_strs("حساب-جاری (مسدود)"),
            vec![(Dir::Rtl, "حساب-جاری (مسدود)".into())]
        );
        assert_eq!(
            seg_strs("واریز، برداشت"),
            vec![(Dir::Rtl, "واریز، برداشت".into())]
        );
    }

    #[test]
    fn attached_signs_and_brackets_join_number() {
        assert_eq!(seg_strs("(۵۰۰,۰۰۰)"), vec![(Dir::Ltr, "(۵۰۰,۰۰۰)".into())]);
        assert_eq!(seg_strs("-۲۵۰٬۰۰۰"), vec![(Dir::Ltr, "-۲۵۰٬۰۰۰".into())]);
        assert_eq!(
            seg_strs("پوشش ۹۵٪"),
            vec![(Dir::Rtl, "پوشش ".into()), (Dir::Ltr, "۹۵٪".into())]
        );
        // علامت منفی بین دو حرف فارسی جداکنندهٔ عدد نیست
        assert_eq!(
            seg_strs("مبلغ-۵۰۰"),
            vec![(Dir::Rtl, "مبلغ-".into()), (Dir::Ltr, "۵۰۰".into())]
        );
    }

    #[test]
    fn thousand_space_is_connector_only_for_three_digit_groups() {
        assert_eq!(seg_strs("۴ ۰۰۰ ۰۰۰"), vec![(Dir::Ltr, "۴ ۰۰۰ ۰۰۰".into())]);
        assert_eq!(
            seg_strs("در ۱۲ تا ۱۵۰۰"),
            vec![
                (Dir::Rtl, "در ".into()),
                (Dir::Ltr, "۱۲".into()),
                (Dir::Rtl, " تا ".into()),
                (Dir::Ltr, "۱۵۰۰".into())
            ]
        );
    }

    #[test]
    fn base_dir_follows_first_strong_letter() {
        assert_eq!(base_dir("Smart Bank 2.1 واریز"), Dir::Ltr);
        assert_eq!(base_dir("واریز"), Dir::Rtl);
        assert_eq!(base_dir("۱۲۳ / ۴۵۶"), Dir::Rtl);
        assert_eq!(base_dir(""), Dir::Rtl);
    }

    #[test]
    fn english_base_keeps_logical_order() {
        assert_eq!(
            seg_strs("Transfer to حساب ملت done"),
            vec![
                (Dir::Ltr, "Transfer to ".into()),
                (Dir::Rtl, "حساب ملت".into()),
                (Dir::Ltr, " done".into()),
            ]
        );
    }

    #[test]
    fn words_keep_trailing_spaces() {
        assert_eq!(words("a b  c "), vec![(0, "a "), (2, "b  "), (5, "c ")]);
        assert_eq!(
            words("واریز ۵۰۰ ریال"),
            vec![(0, "واریز "), (11, "۵۰۰ "), (18, "ریال")]
        );
    }
}

#[cfg(test)]
mod ellipsis_probe {
    use super::*;
    #[test]
    fn probe() {
        for s in [
            "ابتقال وجه از بانک …",
            "… ابتقال",
            "درایور متوسط سیستم-۱ …",
            "کارتخوان ۱۲۳۴۵۶ …",
        ] {
            let segs = segments(s);
            eprintln!(
                "{s:?} => {:?}",
                segs.iter().map(|g| (g.text, g.dir)).collect::<Vec<_>>()
            );
        }
    }
}

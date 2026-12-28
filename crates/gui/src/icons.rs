//! آیکن‌های برداری (بدون ایموجی) — ترسیم با Shape روی شبکهٔ ۲۴×۲۴.
//!
//! هر آیکن با خط ۱.۷۵ واحدی و گوشه‌های گرد کشیده می‌شود؛ در هر اندازه/رنگی قابل استفاده است.
//! موتور متنِ وزیرمتن گلیف ایموجی ندارد (☀ 🌙 ⚠ ✔) — پس همهٔ نشانه‌ها اینجا برداری‌اند.

use eframe::egui::{self, Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

/// مجموعهٔ آیکن‌های برنامه
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    // ناوبری
    Home,
    Review,
    Results,
    Export,
    Settings,
    About,
    // کارها
    Plus,
    Import,
    Trash,
    Search,
    Edit,
    Check,
    Close,
    Undo,
    Redo,
    Filter,
    Sort,
    Refresh,
    Save,
    Play,
    Copy,
    Eye,
    Columns,
    // نشانه‌ها
    Warn,
    Error,
    Info,
    Ok,
    Sun,
    Moon,
    System,
    // فایل‌ها
    Doc,
    Sheet,
    Pdf,
    Csv,
    Folder,
    // جهت‌ها
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    More,
    // دامنه
    Bank,
    Book,
    Calendar,
    Hash,
    Clock,
    Spark,
}

impl Icon {
    /// اندازهٔ پیش‌فرض آیکن
    pub const SIZE: f32 = 20.0;

    /// ترسیم در مرکز یک مستطیل
    pub fn paint(self, p: &Painter, rect: Rect, color: Color32, width: f32) {
        let size = rect.width().min(rect.height());
        let s = size / 24.0;
        let o = rect.center() - Vec2::splat(12.0 * s);
        let w = width.max(0.8);
        let c = C { p, o, s, w, color };
        c.draw(self);
    }

    /// آیکن به‌صورت ویجت (Response)
    pub fn show(self, ui: &mut egui::Ui, size: f32, color: Color32) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
        self.paint(ui.painter(), rect, color, 1.75);
        resp
    }
}

/// ترسیم‌گر با مختصات شبکهٔ ۲۴
struct C<'a> {
    p: &'a Painter,
    o: Pos2,
    s: f32,
    w: f32,
    color: Color32,
}

impl C<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        Pos2::new(self.o.x + x * self.s, self.o.y + y * self.s)
    }
    fn stroke(&self) -> Stroke {
        Stroke::new(self.w, self.color)
    }
    fn path_stroke(&self) -> egui::epaint::PathStroke {
        egui::epaint::PathStroke::new(self.w, self.color)
    }
    fn line(&self, a: (f32, f32), b: (f32, f32)) {
        self.p
            .line_segment([self.pt(a.0, a.1), self.pt(b.0, b.1)], self.stroke());
    }
    /// خط چندپارهٔ باز یا بسته
    fn poly(&self, pts: &[(f32, f32)], closed: bool) {
        let points: Vec<Pos2> = pts.iter().map(|(x, y)| self.pt(*x, *y)).collect();
        self.p.add(if closed {
            Shape::closed_line(points, self.stroke())
        } else {
            Shape::line(points, self.stroke())
        });
    }
    /// منحنی درجه دو: از a با نقطهٔ کنترل c به b
    fn qb(&self, a: (f32, f32), c: (f32, f32), b: (f32, f32)) {
        self.p.add(Shape::QuadraticBezier(
            egui::epaint::QuadraticBezierShape::from_points_stroke(
                [self.pt(a.0, a.1), self.pt(c.0, c.1), self.pt(b.0, b.1)],
                false,
                Color32::TRANSPARENT,
                self.path_stroke(),
            ),
        ));
    }
    /// چندضلعی با گوشه‌های گرد (شعاع r واحد شبکه)
    fn round_poly(&self, pts: &[(f32, f32)], r: f32, closed: bool) {
        let n = pts.len();
        if n < 3 {
            self.poly(pts, closed);
            return;
        }
        let v = |i: usize| Vec2::new(pts[i % n].0, pts[i % n].1);
        let mut start: Option<Pos2> = None;
        let mut first = true;
        let mut last = Pos2::ZERO;
        for i in 0..n {
            let a = v(i);
            let prev = v((i + n - 1) % n);
            let next = v((i + 1) % n);
            let d_in = a - prev;
            let d_out = next - a;
            let r = r.min(d_in.length() * 0.45).min(d_out.length() * 0.45);
            let p_in = a - d_in.normalized() * r;
            let p_out = a + d_out.normalized() * r;
            let pin = self.pt(p_in.x, p_in.y);
            let pout = self.pt(p_out.x, p_out.y);
            if first {
                start = Some(pout);
                first = false;
            } else {
                self.p.line_segment([last, pin], self.stroke());
            }
            self.qb((p_in.x, p_in.y), (a.x, a.y), (p_out.x, p_out.y));
            last = pout;
        }
        if closed {
            if let Some(st) = start {
                self.p.line_segment([last, st], self.stroke());
            }
        }
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.p.rect_stroke(
            Rect::from_min_max(self.pt(x, y), self.pt(x + w, y + h)),
            egui::CornerRadius::same((r * self.s).round() as u8),
            self.stroke(),
            egui::StrokeKind::Middle,
        );
    }
    fn rect_fill(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        self.p.rect_filled(
            Rect::from_min_max(self.pt(x, y), self.pt(x + w, y + h)),
            egui::CornerRadius::same((r * self.s).round() as u8),
            self.color,
        );
    }
    fn circle(&self, x: f32, y: f32, r: f32) {
        self.p
            .circle_stroke(self.pt(x, y), r * self.s, self.stroke());
    }
    fn dot(&self, x: f32, y: f32, r: f32) {
        self.p.circle_filled(self.pt(x, y), r * self.s, self.color);
    }
    /// نیم‌دایرهٔ پر (راست) برای آیکن «سیستم»
    fn half_fill(&self, x: f32, y: f32, r: f32) {
        let mut pts = Vec::new();
        for k in 0..=16 {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (k as f32 / 16.0);
            pts.push(self.pt(x + r * a.cos(), y + r * a.sin()));
        }
        self.p
            .add(Shape::convex_polygon(pts, self.color, Stroke::NONE));
    }
    /// کمان (قوس دایره) از زاویه تا زاویه (رادیان)
    fn arc(&self, x: f32, y: f32, r: f32, a0: f32, a1: f32) {
        let n = 18;
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let a = a0 + (a1 - a0) * (i as f32 / n as f32);
            pts.push(self.pt(x + r * a.cos(), y + r * a.sin()));
        }
        self.p.add(Shape::line(pts, self.stroke()));
    }

    fn draw(&self, i: Icon) {
        use Icon::*;
        match i {
            // --- ناوبری
            Home => {
                self.round_poly(&[(3.5, 10.5), (12.0, 4.0), (20.5, 10.5)], 2.0, false);
                self.poly(
                    &[(5.5, 10.5), (5.5, 19.5), (18.5, 19.5), (18.5, 10.5)],
                    false,
                );
                self.poly(
                    &[(10.0, 19.5), (10.0, 14.5), (14.0, 14.5), (14.0, 19.5)],
                    false,
                );
            }
            Review => {
                self.rect(5.0, 3.0, 14.0, 18.0, 2.0);
                self.line((8.0, 8.0), (16.0, 8.0));
                self.line((8.0, 12.0), (16.0, 12.0));
                self.poly(&[(8.0, 16.0), (10.5, 18.5), (15.5, 14.5)], false);
            }
            Results => {
                self.line((4.0, 4.0), (4.0, 20.0));
                self.line((4.0, 20.0), (20.0, 20.0));
                self.rect_fill(7.0, 12.0, 3.0, 6.0, 0.6);
                self.rect_fill(11.5, 8.5, 3.0, 9.5, 0.6);
                self.rect_fill(16.0, 5.0, 3.0, 13.0, 0.6);
            }
            Export => {
                self.poly(
                    &[(4.0, 13.0), (4.0, 19.5), (20.0, 19.5), (20.0, 13.0)],
                    false,
                );
                self.line((12.0, 4.0), (12.0, 14.0));
                self.poly(&[(8.0, 8.0), (12.0, 4.0), (16.0, 8.0)], false);
            }
            Settings => {
                self.circle(12.0, 12.0, 3.4);
                self.circle(12.0, 12.0, 7.8);
                for k in 0..8 {
                    let a = std::f32::consts::PI * (k as f32) / 4.0;
                    self.line(
                        (12.0 + 7.8 * a.cos(), 12.0 + 7.8 * a.sin()),
                        (12.0 + 10.6 * a.cos(), 12.0 + 10.6 * a.sin()),
                    );
                }
            }
            About => {
                self.circle(12.0, 12.0, 9.0);
                self.dot(12.0, 8.0, 1.1);
                self.line((12.0, 11.0), (12.0, 16.5));
            }
            // --- کارها
            Plus => {
                self.line((12.0, 5.0), (12.0, 19.0));
                self.line((5.0, 12.0), (19.0, 12.0));
            }
            Import => {
                self.poly(
                    &[(4.0, 13.0), (4.0, 19.5), (20.0, 19.5), (20.0, 13.0)],
                    false,
                );
                self.line((12.0, 4.0), (12.0, 14.0));
                self.poly(&[(8.0, 10.0), (12.0, 14.0), (16.0, 10.0)], false);
            }
            Trash => {
                self.line((4.5, 7.0), (19.5, 7.0));
                self.poly(&[(9.0, 7.0), (9.0, 4.5), (15.0, 4.5), (15.0, 7.0)], false);
                self.poly(&[(6.0, 7.0), (7.0, 20.0), (17.0, 20.0), (18.0, 7.0)], false);
                self.line((10.0, 10.5), (10.0, 16.5));
                self.line((14.0, 10.5), (14.0, 16.5));
            }
            Search => {
                self.circle(10.5, 10.5, 6.0);
                self.line((15.0, 15.0), (20.0, 20.0));
            }
            Edit => {
                self.poly(
                    &[
                        (4.0, 20.0),
                        (5.0, 15.5),
                        (16.0, 4.5),
                        (19.5, 8.0),
                        (8.5, 19.0),
                        (4.0, 20.0),
                    ],
                    true,
                );
                self.line((14.5, 6.0), (18.0, 9.5));
            }
            Check => self.poly(&[(5.0, 12.5), (10.0, 17.5), (19.0, 6.5)], false),
            Close => {
                self.line((6.0, 6.0), (18.0, 18.0));
                self.line((18.0, 6.0), (6.0, 18.0));
            }
            Undo => {
                self.poly(&[(8.0, 4.0), (3.5, 8.5), (8.0, 13.0)], false);
                self.line((3.5, 8.5), (15.0, 8.5));
                self.arc(
                    15.0,
                    13.5,
                    5.0,
                    -std::f32::consts::FRAC_PI_2,
                    std::f32::consts::PI / 2.0,
                );
            }
            Redo => {
                self.poly(&[(16.0, 4.0), (20.5, 8.5), (16.0, 13.0)], false);
                self.line((20.5, 8.5), (9.0, 8.5));
                self.arc(
                    9.0,
                    13.5,
                    5.0,
                    -std::f32::consts::FRAC_PI_2,
                    std::f32::consts::PI / 2.0,
                );
            }
            Filter => self.poly(
                &[
                    (3.5, 5.0),
                    (20.5, 5.0),
                    (14.0, 12.0),
                    (14.0, 19.0),
                    (10.0, 17.0),
                    (10.0, 12.0),
                ],
                true,
            ),
            Sort => {
                self.line((8.0, 4.0), (8.0, 20.0));
                self.poly(&[(5.0, 17.0), (8.0, 20.0), (11.0, 17.0)], false);
                self.line((16.0, 20.0), (16.0, 4.0));
                self.poly(&[(13.0, 7.0), (16.0, 4.0), (19.0, 7.0)], false);
            }
            Refresh => {
                self.arc(
                    12.0,
                    12.0,
                    7.5,
                    -std::f32::consts::FRAC_PI_2 + 0.5,
                    std::f32::consts::FRAC_PI_2 + 2.2,
                );
                self.poly(&[(15.5, 2.5), (20.0, 6.5), (15.0, 9.5)], false);
            }
            Save => {
                self.rect(4.0, 4.0, 16.0, 16.0, 2.0);
                self.poly(&[(7.0, 4.0), (7.0, 9.0), (15.0, 9.0), (15.0, 4.0)], false);
                self.rect(7.5, 13.0, 9.0, 7.0, 1.0);
            }
            Play => self.poly(&[(7.0, 4.5), (19.0, 12.0), (7.0, 19.5)], true),
            Copy => {
                self.rect(8.5, 8.5, 11.5, 11.5, 2.0);
                self.poly(&[(15.5, 4.0), (4.0, 4.0), (4.0, 15.5)], false);
            }
            Eye => {
                self.poly(
                    &[
                        (2.5, 12.0),
                        (6.0, 7.5),
                        (12.0, 5.5),
                        (18.0, 7.5),
                        (21.5, 12.0),
                        (18.0, 16.5),
                        (12.0, 18.5),
                        (6.0, 16.5),
                    ],
                    true,
                );
                self.circle(12.0, 12.0, 3.0);
            }
            Columns => {
                self.rect(3.5, 4.5, 17.0, 15.0, 2.0);
                self.line((9.5, 4.5), (9.5, 19.5));
                self.line((14.5, 4.5), (14.5, 19.5));
            }
            // --- نشانه‌ها
            Warn => {
                self.round_poly(&[(12.0, 3.5), (21.5, 20.0), (2.5, 20.0)], 2.0, true);
                self.line((12.0, 9.0), (12.0, 14.0));
                self.dot(12.0, 17.0, 1.1);
            }
            Error => {
                self.circle(12.0, 12.0, 9.0);
                self.line((8.0, 8.0), (16.0, 16.0));
                self.line((16.0, 8.0), (8.0, 16.0));
            }
            Info => {
                self.circle(12.0, 12.0, 9.0);
                self.dot(12.0, 8.0, 1.1);
                self.line((12.0, 11.0), (12.0, 16.5));
            }
            Ok => {
                self.circle(12.0, 12.0, 9.0);
                self.poly(&[(7.5, 12.5), (10.8, 15.8), (16.5, 8.8)], false);
            }
            Sun => {
                self.circle(12.0, 12.0, 4.0);
                for k in 0..8 {
                    let a = std::f32::consts::PI * (k as f32) / 4.0;
                    self.line(
                        (12.0 + 7.0 * a.cos(), 12.0 + 7.0 * a.sin()),
                        (12.0 + 9.5 * a.cos(), 12.0 + 9.5 * a.sin()),
                    );
                }
            }
            Moon => {
                self.arc(
                    12.0,
                    12.0,
                    8.0,
                    std::f32::consts::FRAC_PI_2,
                    3.0 * std::f32::consts::FRAC_PI_2,
                );
                self.qb((12.0, 4.0), (16.0, 12.0), (12.0, 20.0));
            }
            System => {
                self.circle(12.0, 12.0, 9.0);
                self.half_fill(12.0, 12.0, 9.0);
            }
            // --- فایل‌ها
            Doc => {
                self.poly(
                    &[
                        (5.0, 3.0),
                        (14.0, 3.0),
                        (19.0, 8.0),
                        (19.0, 21.0),
                        (5.0, 21.0),
                    ],
                    true,
                );
                self.poly(&[(14.0, 3.0), (14.0, 8.0), (19.0, 8.0)], false);
            }
            Sheet => {
                self.rect(3.5, 3.5, 17.0, 17.0, 2.0);
                self.line((3.5, 9.0), (20.5, 9.0));
                self.line((3.5, 14.5), (20.5, 14.5));
                self.line((9.5, 3.5), (9.5, 20.5));
                self.line((15.0, 3.5), (15.0, 20.5));
            }
            Pdf => {
                self.poly(
                    &[
                        (5.0, 3.0),
                        (14.0, 3.0),
                        (19.0, 8.0),
                        (19.0, 21.0),
                        (5.0, 21.0),
                    ],
                    true,
                );
                self.poly(&[(14.0, 3.0), (14.0, 8.0), (19.0, 8.0)], false);
                self.line((7.5, 13.0), (16.5, 13.0));
                self.line((7.5, 16.5), (16.5, 16.5));
            }
            Csv => {
                self.rect(3.5, 3.5, 17.0, 17.0, 2.0);
                self.line((3.5, 9.0), (20.5, 9.0));
                self.line((9.5, 9.0), (9.5, 20.5));
                self.line((15.0, 9.0), (15.0, 20.5));
            }
            Folder => self.round_poly(
                &[
                    (3.5, 19.0),
                    (3.5, 5.0),
                    (9.5, 5.0),
                    (12.0, 8.0),
                    (20.5, 8.0),
                    (20.5, 19.0),
                ],
                2.0,
                true,
            ),
            // --- جهت‌ها
            ChevronLeft => self.poly(&[(14.5, 5.0), (7.5, 12.0), (14.5, 19.0)], false),
            ChevronRight => self.poly(&[(9.5, 5.0), (16.5, 12.0), (9.5, 19.0)], false),
            ChevronUp => self.poly(&[(5.0, 14.5), (12.0, 7.5), (19.0, 14.5)], false),
            ChevronDown => self.poly(&[(5.0, 9.5), (12.0, 16.5), (19.0, 9.5)], false),
            More => {
                self.dot(5.5, 12.0, 1.4);
                self.dot(12.0, 12.0, 1.4);
                self.dot(18.5, 12.0, 1.4);
            }
            // --- دامنه
            Bank => {
                self.poly(&[(3.0, 9.0), (12.0, 3.5), (21.0, 9.0)], false);
                self.line((4.0, 9.0), (20.0, 9.0));
                self.line((6.0, 12.0), (6.0, 17.5));
                self.line((12.0, 12.0), (12.0, 17.5));
                self.line((18.0, 12.0), (18.0, 17.5));
                self.line((3.0, 20.0), (21.0, 20.0));
            }
            Book => {
                self.poly(
                    &[
                        (4.0, 4.5),
                        (11.0, 4.5),
                        (12.0, 6.0),
                        (13.0, 4.5),
                        (20.0, 4.5),
                        (20.0, 19.5),
                        (13.0, 19.5),
                        (12.0, 21.0),
                        (11.0, 19.5),
                        (4.0, 19.5),
                    ],
                    true,
                );
                self.line((12.0, 6.0), (12.0, 21.0));
            }
            Calendar => {
                self.rect(3.5, 5.0, 17.0, 15.5, 2.0);
                self.line((3.5, 10.0), (20.5, 10.0));
                self.line((8.0, 3.0), (8.0, 7.0));
                self.line((16.0, 3.0), (16.0, 7.0));
            }
            Hash => {
                self.line((9.0, 4.0), (7.0, 20.0));
                self.line((17.0, 4.0), (15.0, 20.0));
                self.line((4.5, 9.0), (20.0, 9.0));
                self.line((4.0, 15.0), (19.5, 15.0));
            }
            Clock => {
                self.circle(12.0, 12.0, 9.0);
                self.poly(&[(12.0, 7.0), (12.0, 12.0), (16.0, 14.0)], false);
            }
            Spark => {
                self.poly(
                    &[
                        (12.0, 3.0),
                        (13.5, 9.5),
                        (20.0, 12.0),
                        (13.5, 14.5),
                        (12.0, 21.0),
                        (10.5, 14.5),
                        (4.0, 12.0),
                        (10.5, 9.5),
                    ],
                    true,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_a_size_and_is_copy() {
        let i = Icon::Home;
        let j = i;
        assert_eq!(i, j);
        assert!(Icon::SIZE > 0.0);
        // همهٔ واریانت‌ها قابل شمارش و متمایز
        let all = [
            Icon::Home,
            Icon::Review,
            Icon::Results,
            Icon::Export,
            Icon::Settings,
            Icon::About,
            Icon::Plus,
            Icon::Import,
            Icon::Trash,
            Icon::Search,
            Icon::Edit,
            Icon::Check,
            Icon::Close,
            Icon::Undo,
            Icon::Redo,
            Icon::Filter,
            Icon::Sort,
            Icon::Refresh,
            Icon::Save,
            Icon::Play,
            Icon::Copy,
            Icon::Eye,
            Icon::Columns,
            Icon::Warn,
            Icon::Error,
            Icon::Info,
            Icon::Ok,
            Icon::Sun,
            Icon::Moon,
            Icon::System,
            Icon::Doc,
            Icon::Sheet,
            Icon::Pdf,
            Icon::Csv,
            Icon::Folder,
            Icon::ChevronLeft,
            Icon::ChevronRight,
            Icon::ChevronUp,
            Icon::ChevronDown,
            Icon::More,
            Icon::Bank,
            Icon::Book,
            Icon::Calendar,
            Icon::Hash,
            Icon::Clock,
            Icon::Spark,
        ];
        let mut set = std::collections::HashSet::new();
        for i in all {
            assert!(set.insert(i as usize), "duplicate icon discriminant");
        }
    }
}

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin, Pos2, Rect,
    Response, Rounding, Sense, Stroke, Ui, Vec2,
};

pub const BG: Color32 = Color32::from_rgb(0x0B, 0x12, 0x20);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x0C, 0x15, 0x24);
pub const CARD: Color32 = Color32::from_rgb(0x11, 0x1C, 0x2E);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x16, 0x24, 0x3A);
pub const BORDER: Color32 = Color32::from_rgb(0x21, 0x31, 0x49);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(0x1A, 0x27, 0x3B);
pub const TEXT: Color32 = Color32::from_rgb(0xEA, 0xF1, 0xFB);
pub const MUTED: Color32 = Color32::from_rgb(0x93, 0xA5, 0xBF);
pub const DIM: Color32 = Color32::from_rgb(0x67, 0x79, 0x94);
pub const ACCENT: Color32 = Color32::from_rgb(0x2A, 0xAB, 0xEE);
pub const ACCENT2: Color32 = Color32::from_rgb(0x7C, 0x8C, 0xFF);
pub const SUCCESS: Color32 = Color32::from_rgb(0x3D, 0xDC, 0x97);
pub const WARN: Color32 = Color32::from_rgb(0xF6, 0xC1, 0x77);
pub const DANGER: Color32 = Color32::from_rgb(0xF8, 0x71, 0x71);

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("roboto".into()))
}
pub fn medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("roboto-medium".into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("roboto-bold".into()))
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "roboto".to_owned(),
        FontData::from_static(include_bytes!("../../assets/fonts/Roboto-Regular.ttf")),
    );
    fonts.font_data.insert(
        "roboto-medium".to_owned(),
        FontData::from_static(include_bytes!("../../assets/fonts/Roboto-Medium.ttf")),
    );
    fonts.font_data.insert(
        "roboto-bold".to_owned(),
        FontData::from_static(include_bytes!("../../assets/fonts/Roboto-Bold.ttf")),
    );
    fonts
        .families
        .insert(FontFamily::Name("roboto".into()), vec!["roboto".to_owned()]);
    fonts.families.insert(
        FontFamily::Name("roboto-medium".into()),
        vec!["roboto-medium".to_owned()],
    );
    fonts.families.insert(
        FontFamily::Name("roboto-bold".into()),
        vec!["roboto-bold".to_owned()],
    );
    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        list.insert(0, "roboto".to_owned());
    }
    if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
        list.push("roboto".to_owned());
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = CARD;
    style.visuals.extreme_bg_color = Color32::from_rgb(0x09, 0x10, 0x1C);
    style.visuals.faint_bg_color = Color32::from_rgb(0x0F, 0x19, 0x29);
    style.visuals.widgets.noninteractive.bg_fill = CARD;
    style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SOFT);
    style.visuals.widgets.inactive.bg_fill = CARD_HOVER;
    style.visuals.widgets.inactive.weak_bg_fill = CARD_HOVER;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x1D, 0x2D, 0x45);
    style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x1D, 0x2D, 0x45);
    style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(0x32, 0x48, 0x66));
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(0x22, 0x35, 0x50);
    style.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(0x22, 0x35, 0x50);
    style.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 60);
    style.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    style.visuals.hyperlink_color = ACCENT;
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.spacing.scroll.bar_width = 8.0;
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(14.5, FontFamily::Name("roboto".into())),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(14.5, FontFamily::Name("roboto-medium".into())),
    );
    style.text_styles.insert(
        egui::TextStyle::Small,
        FontId::new(12.0, FontFamily::Name("roboto".into())),
    );
    ctx.set_style(style);
}

/// A card container. Its contents are always laid out vertically so that a
/// fixed width (when given) is respected inside horizontal rows.
pub struct Card {
    frame: Frame,
}

impl Card {
    pub fn show<R>(
        self,
        ui: &mut Ui,
        add_contents: impl FnOnce(&mut Ui) -> R,
    ) -> egui::InnerResponse<R> {
        self.frame
            .show(ui, |ui| ui.vertical(|ui| add_contents(ui)).inner)
    }
}

pub fn card() -> Card {
    Card {
        frame: Frame::none()
            .fill(CARD)
            .rounding(Rounding::same(16.0))
            .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
            .inner_margin(Margin::same(18.0)),
    }
}

pub fn flat_card() -> Card {
    Card {
        frame: Frame::none()
            .fill(Color32::from_rgb(0x0F, 0x19, 0x29))
            .rounding(Rounding::same(14.0))
            .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
            .inner_margin(Margin::same(14.0)),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    Primary,
    Soft,
    Ghost,
    Danger,
}

pub fn button(ui: &mut Ui, text: &str, kind: Btn, height: f32) -> Response {
    let (fill, hover, text_color, stroke) = match kind {
        Btn::Primary => (
            Color32::from_rgb(0x2A, 0xAB, 0xEE),
            Color32::from_rgb(0x45, 0xB8, 0xF3),
            Color32::WHITE,
            Stroke::NONE,
        ),
        Btn::Soft => (
            Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 26),
            Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 46),
            Color32::from_rgb(0x8F, 0xD5, 0xFA),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 70)),
        ),
        Btn::Ghost => (
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 6),
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 16),
            TEXT,
            Stroke::new(1.0_f32, BORDER),
        ),
        Btn::Danger => (
            Color32::from_rgba_unmultiplied(0xF8, 0x71, 0x71, 24),
            Color32::from_rgba_unmultiplied(0xF8, 0x71, 0x71, 46),
            Color32::from_rgb(0xF9, 0x9A, 0x9A),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xF8, 0x71, 0x71, 80)),
        ),
    };
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), medium(14.0), text_color);
    let width = galley.size().x + 34.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let fill = if resp.hovered() { hover } else { fill };
    ui.painter()
        .rect_filled(rect, Rounding::same(10.0), fill);
    if stroke != Stroke::NONE {
        ui.painter()
            .rect_stroke(rect, Rounding::same(10.0), stroke);
    }
    let pos = rect.center() - galley.size() / 2.0;
    ui.painter().galley(pos, galley, text_color);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn pill(ui: &mut Ui, text: &str, color: Color32, dot: bool) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), medium(11.5), color);
    let extra = if dot { 17.0 } else { 0.0 };
    let width = galley.size().x + 22.0 + extra;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());
    ui.painter().rect_filled(
        rect,
        Rounding::same(13.0),
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 22),
    );
    ui.painter().rect_stroke(
        rect,
        Rounding::same(13.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 55)),
    );
    let mut x = rect.left() + 11.0;
    if dot {
        ui.painter()
            .circle_filled(Pos2::new(x + 3.0, rect.center().y), 3.0, color);
        x += 11.0;
    }
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Icon {
    Home,
    Drive,
    Link,
    Sliders,
    Clock,
    Folder,
    File,
    Cloud,
    Power,
    ArrowRight,
    Check,
    Shield,
    Refresh,
    Trash,
    Eye,
    EyeOff,
    External,
    Search,
    Telegram,
    Spark,
    Info,
    Copy,
}

fn p(rect: Rect, x: f32, y: f32) -> Pos2 {
    Pos2::new(
        rect.left() + rect.width() * x,
        rect.top() + rect.height() * y,
    )
}

pub fn icon(painter: &egui::Painter, rect: Rect, kind: Icon, color: Color32) {
    let s = Stroke::new(1.7_f32, color);
    let r = rect.shrink(rect.width() * 0.12);
    match kind {
        Icon::Home => {
            painter.line_segment([p(r, 0.13, 0.5), p(r, 0.5, 0.16)], s);
            painter.line_segment([p(r, 0.5, 0.16), p(r, 0.87, 0.5)], s);
            painter.line_segment([p(r, 0.24, 0.45), p(r, 0.24, 0.86)], s);
            painter.line_segment([p(r, 0.24, 0.86), p(r, 0.76, 0.86)], s);
            painter.line_segment([p(r, 0.76, 0.86), p(r, 0.76, 0.45)], s);
        }
        Icon::Drive => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(r, 0.08, 0.28), p(r, 0.92, 0.78)),
                Rounding::same(3.0),
                s,
            );
            painter.line_segment([p(r, 0.08, 0.6), p(r, 0.92, 0.6)], s);
            painter.circle_filled(p(r, 0.24, 0.69), 1.6, color);
        }
        Icon::Link => {
            painter.circle_stroke(p(r, 0.36, 0.5), r.width() * 0.22, s);
            painter.circle_stroke(p(r, 0.64, 0.5), r.width() * 0.22, s);
            painter.line_segment([p(r, 0.44, 0.5), p(r, 0.56, 0.5)], s);
        }
        Icon::Sliders => {
            for y in [0.25, 0.5, 0.75] {
                painter.line_segment([p(r, 0.1, y), p(r, 0.9, y)], s);
            }
            painter.circle_filled(p(r, 0.35, 0.25), 2.5, color);
            painter.circle_filled(p(r, 0.65, 0.5), 2.5, color);
            painter.circle_filled(p(r, 0.42, 0.75), 2.5, color);
        }
        Icon::Clock => {
            painter.circle_stroke(rect.center(), r.width() * 0.42, s);
            painter.line_segment([rect.center(), p(r, 0.5, 0.28)], s);
            painter.line_segment([rect.center(), p(r, 0.66, 0.56)], s);
        }
        Icon::Folder => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(r, 0.08, 0.3), p(r, 0.92, 0.82)),
                Rounding::same(2.0),
                s,
            );
            painter.line_segment([p(r, 0.08, 0.3), p(r, 0.38, 0.3)], s);
            painter.line_segment([p(r, 0.38, 0.3), p(r, 0.44, 0.18)], s);
            painter.line_segment([p(r, 0.44, 0.18), p(r, 0.68, 0.18)], s);
            painter.line_segment([p(r, 0.68, 0.18), p(r, 0.72, 0.3)], s);
        }
        Icon::File => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(r, 0.2, 0.08), p(r, 0.8, 0.92)),
                Rounding::same(2.0),
                s,
            );
            painter.line_segment([p(r, 0.56, 0.08), p(r, 0.8, 0.32)], s);
            painter.line_segment([p(r, 0.56, 0.08), p(r, 0.56, 0.32)], s);
            painter.line_segment([p(r, 0.56, 0.32), p(r, 0.8, 0.32)], s);
        }
        Icon::Cloud => {
            painter.circle_stroke(p(r, 0.38, 0.52), r.width() * 0.2, s);
            painter.circle_stroke(p(r, 0.58, 0.45), r.width() * 0.24, s);
            painter.circle_stroke(p(r, 0.68, 0.58), r.width() * 0.15, s);
            painter.line_segment([p(r, 0.18, 0.68), p(r, 0.84, 0.68)], s);
        }
        Icon::Power => {
            painter.circle_stroke(rect.center(), r.width() * 0.38, s);
            painter.line_segment([p(r, 0.5, 0.08), p(r, 0.5, 0.46)], s);
        }
        Icon::ArrowRight => {
            painter.line_segment([p(r, 0.15, 0.5), p(r, 0.82, 0.5)], s);
            painter.line_segment([p(r, 0.6, 0.28), p(r, 0.84, 0.5)], s);
            painter.line_segment([p(r, 0.6, 0.72), p(r, 0.84, 0.5)], s);
        }
        Icon::Check => {
            painter.line_segment([p(r, 0.12, 0.52), p(r, 0.4, 0.78)], s);
            painter.line_segment([p(r, 0.4, 0.78), p(r, 0.88, 0.24)], s);
        }
        Icon::Shield => {
            painter.line_segment([p(r, 0.5, 0.08), p(r, 0.86, 0.24)], s);
            painter.line_segment([p(r, 0.86, 0.24), p(r, 0.8, 0.66)], s);
            painter.line_segment([p(r, 0.8, 0.66), p(r, 0.5, 0.9)], s);
            painter.line_segment([p(r, 0.5, 0.9), p(r, 0.2, 0.66)], s);
            painter.line_segment([p(r, 0.2, 0.66), p(r, 0.14, 0.24)], s);
            painter.line_segment([p(r, 0.14, 0.24), p(r, 0.5, 0.08)], s);
        }
        Icon::Refresh => {
            painter.circle_stroke(rect.center(), r.width() * 0.36, s);
            painter.line_segment([p(r, 0.82, 0.3), p(r, 0.86, 0.52)], s);
            painter.line_segment([p(r, 0.62, 0.34), p(r, 0.84, 0.32)], s);
        }
        Icon::Trash => {
            painter.line_segment([p(r, 0.16, 0.24), p(r, 0.84, 0.24)], s);
            painter.line_segment([p(r, 0.36, 0.24), p(r, 0.4, 0.1)], s);
            painter.line_segment([p(r, 0.4, 0.1), p(r, 0.6, 0.1)], s);
            painter.line_segment([p(r, 0.6, 0.1), p(r, 0.64, 0.24)], s);
            painter.line_segment([p(r, 0.24, 0.32), p(r, 0.3, 0.9)], s);
            painter.line_segment([p(r, 0.3, 0.9), p(r, 0.7, 0.9)], s);
            painter.line_segment([p(r, 0.7, 0.9), p(r, 0.76, 0.32)], s);
        }
        Icon::Eye | Icon::EyeOff => {
            painter.circle_stroke(p(r, 0.5, 0.5), r.width() * 0.16, s);
            painter.line_segment([p(r, 0.08, 0.5), p(r, 0.3, 0.34)], s);
            painter.line_segment([p(r, 0.7, 0.34), p(r, 0.92, 0.5)], s);
            painter.line_segment([p(r, 0.08, 0.5), p(r, 0.3, 0.66)], s);
            painter.line_segment([p(r, 0.7, 0.66), p(r, 0.92, 0.5)], s);
            if kind == Icon::EyeOff {
                painter.line_segment([p(r, 0.2, 0.2), p(r, 0.8, 0.8)], s);
            }
        }
        Icon::External => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(r, 0.14, 0.3), p(r, 0.7, 0.86)),
                Rounding::same(2.0),
                s,
            );
            painter.line_segment([p(r, 0.42, 0.58), p(r, 0.88, 0.12)], s);
            painter.line_segment([p(r, 0.6, 0.12), p(r, 0.9, 0.12)], s);
            painter.line_segment([p(r, 0.9, 0.12), p(r, 0.9, 0.42)], s);
        }
        Icon::Search => {
            painter.circle_stroke(p(r, 0.44, 0.44), r.width() * 0.26, s);
            painter.line_segment([p(r, 0.64, 0.64), p(r, 0.9, 0.9)], s);
        }
        Icon::Telegram => {
            painter.circle_stroke(rect.center(), r.width() * 0.42, s);
            painter.line_segment([p(r, 0.24, 0.52), p(r, 0.78, 0.28)], s);
            painter.line_segment([p(r, 0.78, 0.28), p(r, 0.62, 0.78)], s);
            painter.line_segment([p(r, 0.62, 0.78), p(r, 0.48, 0.6)], s);
            painter.line_segment([p(r, 0.48, 0.6), p(r, 0.72, 0.4)], s);
            painter.line_segment([p(r, 0.48, 0.6), p(r, 0.46, 0.76)], s);
        }
        Icon::Spark => {
            painter.line_segment([p(r, 0.5, 0.06), p(r, 0.5, 0.94)], s);
            painter.line_segment([p(r, 0.06, 0.5), p(r, 0.94, 0.5)], s);
            painter.line_segment([p(r, 0.2, 0.2), p(r, 0.8, 0.8)], s);
            painter.line_segment([p(r, 0.8, 0.2), p(r, 0.2, 0.8)], s);
        }
        Icon::Info => {
            painter.circle_stroke(rect.center(), r.width() * 0.42, s);
            painter.circle_filled(p(r, 0.5, 0.3), 1.4, color);
            painter.line_segment([p(r, 0.5, 0.45), p(r, 0.5, 0.72)], s);
        }
        Icon::Copy => {
            painter.rect_stroke(
                egui::Rect::from_min_max(p(r, 0.3, 0.3), p(r, 0.86, 0.86)),
                Rounding::same(2.0),
                s,
            );
            painter.rect_stroke(
                egui::Rect::from_min_max(p(r, 0.14, 0.14), p(r, 0.7, 0.7)),
                Rounding::same(2.0),
                s,
            );
        }
    }
}

/// Horizontal line across the available width.
pub fn divider(ui: &mut Ui, color: Color32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, color),
    );
}



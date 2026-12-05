use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Rounding, ScrollArea,
    Sense, Stroke, Ui, UiBuilder, Vec2,
};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use crate::backend::config::{shorten_home, Config};
use crate::backend::index::{human_count, human_size, Index};
use crate::backend::{mount, telegram};
use crate::ui::theme::{self, *};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Home,
    Drive,
    Connect,
    Log,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActKind {
    Info,
    Good,
    Warn,
    Bad,
}

#[derive(Clone)]
pub struct Activity {
    pub time: String,
    pub text: String,
    pub kind: ActKind,
}

enum Msg {
    Connected(Result<telegram::ConnectionInfo, String>),
    Detected(Result<telegram::ConnectionInfo, String>),
    Mounted(Result<String, String>),
    Unmounted(Result<String, String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Busy {
    Testing,
    Detecting,
    Mounting,
    Unmounting,
}

struct Toast {
    text: String,
    good: bool,
    at: Instant,
}

pub struct App {
    view: View,
    cfg: Config,
    index: Index,
    mounted: bool,
    fuse_ok: bool,
    curl_ok: bool,

    token_input: String,
    chat_input: String,
    show_token: bool,
    mount_input: String,
    limit_input: String,
    autostart: bool,
    setup_note: Option<(bool, String)>,

    busy: Option<Busy>,
    rx: Option<Receiver<Msg>>,
    toast: Option<Toast>,
    activity: Vec<Activity>,

    current_dir: String,
    selected: Option<String>,
    confirm_reset: bool,

    shot_path: Option<String>,
    frames: u32,
    shot_requested: bool,
    saved_shot: bool,
    started: Instant,
    tick: u64,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shot: Option<String>, view: Option<String>) -> Self {
        theme::setup(&cc.egui_ctx);
        let cfg = Config::load();
        let mut index = Index::load();
        index.ensure_root();
        let mounted = mount::is_mounted(&cfg.mount_dir_path());
        let fuse_ok = mount::fuse_available();
        let curl_ok = telegram::curl_available();
        let initial = match view.as_deref() {
            Some("drive") => View::Drive,
            Some("connect") => View::Connect,
            Some("log") => View::Log,
            Some("settings") => View::Settings,
            _ => View::Home,
        };
        let mut app = Self {
            view: initial,
            token_input: cfg.bot_token.clone(),
            chat_input: cfg.chat_id.clone(),
            show_token: false,
            mount_input: cfg.mount_dir.clone(),
            limit_input: cfg.display_limit_gb.to_string(),
            autostart: cfg.autostart,
            mounted,
            fuse_ok,
            curl_ok,
            cfg,
            index,
            setup_note: None,
            busy: None,
            rx: None,
            toast: None,
            activity: Vec::new(),
            current_dir: "/".to_string(),
            selected: None,
            confirm_reset: false,
            shot_path: shot,
            frames: 0,
            shot_requested: false,
            saved_shot: false,
            started: Instant::now(),
            tick: 0,
        };
        app.log("Aplicación iniciada.", ActKind::Info);
        if app.cfg.is_connected() {
            app.log("Cuenta de Telegram configurada.", ActKind::Good);
        } else {
            app.log("Falta conectar tu bot de Telegram.", ActKind::Warn);
        }
        if app.mounted {
            app.log("Unidad ya montada.", ActKind::Good);
        } else if !app.fuse_ok {
            app.log("FUSE no está disponible en este equipo.", ActKind::Warn);
        }
        app
    }

    fn log(&mut self, text: impl Into<String>, kind: ActKind) {
        self.activity.insert(
            0,
            Activity {
                time: chrono::Local::now().format("%H:%M").to_string(),
                text: text.into(),
                kind,
            },
        );
        if self.activity.len() > 60 {
            self.activity.truncate(60);
        }
    }

    fn toast(&mut self, text: impl Into<String>, good: bool) {
        self.toast = Some(Toast {
            text: text.into(),
            good,
            at: Instant::now(),
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.busy = None;
                    self.rx = None;
                    self.log("La operación se interrumpió inesperadamente.", ActKind::Bad);
                    self.toast("La operación se interrumpió.", false);
                    ctx.request_repaint();
                }
                Ok(Msg::Connected(result)) => {
                    self.busy = None;
                    self.rx = None;
                    match result {
                        Ok(info) => {
                            self.cfg.bot_token = self.token_input.trim().to_string();
                            self.cfg.chat_id = info.chat_id.clone();
                            self.cfg.chat_title = info.chat_title.clone();
                            self.cfg.bot_name = info.bot_name.clone();
                            self.chat_input = info.chat_id;
                            if let Err(e) = self.cfg.save() {
                                self.setup_note = Some((false, e));
                            } else {
                                self.setup_note = Some((
                                    true,
                                    format!(
                                        "Conectado con {} en «{}». Ya puedes montar la unidad.",
                                        info.bot_name, info.chat_title
                                    ),
                                ));
                                self.log(
                                    format!("Conectado al canal «{}».", info.chat_title),
                                    ActKind::Good,
                                );
                                self.toast("Telegram conectado correctamente.", true);
                            }
                        }
                        Err(e) => {
                            self.setup_note = Some((false, e.clone()));
                            self.log(format!("No se pudo conectar: {e}"), ActKind::Bad);
                        }
                    }
                }
                Ok(Msg::Detected(result)) => {
                    self.busy = None;
                    self.rx = None;
                    match result {
                        Ok(info) => {
                            self.chat_input = info.chat_id.clone();
                            self.cfg.chat_id = info.chat_id;
                            self.cfg.chat_title = info.chat_title.clone();
                            self.cfg.bot_name = info.bot_name;
                            let _ = self.cfg.save();
                            self.setup_note = Some((
                                true,
                                format!("Canal detectado: «{}».", info.chat_title),
                            ));
                            self.log(format!("Canal detectado: «{}».", info.chat_title), ActKind::Good);
                        }
                        Err(e) => {
                            self.setup_note = Some((false, e.clone()));
                            self.log(e, ActKind::Warn);
                        }
                    }
                }
                Ok(Msg::Mounted(result)) => {
                    self.busy = None;
                    self.rx = None;
                    match result {
                        Ok(msg) => {
                            self.mounted = mount::is_mounted(&self.cfg.mount_dir_path());
                            self.log(msg.clone(), ActKind::Good);
                            self.toast(msg, true);
                            self.view = View::Drive;
                        }
                        Err(e) => {
                            self.log(format!("El montaje falló: {e}"), ActKind::Bad);
                            self.toast("No se pudo montar la unidad.", false);
                            self.setup_note = Some((false, e));
                        }
                    }
                }
                Ok(Msg::Unmounted(result)) => {
                    self.busy = None;
                    self.rx = None;
                    match result {
                        Ok(msg) => {
                            self.mounted = mount::is_mounted(&self.cfg.mount_dir_path());
                            self.log(msg.clone(), ActKind::Info);
                            self.toast(msg, true);
                        }
                        Err(e) => {
                            self.log(e, ActKind::Bad);
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    fn start_test(&mut self) {
        let token = self.token_input.trim().to_string();
        let chat = self.chat_input.trim().to_string();
        if token.is_empty() {
            self.setup_note = Some((false, "Escribe primero el token que te dio @BotFather.".into()));
            return;
        }
        if chat.is_empty() {
            self.setup_note = Some((false, "Escribe el canal o usa «Detectar canal».".into()));
            return;
        }
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.busy = Some(Busy::Testing);
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Connected(telegram::test_connection(&token, &chat)));
        });
    }

    fn start_detect(&mut self) {
        let token = self.token_input.trim().to_string();
        if token.is_empty() {
            self.setup_note = Some((false, "Escribe el token del bot para detectar el canal.".into()));
            return;
        }
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.busy = Some(Busy::Detecting);
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Detected(telegram::detect_channel(&token)));
        });
    }

    fn start_mount(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let cfg = self.cfg.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.busy = Some(Busy::Mounting);
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Mounted(mount::start_mount(&cfg)));
        });
    }

    fn start_unmount(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let path = self.cfg.mount_dir_path();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        self.busy = Some(Busy::Unmounting);
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Unmounted(mount::stop_mount(&path)));
        });
    }

    fn save_settings(&mut self) {
        let limit = self.limit_input.trim().parse::<u64>().unwrap_or(1024).clamp(1, 1_000_000);
        self.cfg.display_limit_gb = limit;
        self.cfg.mount_dir = if self.mount_input.trim().is_empty() {
            crate::backend::config::default_mount_dir()
        } else {
            self.mount_input.trim().to_string()
        };
        self.mount_input = self.cfg.mount_dir.clone();
        self.limit_input = self.cfg.display_limit_gb.to_string();
        match self.cfg.save() {
            Ok(_) => self.toast("Ajustes guardados.", true),
            Err(e) => self.toast(e, false),
        }
    }

    // ---------------------------------------------------------------- shell

    fn sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(38.0, 38.0), Sense::hover());
            ui.painter().rect_filled(rect, Rounding::same(11.0), ACCENT);
            let inner = Rect::from_center_size(rect.center(), Vec2::splat(22.0));
            icon(ui.painter(), inner, Icon::Telegram, Color32::WHITE);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 0.0);
                ui.label(RichText::new("TeleNube").font(bold(19.0)).color(TEXT));
                ui.label(
                    RichText::new("disco en Telegram")
                        .font(regular(10.5))
                        .color(DIM),
                );
            });
        });
        ui.add_space(22.0);
        ui.label(RichText::new("ESPACIO").font(medium(9.5)).color(DIM));
        ui.add_space(2.0);

        let items = [
            (View::Home, Icon::Home, "Inicio"),
            (View::Drive, Icon::Drive, "Mi unidad"),
            (View::Connect, Icon::Link, "Conexión"),
            (View::Log, Icon::Clock, "Actividad"),
            (View::Settings, Icon::Sliders, "Ajustes"),
        ];
        for (view, icon_kind, label) in items {
            if nav_item(ui, self.view == view, icon_kind, label) {
                self.view = view;
                self.selected = None;
            }
        }

        // Footer pinned to the bottom.
        let full = ui.available_height();
        if full > 150.0 {
            ui.add_space(full - 148.0);
        }
        ui.add_space(8.0);
        Frame::none()
            .fill(CARD)
            .rounding(Rounding::same(13.0))
            .stroke(Stroke::new(1.0_f32, BORDER_SOFT))
            .inner_margin(Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let (color, label) = if self.cfg.is_connected() {
                    (SUCCESS, if self.mounted { "Montado" } else { "Conectado" })
                } else {
                    (WARN, "Sin conectar")
                };
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 3.4, color);
                    ui.label(RichText::new(label).font(medium(12.0)).color(TEXT));
                });
                ui.add_space(2.0);
                let done = self.cfg.completion().min(3);
                ui.label(
                    RichText::new(format!("{done} de 3 pasos completados"))
                        .font(regular(10.5))
                        .color(DIM),
                );
                ui.add_space(6.0);
                let width = ui.available_width();
                let (bar, _) = ui.allocate_exact_size(Vec2::new(width, 4.0), Sense::hover());
                ui.painter().rect_filled(bar, Rounding::same(2.0), Color32::from_rgb(0x1E, 0x2C, 0x41));
                let frac = done as f32 / 3.0;
                if frac > 0.0 {
                    let filled = Rect::from_min_size(bar.min, Vec2::new(bar.width() * frac, 4.0));
                    ui.painter().rect_filled(filled, Rounding::same(2.0), ACCENT);
                }
            });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("v0.1").font(regular(10.0)).color(DIM));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("Linux · FUSE").font(regular(10.0)).color(DIM));
            });
        });
    }

    fn header(&mut self, ui: &mut Ui) {
        let (title, subtitle) = match self.view {
            View::Home => ("Inicio", "Todo lo que necesitas para tu disco en la nube"),
            View::Drive => ("Mi unidad", "El disco de Telegram montado en tu equipo"),
            View::Connect => ("Conexión", "Une tu bot y tu canal privado de Telegram"),
            View::Log => ("Actividad", "Lo que ha hecho TeleNube en este equipo"),
            View::Settings => ("Ajustes", "Personaliza dónde vive tu unidad"),
        };
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                ui.label(RichText::new(title).font(bold(22.0)).color(TEXT));
                ui.label(RichText::new(subtitle).font(regular(12.0)).color(MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (color, label, dot) = if self.mounted {
                    (SUCCESS, "Unidad montada", true)
                } else if self.cfg.is_connected() {
                    (WARN, "Lista para montar", true)
                } else {
                    (MUTED, "Sin conectar", true)
                };
                theme::pill(ui, label, color, dot);
                ui.add_space(2.0);
                if !self.fuse_ok {
                    theme::pill(ui, "FUSE no detectado", DANGER, true);
                }
            });
        });
        ui.add_space(14.0);
        theme::divider(ui, BORDER_SOFT);
        ui.add_space(18.0);
    }

    // ---------------------------------------------------------------- home

    fn home(&mut self, ui: &mut Ui) {
        self.hero(ui);
        ui.add_space(18.0);
        let gap = 14.0;
        let full = ui.available_width();
        let w = (full - gap * 2.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let status = if self.mounted {
                ("Montado", "Listo en el explorador", SUCCESS)
            } else if self.cfg.is_connected() {
                ("Sin montar", "Pulsa Montar para abrirlo", WARN)
            } else {
                ("Sin conectar", "Conecta tu bot para empezar", MUTED)
            };
            stat_card(
                ui,
                w,
                Icon::Drive,
                "Estado",
                status.0,
                status.1,
                status.2,
            );
            stat_card(
                ui,
                w,
                Icon::File,
                "Archivos",
                &human_count(self.index.file_count()),
                &format!("{} carpetas en tu canal", self.index.dir_count()),
                ACCENT,
            );
            stat_card(
                ui,
                w,
                Icon::Cloud,
                "Espacio usado",
                &human_size(self.index.total_size()),
                "Telegram no publica una cuota fija",
                ACCENT2,
            );
        });
        ui.add_space(16.0);
        let full = ui.available_width();
        let left = (full - 16.0) * 0.64;
        let right = full - 16.0 - left;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.allocate_ui_with_layout(Vec2::new(left, 0.0), Layout::top_down(Align::Min), |ui| {
                self.steps_card(ui);
            });
            ui.allocate_ui_with_layout(Vec2::new(right, 0.0), Layout::top_down(Align::Min), |ui| {
                self.activity_card(ui);
            });
        });
        ui.add_space(16.0);
        Frame::none()
            .fill(Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 10))
            .rounding(Rounding::same(12.0))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 28)))
            .inner_margin(Margin::symmetric(14.0, 11.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    icon(ui.painter(), r, Icon::Shield, ACCENT);
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Tus archivos se guardan en tu propio canal privado. TeleNube solo guarda la conexión y el índice en este equipo.")
                            .font(regular(11.5))
                            .color(MUTED),
                    );
                });
            });
    }

    fn hero(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let height = 224.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        // Deep blue base with soft light pools.
        ui.painter()
            .rect_filled(rect, Rounding::same(20.0), Color32::from_rgb(0x14, 0x5F, 0xA8));
        let clip = ui.painter().with_clip_rect(rect);
        clip.circle_filled(
            Pos2::new(rect.right() - 130.0, rect.top() + 20.0),
            210.0,
            Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 70),
        );
        clip.circle_filled(
            Pos2::new(rect.right() - 10.0, rect.bottom() + 60.0),
            200.0,
            Color32::from_rgba_unmultiplied(0x6C, 0x5C, 0xE7, 90),
        );
        clip.circle_filled(
            Pos2::new(rect.left() + 220.0, rect.bottom() + 110.0),
            180.0,
            Color32::from_rgba_unmultiplied(0x0B, 0x12, 0x20, 45),
        );
        // Subtle ring decorations.
        for i in 0..3 {
            let radius = 120.0 + i as f32 * 46.0;
            clip.circle_stroke(
                Pos2::new(rect.right() - 150.0, rect.center().y),
                radius,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 12)),
            );
        }

        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink2(Vec2::new(28.0, 22.0)))
                .layout(Layout::top_down(Align::Min)),
        );
        child.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
        child.label(
            RichText::new("TU NUBE, SIN CABLES")
                .font(medium(10.0))
                .color(Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 190)),
        );
        child.label(
            RichText::new("Tu Telegram,\nahora es un disco")
                .font(bold(31.0))
                .color(Color32::WHITE),
        );
        child.add_space(2.0);
        child.label(
            RichText::new(
                "Guarda archivos en tu canal y ábrelos desde el explorador de Linux, como cualquier carpeta.",
            )
            .font(regular(12.5))
            .color(Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 215)),
        );
        child.add_space(8.0);
        child.horizontal(|ui| {
            let label = if self.cfg.is_connected() {
                if self.mounted { "Abrir mi unidad" } else { "Montar mi unidad" }
            } else {
                "Conectar Telegram"
            };
            if hero_button(ui, label, true, Icon::ArrowRight) {
                if self.cfg.is_connected() {
                    self.view = View::Drive;
                    if !self.mounted {
                        self.start_mount();
                    }
                } else {
                    self.view = View::Connect;
                }
            }
            if hero_button(ui, "Ver cómo funciona", false, Icon::Info) {
                self.view = View::Connect;
            }
        });

        // Illustration on the right.
        self.hero_art(ui, rect);
    }

    fn hero_art(&self, ui: &mut Ui, rect: Rect) {
        let painter = ui.painter().with_clip_rect(rect);
        let center = Pos2::new(rect.right() - 155.0, rect.center().y + 4.0);

        // Floating file chips.
        let chips = [
            ("Fotos", Icon::Folder, Vec2::new(-108.0, -66.0)),
            ("Documentos", Icon::File, Vec2::new(-186.0, 36.0)),
            ("Copias", Icon::Cloud, Vec2::new(-24.0, 62.0)),
        ];
        for (label, icon_kind, offset) in chips {
            let pos = center + offset;
            let chip = Rect::from_min_size(pos, Vec2::new(104.0, 34.0));
            painter.rect_filled(chip, Rounding::same(9.0), Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 26));
            painter.rect_stroke(
                chip,
                Rounding::same(9.0),
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 36)),
            );
            icon(
                &painter,
                Rect::from_center_size(Pos2::new(chip.left() + 18.0, chip.center().y), Vec2::splat(15.0)),
                icon_kind,
                Color32::WHITE,
            );
            painter.text(
                Pos2::new(chip.left() + 32.0, chip.center().y),
                Align2::LEFT_CENTER,
                label,
                regular(11.0),
                Color32::WHITE,
            );
        }

        // Disk body.
        let body = Rect::from_center_size(center + Vec2::new(0.0, -2.0), Vec2::new(178.0, 112.0));
        painter.rect_filled(
            body.translate(Vec2::new(0.0, 05.0)),
            Rounding::same(18.0),
            Color32::from_rgba_unmultiplied(0x05, 0x1B, 0x33, 60),
        );
        painter.rect_filled(body, Rounding::same(18.0), Color32::from_rgb(0xF4, 0xF9, 0xFF));
        painter.rect_stroke(
            body,
            Rounding::same(18.0),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 120)),
        );
        // Face detail.
        let slot = Rect::from_min_size(
            Pos2::new(body.left() + 18.0, body.top() + 18.0),
            Vec2::new(body.width() - 36.0, 30.0),
        );
        painter.rect_filled(slot, Rounding::same(8.0), Color32::from_rgb(0xE3, 0xEF, 0xFB));
        let mark = Rect::from_center_size(Pos2::new(slot.center().x, slot.center().y), Vec2::splat(18.0));
        icon(&painter, mark, Icon::Telegram, ACCENT);
        painter.text(
            Pos2::new(body.left() + 20.0, body.bottom() - 22.0),
            Align2::LEFT_CENTER,
            "TelegramDisk",
            medium(11.5),
            Color32::from_rgb(0x24, 0x3B, 0x57),
        );
        painter.circle_filled(
            Pos2::new(body.right() - 22.0, body.bottom() - 22.0),
            4.0,
            if self.mounted { SUCCESS } else { Color32::from_rgb(0xC2, 0xD3, 0xE8) },
        );
        // Cable / connector.
        painter.line_segment(
            [Pos2::new(center.x - 10.0, body.bottom()), Pos2::new(center.x + 10.0, body.bottom())],
            Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 90)),
        );
    }

    fn steps_card(&mut self, ui: &mut Ui) {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Primeros pasos").font(medium(15.0)).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let done = self.cfg.completion().min(3);
                    ui.label(
                        RichText::new(format!("{done} de 3"))
                            .font(medium(11.0))
                            .color(if done == 3 { SUCCESS } else { MUTED }),
                    );
                });
            });
            ui.add_space(4.0);
            let done = self.cfg.completion().min(3) as f32;
            let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), Sense::hover());
            ui.painter().rect_filled(bar, Rounding::same(2.0), Color32::from_rgb(0x1C, 0x2A, 0x3F));
            if done > 0.0 {
                ui.painter().rect_filled(
                    Rect::from_min_size(bar.min, Vec2::new(bar.width() * done / 3.0, 4.0)),
                    Rounding::same(2.0),
                    ACCENT,
                );
            }
            ui.add_space(10.0);

            let steps = [
                ("Crea tu bot de Telegram", "Habla con @BotFather y copia el token.", !self.cfg.bot_token.is_empty()),
                ("Prepara un canal privado", "Añade el bot como administrador del canal.", !self.cfg.chat_id.is_empty()),
                ("Monta tu unidad", "Aparecerá como una carpeta más en el explorador.", self.mounted),
            ];
            for (i, (title, desc, complete)) in steps.iter().enumerate() {
                let resp = step_row(ui, i + 1, title, desc, *complete, i == self.cfg.completion().min(2));
                if resp.clicked() {
                    self.view = if *complete { View::Drive } else { View::Connect };
                }
            }
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if theme::button(ui, "Continuar configuración", Btn::Soft, 34.0).clicked() {
                    self.view = View::Connect;
                }
                if theme::button(ui, "Ver mi unidad", Btn::Ghost, 34.0).clicked() {
                    self.view = View::Drive;
                }
            });
        });
    }

    fn activity_card(&mut self, ui: &mut Ui) {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Actividad").font(medium(15.0)).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(egui::Link::new(
                            RichText::new("Ver todo").font(regular(11.0)).color(ACCENT),
                        ))
                        .clicked()
                    {
                        self.view = View::Log;
                    }
                });
            });
            ui.add_space(8.0);
            let items: Vec<(String, String, ActKind)> = self
                .activity
                .iter()
                .take(4)
                .map(|a| (a.time.clone(), a.text.clone(), a.kind))
                .collect();
            for (idx, (time, text, kind)) in items.into_iter().enumerate() {
                let color = match kind {
                    ActKind::Good => SUCCESS,
                    ActKind::Warn => WARN,
                    ActKind::Bad => DANGER,
                    ActKind::Info => ACCENT,
                };
                ui.horizontal_top(|ui| {
                    let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(10.0, 18.0), Sense::hover());
                    ui.painter().circle_filled(
                        Pos2::new(dot_rect.center().x, dot_rect.top() + 7.0),
                        3.0,
                        color,
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                        ui.label(RichText::new(text).font(regular(11.5)).color(TEXT));
                        ui.label(RichText::new(time).font(regular(10.0)).color(DIM));
                    });
                });
                if idx < 3 {
                    ui.add_space(7.0);
                }
            }
            ui.add_space(10.0);
            theme::divider(ui, BORDER_SOFT);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                icon(ui.painter(), r, Icon::Info, MUTED);
                ui.label(
                    RichText::new(if self.fuse_ok {
                        "FUSE disponible en este equipo."
                    } else {
                        "FUSE no disponible en este equipo."
                    })
                    .font(regular(10.5))
                    .color(DIM),
                );
            });
        });
    }

    // --------------------------------------------------------------- drive

    fn drive(&mut self, ui: &mut Ui) {
        if !self.fuse_ok {
            banner(
                ui,
                Icon::Info,
                "Falta el soporte FUSE",
                &mount::fuse_note(),
                WARN,
            );
            ui.add_space(14.0);
        }
        if !self.cfg.is_connected() {
            banner(
                ui,
                Icon::Link,
                "Primero conecta tu Telegram",
                "Necesitas un bot y un canal privado. Son tres minutos y solo se hace una vez.",
                ACCENT,
            );
            ui.add_space(14.0);
        }
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::hover());
                ui.painter().rect_filled(
                    r,
                    Rounding::same(14.0),
                    Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 26),
                );
                let inner = Rect::from_center_size(r.center(), Vec2::splat(28.0));
                icon(ui.painter(), inner, Icon::Drive, ACCENT);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("TelegramDisk").font(bold(20.0)).color(TEXT));
                        ui.add_space(4.0);
                        let (color, label) = if self.mounted {
                            (SUCCESS, "montada")
                        } else {
                            (MUTED, "sin montar")
                        };
                        theme::pill(ui, label, color, true);
                    });
                    ui.label(
                        RichText::new(shorten_home(&self.cfg.mount_dir_path()))
                            .font(regular(11.5))
                            .color(MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let busy = matches!(self.busy, Some(Busy::Mounting) | Some(Busy::Unmounting));
                    if self.mounted {
                        if theme::button(ui, "Desmontar", Btn::Ghost, 38.0).clicked() && !busy {
                            self.start_unmount();
                        }
                        if theme::button(ui, "Abrir carpeta", Btn::Primary, 38.0).clicked() {
                            if let Err(e) = mount::open_folder(&self.cfg.mount_dir_path()) {
                                self.toast(e, false);
                            }
                        }
                    } else {
                        let label = if busy { "Montando…" } else { "Montar unidad" };
                        if theme::button(ui, label, Btn::Primary, 38.0).clicked() && !busy {
                            self.start_mount();
                        }
                        if theme::button(ui, "Abrir carpeta", Btn::Ghost, 38.0).clicked() {
                            if let Err(e) = mount::open_folder(&self.cfg.mount_dir_path()) {
                                self.toast(e, false);
                            }
                        }
                    }
                });
            });
            ui.add_space(14.0);
            theme::divider(ui, BORDER_SOFT);
            ui.add_space(12.0);
            let full = ui.available_width();
            let col = (full - 40.0) / 4.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                mini_stat(ui, col, "Conexión", if self.cfg.is_connected() { &self.cfg.chat_title } else { "Sin conectar" });
                mini_stat(ui, col, "Archivos", &self.index.file_count().to_string());
                mini_stat(ui, col, "Tamaño", &human_size(self.index.total_size()));
                mini_stat(ui, col, "Motor", "Bot API + FUSE");
            });
        });
        ui.add_space(16.0);

        // Browser.
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(320.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Contenido del disco").font(medium(15.0)).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, Icon::Refresh).clicked() {
                        self.index = Index::load();
                        self.index.ensure_root();
                        self.toast("Índice actualizado.", true);
                    }
                    if icon_button(ui, Icon::External).clicked() {
                        if let Err(e) = mount::open_folder(&self.cfg.mount_dir_path()) {
                            self.toast(e, false);
                        }
                    }
                });
            });
            ui.add_space(8.0);
            // Breadcrumb.
            ui.horizontal(|ui| {
                let mut target: Option<String> = None;
                if ui
                    .add(egui::Link::new(RichText::new("TelegramDisk").font(medium(12.0)).color(ACCENT)))
                    .clicked()
                {
                    target = Some("/".to_string());
                }
                let mut accum = String::new();
                for part in self.current_dir.split('/').filter(|p| !p.is_empty()) {
                    accum.push('/');
                    accum.push_str(part);
                    ui.label(RichText::new("/").font(regular(12.0)).color(DIM));
                    if ui
                        .add(egui::Link::new(RichText::new(part).font(regular(12.0)).color(MUTED)))
                        .clicked()
                    {
                        target = Some(accum.clone());
                    }
                }
                if let Some(path) = target {
                    self.current_dir = path;
                    self.selected = None;
                }
            });
            ui.add_space(6.0);
            theme::divider(ui, BORDER_SOFT);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("NOMBRE").font(medium(10.0)).color(DIM));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("MODIFICADO").font(medium(10.0)).color(DIM));
                    ui.add_space(90.0);
                    ui.label(RichText::new("TAMAÑO").font(medium(10.0)).color(DIM));
                });
            });
            ui.add_space(4.0);
            let entries: Vec<(String, bool, u64, i64)> = self
                .index
                .children(&self.current_dir)
                .into_iter()
                .map(|e| (e.path.clone(), e.is_dir, e.size, e.mtime))
                .collect();
            if entries.is_empty() {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                    ui.painter().rect_filled(
                        r,
                        Rounding::same(12.0),
                        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 5),
                    );
                    icon(
                        ui.painter(),
                        Rect::from_center_size(r.center(), Vec2::splat(24.0)),
                        Icon::Folder,
                        DIM,
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new("Este disco está vacío").font(medium(13.0)).color(MUTED));
                    ui.label(
                        RichText::new(
                            "Cuando montes la unidad, copia archivos en ella desde el explorador y aparecerán aquí.",
                        )
                        .font(regular(11.0))
                        .color(DIM),
                    );
                });
                ui.add_space(24.0);
            } else {
                for (path, is_dir, size, mtime) in entries {
                    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                    let selected = self.selected.as_deref() == Some(path.as_str());
                    let resp = file_row(ui, &name, is_dir, size, mtime, selected);
                    if resp.clicked() {
                        if is_dir {
                            self.current_dir = path;
                            self.selected = None;
                        } else {
                            self.selected = Some(path);
                        }
                    }
                }
            }
        });

        let tail = mount::tail_log(6);
        if !tail.trim().is_empty() {
            ui.add_space(14.0);
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Registro del montaje").font(medium(13.0)).color(TEXT));
                ui.add_space(4.0);
                for line in tail.lines() {
                    ui.label(
                        RichText::new(line)
                            .font(FontId::new(10.5, egui::FontFamily::Monospace))
                            .color(DIM),
                    );
                }
            });
        }
    }

    // ------------------------------------------------------------- connect

    fn connect(&mut self, ui: &mut Ui) {
        let full = ui.available_width();
        let left_w = (full - 16.0) * 0.58;
        let right_w = full - 16.0 - left_w;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::Min), |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Conecta tu Telegram").font(medium(16.0)).color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (color, label) = if self.cfg.is_connected() {
                                (SUCCESS, "Conectado")
                            } else {
                                (WARN, "Pendiente")
                            };
                            theme::pill(ui, label, color, true);
                        });
                    });
                    ui.label(
                        RichText::new("Solo necesitas un bot propio y un canal privado. No compartas tu token con nadie.")
                            .font(regular(11.5))
                            .color(MUTED),
                    );
                    ui.add_space(14.0);
                    field_label(ui, "1", "Token del bot");
                    let field = Frame::none()
                        .fill(Color32::from_rgb(0x09, 0x11, 0x1D))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .inner_margin(Margin::symmetric(12.0, 3.0));
                    field.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.token_input)
                                    .font(regular(13.0))
                                    .text_color(TEXT)
                                    .hint_text("123456789:AA…")
                                    .password(!self.show_token)
                                    .frame(false)
                                    .desired_width(ui.available_width() - 34.0),
                            );
                            let resp = ui.add(
                                egui::Button::new(
                                    RichText::new(if self.show_token { "Ocultar" } else { "Ver" })
                                        .font(regular(10.5))
                                        .color(MUTED),
                                )
                                .frame(false),
                            );
                            if resp.clicked() {
                                self.show_token = !self.show_token;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(14.0);
                        let resp = ui.add(egui::Link::new(
                            RichText::new("Abrir @BotFather para crear el bot")
                                .font(regular(10.5))
                                .color(ACCENT),
                        ));
                        if resp.clicked() {
                            let _ = std::process::Command::new("xdg-open")
                                .arg("https://t.me/BotFather")
                                .spawn();
                        }
                    });
                    ui.add_space(14.0);
                    field_label(ui, "2", "Canal de Telegram");
                    Frame::none()
                        .fill(Color32::from_rgb(0x09, 0x11, 0x1D))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .inner_margin(Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.chat_input)
                                    .font(regular(13.0))
                                    .text_color(TEXT)
                                    .hint_text("-100123456789 o @micanal")
                                    .frame(false)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add_space(14.0);
                        ui.label(
                            RichText::new("Si no sabes el ID, usa Detectar canal.")
                                .font(regular(10.5))
                                .color(DIM),
                        );
                    });
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        let busy = self.busy.is_some();
                        let label = if matches!(self.busy, Some(Busy::Testing)) {
                            "Probando…"
                        } else {
                            "Probar y guardar"
                        };
                        if theme::button(ui, label, Btn::Primary, 38.0).clicked() && !busy {
                            self.start_test();
                        }
                        let label = if matches!(self.busy, Some(Busy::Detecting)) {
                            "Buscando…"
                        } else {
                            "Detectar canal"
                        };
                        if theme::button(ui, label, Btn::Ghost, 38.0).clicked() && !busy {
                            self.start_detect();
                        }
                        if self.cfg.is_connected() {
                            if theme::button(ui, "Ir a mi unidad", Btn::Soft, 38.0).clicked() {
                                self.view = View::Drive;
                            }
                        }
                    });
                    if let Some((good, text)) = &self.setup_note {
                        ui.add_space(12.0);
                        let color = if *good { SUCCESS } else { DANGER };
                        Frame::none()
                            .fill(Color32::from_rgba_unmultiplied(
                                color.r(),
                                color.g(),
                                color.b(),
                                18,
                            ))
                            .rounding(Rounding::same(10.0))
                            .stroke(Stroke::new(1.0_f32,
                                Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 50),
                            ))
                            .inner_margin(Margin::symmetric(12.0, 10.0))
                            .show(ui, |ui| {
                                ui.horizontal_top(|ui| {
                                    let (r, _) =
                                        ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                                    icon(
                                        ui.painter(),
                                        r,
                                        if *good { Icon::Check } else { Icon::Info },
                                        color,
                                    );
                                    ui.label(
                                        RichText::new(text)
                                            .font(regular(11.5))
                                            .color(if *good { TEXT } else { Color32::from_rgb(0xF7, 0xB4, 0xB4) }),
                                    );
                                });
                            });
                    }
                    if self.cfg.is_connected() {
                        ui.add_space(14.0);
                        theme::divider(ui, BORDER_SOFT);
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} · {}",
                                    self.cfg.bot_name, self.cfg.chat_title
                                ))
                                .font(regular(11.5))
                                .color(MUTED),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(egui::Link::new(
                                        RichText::new("Desconectar")
                                            .font(regular(11.0))
                                            .color(DANGER),
                                    ))
                                    .clicked()
                                {
                                    self.cfg.bot_token.clear();
                                    self.cfg.chat_id.clear();
                                    self.cfg.chat_title.clear();
                                    self.cfg.bot_name.clear();
                                    self.token_input.clear();
                                    self.chat_input.clear();
                                    let _ = self.cfg.save();
                                    self.log("Cuenta de Telegram desconectada.", ActKind::Warn);
                                    self.toast("Telegram desconectado.", true);
                                }
                            });
                        });
                    }
                });
            });
            ui.allocate_ui_with_layout(Vec2::new(right_w, 0.0), Layout::top_down(Align::Min), |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Cómo funciona").font(medium(15.0)).color(TEXT));
                    ui.add_space(8.0);
                    let steps = [
                        ("Crea un bot", "Abre @BotFather en Telegram, escribe /newbot y copia el token."),
                        ("Crea un canal privado", "Puede llamarse como quieras. No hace falta que sea público."),
                        ("Añade el bot como administrador", "Dale permiso para publicar mensajes en el canal."),
                        ("Detecta el canal", "Publica un mensaje y pulsa Detectar canal en esta pantalla."),
                    ];
                    for (i, (title, desc)) in steps.iter().enumerate() {
                        numbered(ui, i + 1, title, desc);
                        if i < steps.len() - 1 {
                            ui.add_space(9.0);
                        }
                    }
                });
                ui.add_space(14.0);
                theme::flat_card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                        icon(ui.painter(), r, Icon::Info, WARN);
                        ui.label(RichText::new("Ten en cuenta").font(medium(12.0)).color(TEXT));
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Telegram no publica una cuota fija de almacenamiento. Los archivos se guardan como documentos en tu canal; los grandes se dividen en partes de 16 MB. Mantén una copia aparte de lo importante.")
                            .font(regular(10.8))
                            .color(MUTED),
                    );
                });
            });
        });
        ui.add_space(14.0);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Estado del sistema").font(medium(15.0)).color(TEXT));
            ui.add_space(8.0);
            system_row(ui, "Soporte FUSE", if self.fuse_ok { "Disponible" } else { "No disponible" }, self.fuse_ok);
            system_row(ui, "Cliente de Telegram", if self.curl_ok { "curl instalado" } else { "falta curl" }, self.curl_ok);
            system_row(ui, "Carpeta de montaje", &shorten_home(&self.cfg.mount_dir_path()), true);
            system_row(ui, "Tamaño de las partes", &format!("{} MB por envío", self.cfg.chunk_mb), true);
            if !self.fuse_ok {
                ui.add_space(6.0);
                ui.label(RichText::new(mount::fuse_note()).font(regular(10.8)).color(DIM));
            }
        });
    }

    // ----------------------------------------------------------------- log

    fn log_view(&mut self, ui: &mut Ui) {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(360.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Historial de TeleNube").font(medium(15.0)).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if theme::button(ui, "Copiar", Btn::Ghost, 30.0).clicked() {
                        let text = self
                            .activity
                            .iter()
                            .map(|a| format!("{}  {}", a.time, a.text))
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(text);
                        self.toast("Historial copiado.", true);
                    }
                    if theme::button(ui, "Limpiar", Btn::Ghost, 30.0).clicked() {
                        self.activity.clear();
                    }
                });
            });
            ui.add_space(8.0);
            theme::divider(ui, BORDER_SOFT);
            ui.add_space(6.0);
            if self.activity.is_empty() {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Todavía no hay actividad.").font(regular(12.0)).color(DIM));
                });
                ui.add_space(20.0);
            }
            for entry in self.activity.clone() {
                let color = match entry.kind {
                    ActKind::Good => SUCCESS,
                    ActKind::Warn => WARN,
                    ActKind::Bad => DANGER,
                    ActKind::Info => ACCENT,
                };
                ui.horizontal_top(|ui| {
                    ui.add_space(2.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 20.0), Sense::hover());
                    ui.painter()
                        .circle_filled(Pos2::new(r.center().x, r.top() + 8.0), 3.0, color);
                    ui.label(
                        RichText::new(entry.time)
                            .font(FontId::new(10.5, egui::FontFamily::Monospace))
                            .color(DIM),
                    );
                    ui.label(RichText::new(entry.text).font(regular(12.0)).color(TEXT));
                });
                ui.add_space(6.0);
            }
        });
        ui.add_space(14.0);
        let tail = mount::tail_log(40);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Registro técnico del montaje").font(medium(13.0)).color(TEXT));
            ui.add_space(6.0);
            if tail.trim().is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Aquí verás los mensajes del motor FUSE cuando montes la unidad.")
                            .font(regular(11.0))
                            .color(DIM),
                    );
                    ui.add_space(10.0);
                });
            } else {
                for line in tail.lines() {
                    ui.label(
                        RichText::new(line)
                            .font(FontId::new(10.5, egui::FontFamily::Monospace))
                            .color(DIM),
                    );
                }
            }
        });
    }

    // ------------------------------------------------------------ settings

    fn settings(&mut self, ui: &mut Ui) {
        let full = ui.available_width();
        let col = (full - 16.0) * 0.5;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.allocate_ui_with_layout(Vec2::new(col, 0.0), Layout::top_down(Align::Min), |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Carpeta de la unidad").font(medium(15.0)).color(TEXT));
                    ui.label(
                        RichText::new("Aquí aparecerá el disco cuando esté montado.")
                            .font(regular(11.0))
                            .color(MUTED),
                    );
                    ui.add_space(10.0);
                    Frame::none()
                        .fill(Color32::from_rgb(0x09, 0x11, 0x1D))
                        .rounding(Rounding::same(10.0))
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .inner_margin(Margin::symmetric(12.0, 8.0))
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.mount_input)
                                    .font(regular(12.5))
                                    .text_color(TEXT)
                                    .hint_text("~/TelegramDisk")
                                    .frame(false)
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if theme::button(ui, "Guardar", Btn::Primary, 34.0).clicked() {
                            self.save_settings();
                        }
                        if theme::button(ui, "Usar ~/TelegramDisk", Btn::Ghost, 34.0).clicked() {
                            self.mount_input = crate::backend::config::default_mount_dir();
                            self.save_settings();
                        }
                    });
                });
                ui.add_space(14.0);
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Abrir al iniciar sesión").font(medium(14.0)).color(TEXT));
                            ui.label(
                                RichText::new("Monta el disco automáticamente al entrar en Linux.")
                                    .font(regular(10.8))
                                    .color(MUTED),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if toggle(ui, &mut self.autostart).changed() {
                                self.cfg.autostart = self.autostart;
                                match mount::set_autostart(self.autostart) {
                                    Ok(_) => {
                                        let _ = self.cfg.save();
                                        self.log(
                                            if self.autostart {
                                                "Inicio automático activado."
                                            } else {
                                                "Inicio automático desactivado."
                                            },
                                            ActKind::Info,
                                        );
                                    }
                                    Err(e) => {
                                        self.autostart = !self.autostart;
                                        self.toast(e, false);
                                    }
                                }
                            }
                        });
                    });
                });
                ui.add_space(14.0);
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Conexión").font(medium(15.0)).color(TEXT));
                    ui.add_space(6.0);
                    if self.cfg.is_connected() {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            ui.painter().circle_filled(r.center(), 4.0, SUCCESS);
                            ui.label(
                                RichText::new(format!(
                                    "{} en «{}»",
                                    self.cfg.bot_name, self.cfg.chat_title
                                ))
                                .font(regular(11.5))
                                .color(TEXT),
                            );
                        });
                        ui.label(
                            RichText::new(format!("Canal: {}", self.cfg.chat_id))
                                .font(regular(10.5))
                                .color(DIM),
                        );
                    } else {
                        ui.label(
                            RichText::new("Todavía no hay ninguna cuenta conectada.")
                                .font(regular(11.5))
                                .color(MUTED),
                        );
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if theme::button(ui, "Editar conexión", Btn::Soft, 32.0).clicked() {
                            self.view = View::Connect;
                        }
                    });
                });
            });
            ui.allocate_ui_with_layout(Vec2::new(col, 0.0), Layout::top_down(Align::Min), |ui| {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Avanzado").font(medium(15.0)).color(TEXT));
                    ui.add_space(8.0);
                    ui.label(RichText::new("Límite mostrado en el explorador").font(medium(12.0)).color(TEXT));
                    ui.label(
                        RichText::new("Telegram no comunica una cuota. Este número solo se usa para dibujar el espacio libre en el explorador de archivos.")
                            .font(regular(10.5))
                            .color(MUTED),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        Frame::none()
                            .fill(Color32::from_rgb(0x09, 0x11, 0x1D))
                            .rounding(Rounding::same(8.0))
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .inner_margin(Margin::symmetric(10.0, 6.0))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.limit_input)
                                        .font(regular(12.0))
                                        .text_color(TEXT)
                                        .frame(false)
                                        .desired_width(70.0),
                                );
                            });
                        ui.label(RichText::new("GB").font(regular(11.0)).color(MUTED));
                        if theme::button(ui, "Aplicar", Btn::Ghost, 30.0).clicked() {
                            self.save_settings();
                        }
                    });
                    ui.add_space(12.0);
                    theme::divider(ui, BORDER_SOFT);
                    ui.add_space(10.0);
                    ui.label(RichText::new("Detalles técnicos").font(medium(12.0)).color(TEXT));
                    kv(ui, "Motor", "API de bots de Telegram");
                    kv(ui, "Montaje", if self.fuse_ok { "FUSE disponible" } else { "FUSE no disponible" });
                    kv(ui, "Partes", &format!("{} MB por documento", self.cfg.chunk_mb));
                    kv(ui, "Versión", env!("CARGO_PKG_VERSION"));
                });
                ui.add_space(14.0);
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("Datos locales").font(medium(14.0)).color(TEXT));
                    ui.label(
                        RichText::new("Borra la conexión, el índice y la caché de este equipo. Los archivos de Telegram no se tocan.")
                            .font(regular(10.8))
                            .color(MUTED),
                    );
                    ui.add_space(8.0);
                    if !self.confirm_reset {
                        if theme::button(ui, "Borrar datos locales", Btn::Danger, 32.0).clicked() {
                            self.confirm_reset = true;
                        }
                    } else {
                        ui.horizontal(|ui| {
                            if theme::button(ui, "Sí, borrar", Btn::Danger, 32.0).clicked() {
                                if self.mounted {
                                    let _ = mount::stop_mount(&self.cfg.mount_dir_path());
                                }
                                let _ = std::fs::remove_file(Config::path());
                                let _ = std::fs::remove_file(Index::path());
                                let _ = std::fs::remove_dir_all(Config::cache_dir());
                                let _ = mount::set_autostart(false);
                                self.cfg = Config::default();
                                self.index = Index::default();
                                self.index.ensure_root();
                                self.token_input.clear();
                                self.chat_input.clear();
                                self.setup_note = None;
                                self.autostart = false;
                                self.mount_input = self.cfg.mount_dir.clone();
                                self.limit_input = self.cfg.display_limit_gb.to_string();
                                self.mounted = false;
                                self.confirm_reset = false;
                                self.log("Datos locales borrados.", ActKind::Warn);
                                self.toast("Datos locales borrados.", true);
                            }
                            if theme::button(ui, "Cancelar", Btn::Ghost, 32.0).clicked() {
                                self.confirm_reset = false;
                            }
                        });
                    }
                });
            });
        });
        ui.add_space(14.0);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                ui.painter().rect_filled(
                    r,
                    Rounding::same(12.0),
                    Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 26),
                );
                icon(
                    ui.painter(),
                    Rect::from_center_size(r.center(), Vec2::splat(24.0)),
                    Icon::Telegram,
                    ACCENT,
                );
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 3.0);
                    ui.label(RichText::new("TeleNube").font(bold(16.0)).color(TEXT));
                    ui.label(
                        RichText::new("Tu espacio de Telegram convertido en un disco normal de Linux.")
                            .font(regular(11.5))
                            .color(MUTED),
                    );
                    ui.label(
                        RichText::new("Hecho con Rust, egui y FUSE. Sin relación oficial con Telegram. Guarda una copia aparte de lo importante.")
                            .font(regular(10.5))
                            .color(DIM),
                    );
                });
            });
        });
    }

    // ------------------------------------------------------------- overlay

    fn toast_layer(&mut self, ctx: &egui::Context) {
        let Some(toast) = &self.toast else { return };
        if toast.at.elapsed() > Duration::from_secs(5) {
            self.toast = None;
            return;
        }
        let color = if toast.good { SUCCESS } else { DANGER };
        egui::Area::new(egui::Id::new("toast"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-24.0, -24.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(Color32::from_rgb(0x15, 0x23, 0x36))
                    .rounding(Rounding::same(12.0))
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .inner_margin(Margin::symmetric(14.0, 11.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(17.0), Sense::hover());
                            icon(
                                ui.painter(),
                                r,
                                if toast.good { Icon::Check } else { Icon::Info },
                                color,
                            );
                            ui.label(
                                RichText::new(&toast.text)
                                    .font(regular(12.0))
                                    .color(TEXT),
                            );
                        });
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(120));
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        let Some(path) = self.shot_path.clone() else { return };
        self.frames += 1;
        ctx.request_repaint();
        if self.frames >= 120 && !self.shot_requested {
            self.shot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
        }
        if self.shot_requested && !self.saved_shot {
            let image = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(image) = image {
                let width = image.size[0] as u32;
                let height = image.size[1] as u32;
                let mut rgba = Vec::with_capacity((width * height * 4) as usize);
                for pixel in &image.pixels {
                    rgba.extend_from_slice(&[pixel.r(), pixel.g(), pixel.b(), pixel.a()]);
                }
                match image::RgbaImage::from_raw(width, height, rgba) {
                    Some(buffer) => match buffer.save(&path) {
                        Ok(_) => {
                            self.saved_shot = true;
                            eprintln!("captura guardada en {path}");
                        }
                        Err(e) => eprintln!("no pude guardar la captura: {e}"),
                    },
                    None => eprintln!("la captura tenía un tamaño inesperado"),
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if self.started.elapsed() > Duration::from_secs(25) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick += 1;
        self.poll(ctx);
        if self.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        if self.tick % 60 == 0 {
            self.mounted = mount::is_mounted(&self.cfg.mount_dir_path());
        }
        self.screenshot_tick(ctx);
        self.toast_layer(ctx);

        egui::SidePanel::left("sidebar")
            .exact_width(232.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(SIDEBAR)
                    .inner_margin(Margin::symmetric(16.0, 18.0)),
            )
            .show(ctx, |ui| {
                self.sidebar(ui);
            });
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(BG)
                    .inner_margin(Margin {
                        left: 28.0,
                        right: 28.0,
                        top: 20.0,
                        bottom: 18.0,
                    }),
            )
            .show(ctx, |ui| {
                self.header(ui);
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match self.view {
                            View::Home => self.home(ui),
                            View::Drive => self.drive(ui),
                            View::Connect => self.connect(ui),
                            View::Log => self.log_view(ui),
                            View::Settings => self.settings(ui),
                        }
                        ui.add_space(12.0);
                    });
            });
    }
}

// ------------------------------------------------------------------ widgets

fn nav_item(ui: &mut Ui, active: bool, icon_kind: Icon, label: &str) -> bool {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 42.0), Sense::click());
    let hovered = resp.hovered();
    if active {
        ui.painter()
            .rect_filled(rect, Rounding::same(10.0), Color32::from_rgb(0x16, 0x28, 0x3F));
        let bar = Rect::from_min_size(
            Pos2::new(rect.left(), rect.top() + 10.0),
            Vec2::new(3.0, 22.0),
        );
        ui.painter().rect_filled(bar, Rounding::same(2.0), ACCENT);
    } else if hovered {
        ui.painter().rect_filled(
            rect,
            Rounding::same(10.0),
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 5),
        );
    }
    let color = if active {
        Color32::from_rgb(0xCB, 0xE9, 0xFC)
    } else if hovered {
        TEXT
    } else {
        MUTED
    };
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.left() + 24.0, rect.center().y),
        Vec2::splat(17.0),
    );
    icon(ui.painter(), icon_rect, icon_kind, color);
    ui.painter().text(
        Pos2::new(rect.left() + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        if active { medium(13.5) } else { regular(13.5) },
        color,
    );
    if active {
        ui.painter().circle_filled(
            Pos2::new(rect.right() - 14.0, rect.center().y),
            3.0,
            ACCENT,
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn hero_button(ui: &mut Ui, text: &str, primary: bool, icon_kind: Icon) -> bool {
    let font = medium(12.5);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE);
    let width = galley.size().x + 54.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::click());
    let (fill, text_color, border) = if primary {
        (
            Color32::WHITE,
            Color32::from_rgb(0x10, 0x55, 0x96),
            Stroke::NONE,
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 20),
            Color32::WHITE,
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 55)),
        )
    };
    let fill = if resp.hovered() {
        if primary {
            Color32::from_rgb(0xE8, 0xF5, 0xFF)
        } else {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 34)
        }
    } else {
        fill
    };
    ui.painter().rect_filled(rect, Rounding::same(10.0), fill);
    if border != Stroke::NONE {
        ui.painter().rect_stroke(rect, Rounding::same(10.0), border);
    }
    ui.painter().text(
        Pos2::new(rect.left() + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        text,
        font,
        text_color,
    );
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.right() - 17.0, rect.center().y),
        Vec2::splat(13.0),
    );
    icon(ui.painter(), icon_rect, icon_kind, text_color);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn stat_card(
    ui: &mut Ui,
    width: f32,
    icon_kind: Icon,
    label: &str,
    value: &str,
    hint: &str,
    color: Color32,
) -> egui::InnerResponse<()> {
    theme::card().show(ui, |ui| {
            ui.set_width(width - 36.0);
            ui.set_min_height(78.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                ui.painter().rect_filled(
                    r,
                    Rounding::same(9.0),
                    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 24),
                );
                icon(
                    ui.painter(),
                    Rect::from_center_size(r.center(), Vec2::splat(17.0)),
                    icon_kind,
                    color,
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(label).font(regular(11.0)).color(MUTED));
                });
            });
            ui.add_space(8.0);
            ui.label(RichText::new(value).font(bold(21.0)).color(TEXT));
            ui.label(RichText::new(hint).font(regular(10.3)).color(DIM));
        })
}

fn step_row(
    ui: &mut Ui,
    number: usize,
    title: &str,
    desc: &str,
    done: bool,
    active: bool,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 56.0), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.painter().rect_filled(
            rect,
            Rounding::same(10.0),
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 4),
        );
    }
    let circle = Rect::from_center_size(
        Pos2::new(rect.left() + 16.0, rect.center().y),
        Vec2::splat(26.0),
    );
    let color = if done {
        SUCCESS
    } else if active {
        ACCENT
    } else {
        Color32::from_rgb(0x35, 0x47, 0x60)
    };
    ui.painter().circle_filled(
        circle.center(),
        13.0,
        if done || active {
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 30)
        } else {
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 6)
        },
    );
    ui.painter().circle_stroke(
        circle.center(),
        13.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 90)),
    );
    if done {
        icon(
            ui.painter(),
            Rect::from_center_size(circle.center(), Vec2::splat(13.0)),
            Icon::Check,
            SUCCESS,
        );
    } else {
        ui.painter().text(
            circle.center(),
            Align2::CENTER_CENTER,
            number.to_string(),
            medium(11.0),
            if active { ACCENT } else { MUTED },
        );
    }
    ui.painter().text(
        Pos2::new(rect.left() + 40.0, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        title,
        medium(12.0),
        if done { MUTED } else { TEXT },
    );
    ui.painter().text(
        Pos2::new(rect.left() + 40.0, rect.center().y + 8.0),
        Align2::LEFT_CENTER,
        desc,
        regular(10.3),
        DIM,
    );
    ui.painter().text(
        Pos2::new(rect.right() - 8.0, rect.center().y),
        Align2::RIGHT_CENTER,
        if done { "Hecho" } else { "Abrir" },
        regular(10.5),
        if done { SUCCESS } else { MUTED },
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn banner(ui: &mut Ui, icon_kind: Icon, title: &str, text: &str, color: Color32) {
    Frame::none()
        .fill(Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 14))
        .rounding(Rounding::same(13.0))
        .stroke(Stroke::new(1.0_f32,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 45),
        ))
        .inner_margin(Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                icon(ui.painter(), r, icon_kind, color);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);
                    ui.label(RichText::new(title).font(medium(12.5)).color(TEXT));
                    ui.label(RichText::new(text).font(regular(11.0)).color(MUTED));
                });
            });
        });
}

fn mini_stat(ui: &mut Ui, width: f32, label: &str, value: &str) {
    ui.allocate_ui_with_layout(Vec2::new(width, 0.0), Layout::top_down(Align::Min), |ui| {
        ui.label(RichText::new(label).font(regular(10.5)).color(DIM));
        ui.add_space(2.0);
        ui.label(RichText::new(value).font(medium(12.5)).color(TEXT));
    });
}

fn field_label(ui: &mut Ui, number: &str, text: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
        ui.painter().circle_filled(
            r.center(),
            9.0,
            Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 28),
        );
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            number,
            medium(9.5),
            ACCENT,
        );
        ui.label(RichText::new(text).font(medium(11.5)).color(TEXT));
    });
}

fn numbered(ui: &mut Ui, number: usize, title: &str, desc: &str) {
    ui.horizontal_top(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
        ui.painter().circle_filled(
            r.center(),
            10.0,
            Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 22),
        );
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            number.to_string(),
            medium(10.0),
            ACCENT,
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
            ui.label(RichText::new(title).font(medium(11.5)).color(TEXT));
            ui.label(RichText::new(desc).font(regular(10.5)).color(MUTED));
        });
    });
}

fn system_row(ui: &mut Ui, label: &str, value: &str, good: bool) {
    ui.horizontal(|ui| {
        let color = if good { SUCCESS } else { WARN };
        let (r, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 3.0, color);
        ui.label(RichText::new(label).font(regular(11.5)).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(medium(11.5))
                    .color(if good { TEXT } else { WARN }),
            );
        });
    });
}

fn kv(ui: &mut Ui, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).font(regular(11.0)).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).font(medium(11.0)).color(TEXT));
        });
    });
}

fn toggle(ui: &mut Ui, value: &mut bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(42.0, 24.0), Sense::click());
    let color = if *value { ACCENT } else { Color32::from_rgb(0x33, 0x44, 0x5B) };
    ui.painter().rect_filled(rect, Rounding::same(12.0), color);
    let knob_x = if *value { rect.right() - 13.0 } else { rect.left() + 13.0 };
    ui.painter()
        .circle_filled(Pos2::new(knob_x, rect.center().y), 8.5, Color32::WHITE);
    if resp.clicked() {
        *value = !*value;
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn icon_button(ui: &mut Ui, kind: Icon) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            Rounding::same(8.0),
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 7),
        );
    }
    icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(16.0)),
        kind,
        if resp.hovered() { TEXT } else { MUTED },
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn file_row(
    ui: &mut Ui,
    name: &str,
    is_dir: bool,
    size: u64,
    mtime: i64,
    selected: bool,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::click());
    if selected {
        ui.painter()
            .rect_filled(rect, Rounding::same(8.0), Color32::from_rgba_unmultiplied(0x2A, 0xAB, 0xEE, 18));
    } else if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            Rounding::same(8.0),
            Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 4),
        );
    }
    let (r, _) = ui.allocate_exact_size(Vec2::splat(1.0), Sense::hover());
    let _ = r;
    icon(
        ui.painter(),
        Rect::from_center_size(
            Pos2::new(rect.left() + 16.0, rect.center().y),
            Vec2::splat(15.0),
        ),
        if is_dir { Icon::Folder } else { Icon::File },
        if is_dir { ACCENT } else { MUTED },
    );
    ui.painter().text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        regular(12.0),
        TEXT,
    );
    ui.painter().text(
        Pos2::new(rect.right() - 150.0, rect.center().y),
        Align2::RIGHT_CENTER,
        if is_dir { "—".to_string() } else { human_size(size) },
        regular(10.5),
        MUTED,
    );
    let date = format_date(mtime);
    ui.painter().text(
        Pos2::new(rect.right() - 4.0, rect.center().y),
        Align2::RIGHT_CENTER,
        date,
        regular(10.5),
        DIM,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn format_date(ts: i64) -> String {
    if ts <= 0 {
        return "—".to_string();
    }
    use chrono::TimeZone;
    match chrono::Local.timestamp_opt(ts, 0).single() {
        Some(dt) => dt.format("%d %b %H:%M").to_string(),
        None => "—".to_string(),
    }
}

//! Janela do aplicativo: todas as telas.

#![allow(dead_code)]

use crate::device::{self, Command, Hub, Status, TextStatus, lock};
use crate::platform;
use crate::protocol::{
    self, AudioMode, CUSTOM_MODE_NAMES, Connection, InputState, MicLed, PlayerBrightness, PlayerLed, TriggerConfig,
    TriggerMode, TriggerPreset,
};
use crate::remote::{self, CliRequest};
use crate::settings::{
    self, Emulation, GameEntry, Language, LedMode, OverlayPos, Profile, RainbowSpeed, Settings, Stretch,
};
use crate::tray::{self, Tray, TrayFlags};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const SCREENSHOT_FRAME: u32 = 120;
const SCREENSHOT_RETRY_FRAMES: u32 = 60;
const TITLE_HEIGHT: f32 = 32.0;
const TABS_HEIGHT: f32 = 36.0;
const RACK_HEIGHT: f32 = 42.0;

const LED_COLORS: [(&str, [u8; 3]); 16] = [
    ("Blue", [0, 0, 255]),
    ("Red", [255, 0, 0]),
    ("Green", [0, 128, 0]),
    ("Lime", [0, 255, 0]),
    ("Yellow", [255, 255, 0]),
    ("Orange", [255, 165, 0]),
    ("Purple", [128, 0, 128]),
    ("Magenta", [255, 0, 255]),
    ("Pink", [255, 192, 203]),
    ("Cyan", [0, 255, 255]),
    ("Teal", [0, 128, 128]),
    ("White", [255, 255, 255]),
    ("Silver", [192, 192, 192]),
    ("Gold", [255, 215, 0]),
    ("Crimson", [220, 20, 60]),
    ("Black", [0, 0, 0]),
];

const BACKGROUNDS: [([u8; 3], [u8; 3]); 9] = [
    ([18, 24, 38], [52, 36, 78]),
    ([12, 44, 58], [20, 92, 88]),
    ([50, 22, 30], [120, 46, 40]),
    ([20, 20, 22], [70, 70, 76]),
    ([14, 36, 72], [36, 110, 160]),
    ([44, 30, 12], [132, 92, 28]),
    ([30, 16, 54], [120, 40, 110]),
    ([10, 46, 30], [44, 118, 70]),
    ([22, 46, 66], [78, 52, 72]),
];

const DEFAULT_BACKGROUND: usize = 8;
const DEFAULT_BACKDROP: [[[u8; 3]; 3]; 3] = [
    [[15, 120, 167], [109, 156, 200], [121, 158, 202]],
    [[90, 126, 178], [175, 183, 220], [178, 167, 209]],
    [[160, 121, 166], [222, 172, 199], [234, 177, 184]],
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Controller,
    Games,
    Sense2Key,
    Settings,
    Info,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ControllerTab {
    Input,
    Overlay,
    Details,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    App,
    Controller,
    Background,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ApplyTarget {
    Left,
    Right,
    Both,
}

/// Entrada da lista de modos da tela inicial.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ModeItem {
    Trigger(TriggerMode),
    Vibration,
}

const MODE_ITEMS: [(&str, &str, ModeItem); 22] = [
    ("Gatilho normal", "Normal Trigger", ModeItem::Trigger(TriggerMode::Normal)),
    ("Gatilho GameCube", "GameCube Trigger", ModeItem::Trigger(TriggerMode::GameCube)),
    ("Gatilho muito macio", "Very Soft Trigger", ModeItem::Trigger(TriggerMode::VerySoft)),
    ("Gatilho macio", "Soft Trigger", ModeItem::Trigger(TriggerMode::Soft)),
    ("Gatilho duro", "Hard Trigger", ModeItem::Trigger(TriggerMode::Hard)),
    ("Gatilho muito duro", "Very Hard Trigger", ModeItem::Trigger(TriggerMode::VeryHard)),
    ("Gatilho duríssimo", "Hardest Trigger", ModeItem::Trigger(TriggerMode::Hardest)),
    ("Gatilho rígido", "Rigid Trigger", ModeItem::Trigger(TriggerMode::Rigid)),
    ("Vibrar gatilho (10)", "Vibrate Trigger 10 Intensity", ModeItem::Trigger(TriggerMode::VibrateTrigger10)),
    ("Vibrar gatilho (intensidade)", "Vibrate Trigger Custom Intensity", ModeItem::Trigger(TriggerMode::VibrateTrigger)),
    ("Vibrar gatilho em pulsos", "Vibrate Trigger Pulse", ModeItem::Trigger(TriggerMode::VibrateTriggerPulse)),
    ("Gatilho picotado", "Choppy Trigger", ModeItem::Trigger(TriggerMode::Choppy)),
    ("Gatilho médio", "Medium Trigger", ModeItem::Trigger(TriggerMode::Medium)),
    ("Valores personalizados", "Custom Trigger Values", ModeItem::Trigger(TriggerMode::CustomTriggerValue)),
    ("Resistência", "Resistance", ModeItem::Trigger(TriggerMode::Resistance)),
    ("Arco", "Bow", ModeItem::Trigger(TriggerMode::Bow)),
    ("Galope", "Galloping", ModeItem::Trigger(TriggerMode::Galloping)),
    ("Arma semiautomática", "Semi Automatic Gun", ModeItem::Trigger(TriggerMode::SemiAutomaticGun)),
    ("Arma automática", "Automatic Gun", ModeItem::Trigger(TriggerMode::AutomaticGun)),
    ("Máquina", "Machine", ModeItem::Trigger(TriggerMode::Machine)),
    ("Calibrar gatilho", "Calibrate Trigger", ModeItem::Trigger(TriggerMode::Calibrate)),
    ("Vibração do controle", "Controller Vibration", ModeItem::Vibration),
];

const PLAYER_ITEMS: [(&str, &str, PlayerLed); 9] = [
    ("Um", "One", PlayerLed::One),
    ("Dois", "Two", PlayerLed::Two),
    ("Três", "Three", PlayerLed::Three),
    ("Quatro", "Four", PlayerLed::Four),
    ("Cinco", "Five", PlayerLed::Five),
    ("Todos ligados", "All ON", PlayerLed::AllOn),
    ("Todos desligados", "All OFF", PlayerLed::AllOff),
    ("Personalizado", "Custom", PlayerLed::Custom),
    ("Bateria", "Battery Level", PlayerLed::BatteryLevel),
];

const TOUCH_BUTTONS: [&str; 10] = ["L1", "R1", "L2", "R2", "L3", "R3", "Cross", "Circle", "Square", "Triangle"];

#[derive(Clone, Copy)]
pub struct Palette {
    pub card: Color32,
    pub title: Color32,
    pub text: Color32,
    pub faint: Color32,
    pub bar: Color32,
    pub accent: Color32,
    pub line: Color32,
    pub card_dim: Color32,
    pub dim_text: Color32,
    pub cyan: Color32,
    pub purple: Color32,
    pub green: Color32,
    pub yellow: Color32,
    pub red: Color32,
    pub card_border: Color32,
    pub bg: Color32,
}

impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                card: Color32::from_rgb(22, 24, 31),        // #16181F Cyberpunk Dark Card
                title: Color32::WHITE,
                text: Color32::WHITE,
                faint: Color32::from_rgb(142, 149, 165),    // #8E95A5 Slate Muted Text
                bar: Color32::from_rgb(13, 14, 18),         // #0D0E12 Dark Slate Header
                accent: Color32::from_rgb(0, 229, 255),     // #00E5FF Neon Cyan
                line: Color32::from_rgb(37, 40, 54),        // #252836 Subtle Border
                card_dim: Color32::from_rgb(18, 20, 26),
                dim_text: Color32::from_rgb(110, 118, 134),
                cyan: Color32::from_rgb(0, 229, 255),       // #00E5FF Neon Cyan
                purple: Color32::from_rgb(138, 43, 226),    // #8A2BE2 Haptic Purple
                green: Color32::from_rgb(0, 230, 118),      // #00E676 Neon Green
                yellow: Color32::from_rgb(255, 214, 0),     // #FFD600 Warning Yellow
                red: Color32::from_rgb(255, 23, 68),        // #FF1744 Critical Red
                card_border: Color32::from_rgb(37, 40, 54), // #252836
                bg: Color32::from_rgb(13, 14, 18),          // #0D0E12 Dark Slate
            }
        } else {
            Self {
                card: Color32::from_rgb(245, 247, 250),
                title: Color32::from_rgb(20, 24, 32),
                text: Color32::from_rgb(20, 24, 32),
                faint: Color32::from_rgb(110, 116, 126),
                bar: Color32::from_rgb(230, 234, 240),
                accent: Color32::from_rgb(0, 150, 220),
                line: Color32::from_rgb(210, 215, 225),
                card_dim: Color32::from_rgb(235, 238, 244),
                dim_text: Color32::from_rgb(120, 126, 138),
                cyan: Color32::from_rgb(0, 150, 220),
                purple: Color32::from_rgb(138, 43, 226),
                green: Color32::from_rgb(0, 200, 100),
                yellow: Color32::from_rgb(230, 180, 0),
                red: Color32::from_rgb(230, 40, 60),
                card_border: Color32::from_rgb(210, 215, 225),
                bg: Color32::from_rgb(240, 242, 246),
            }
        }
    }
}

/// Ícone próprio: um controle estilizado.
pub fn app_icon() -> egui::IconData {
    let size = 32u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let mut put = |x: i32, y: i32, c: [u8; 4]| {
        if (0..size as i32).contains(&x) && (0..size as i32).contains(&y) {
            let i = (y as u32 * size + x as u32) as usize * 4;
            rgba[i..i + 4].copy_from_slice(&c);
        }
    };
    for y in 0..32 {
        for x in 0..32 {
            let (fx, fy) = (x as f32 - 15.5, y as f32 - 15.5);
            let body = (fx / 14.0).powi(2) + (fy / 8.0).powi(2) <= 1.0;
            let left = ((fx + 9.0) / 5.0).powi(2) + ((fy - 7.0) / 7.0).powi(2) <= 1.0;
            let right = ((fx - 9.0) / 5.0).powi(2) + ((fy - 7.0) / 7.0).powi(2) <= 1.0;
            if body || left || right {
                put(x, y, [60, 130, 230, 255]);
            }
            if (fx + 7.0).powi(2) + (fy + 1.0).powi(2) <= 6.0 || (fx - 7.0).powi(2) + (fy + 1.0).powi(2) <= 6.0 {
                put(x, y, [240, 244, 250, 255]);
            }
        }
    }
    egui::IconData { rgba, width: size, height: size }
}

/// Tela inicial; `--page` ou `SENSEDECK_PAGE` permite abrir outra, útil para conferir as telas.
fn start_page() -> Page {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--page") {
        if let Some(p) = args.get(pos + 1) {
            match p.as_str() {
                "controller" => return Page::Controller,
                "games" => return Page::Games,
                "sense2key" => return Page::Sense2Key,
                "settings" => return Page::Settings,
                "info" => return Page::Info,
                _ => {}
            }
        }
    }
    match std::env::var("SENSEDECK_PAGE").unwrap_or_default().as_str() {
        "controller" => Page::Controller,
        "games" => Page::Games,
        "sense2key" => Page::Sense2Key,
        "settings" => Page::Settings,
        "info" => Page::Info,
        _ => Page::Home,
    }
}

fn tr(lang: Language, pt: &'static str, en: &'static str) -> &'static str {
    if lang == Language::PtBr { pt } else { en }
}

fn slider_u8(ui: &mut Ui, value: &mut u8, range: std::ops::RangeInclusive<u8>) -> bool {
    ui.add(egui::Slider::new(value, range).integer()).changed()
}

fn row_label(ui: &mut Ui, text: &str, width: f32) {
    ui.add_sized([width, 20.0], egui::Label::new(RichText::new(text).family(bold()).size(13.0)).truncate());
}

pub struct App {
    hub: Hub,
    s: Settings,
    profiles: Vec<Profile>,
    games: Vec<GameEntry>,
    page: Page,
    controller_tab: ControllerTab,
    settings_tab: SettingsTab,
    apply_target: ApplyTarget,
    mode_item: usize,
    draft: TriggerConfig,
    vibrate_intensity: u8,
    vibrate_seconds: u32,
    text_path: String,
    text_stop: Option<Arc<AtomicBool>>,
    game_name: Option<String>,
    udp_stop: Option<Arc<AtomicBool>>,
    udp_error: Option<String>,
    selected_profile: Option<usize>,
    profile_status: String,
    new_profile_name: String,
    delay_text: String,
    editing_keys: bool,
    game_search: String,
    new_game: GameEntry,
    selected_game: Option<usize>,
    overlay_open: bool,
    background_tex: Option<(String, egui::TextureHandle)>,
    screenshot: Option<PathBuf>,
    frame: u32,
    tray: Option<Tray>,
    tray_flags: Arc<TrayFlags>,
    window_hidden: bool,
    autostart_error: Option<String>,
    exit_confirm: bool,
    reset_confirm: bool,
    last_fg_check: std::time::Instant,
    active_game_profile: Option<String>,
    default_left_trigger: Option<TriggerConfig>,
    default_right_trigger: Option<TriggerConfig>,
    default_emulation: Option<Emulation>,
    default_led: Option<[u8; 3]>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, screenshot: Option<PathBuf>, request: CliRequest) -> Self {
        let hub = device::start();
        let is_shot = screenshot.is_some();
        let s = if is_shot { Settings::default() } else { settings::load_settings() };
        let tray_flags = Arc::new(TrayFlags::default());
        let tray = if is_shot { None } else { tray::create(tray_flags.clone(), cc.egui_ctx.clone()) };
        tray::keep_alive(cc.egui_ctx.clone());

        let mut app = Self {
            hub,
            profiles: if is_shot { Vec::new() } else { settings::load_profiles() },
            games: if is_shot { Vec::new() } else { settings::load_games() },
            page: start_page(),
            controller_tab: ControllerTab::Input,
            settings_tab: SettingsTab::App,
            apply_target: ApplyTarget::Right,
            mode_item: 0,
            draft: s.last_right.clone(),
            vibrate_intensity: 1,
            vibrate_seconds: 1,
            text_path: String::new(),
            text_stop: None,
            game_name: request.game_name.clone(),
            udp_stop: None,
            udp_error: None,
            selected_profile: None,
            profile_status: String::new(),
            new_profile_name: String::new(),
            delay_text: String::new(),
            editing_keys: false,
            game_search: String::new(),
            new_game: GameEntry::default(),
            selected_game: None,
            overlay_open: false,
            background_tex: None,
            screenshot,
            frame: 0,
            tray,
            tray_flags,
            window_hidden: false,
            autostart_error: None,
            exit_confirm: false,
            reset_confirm: false,
            last_fg_check: std::time::Instant::now(),
            active_game_profile: None,
            default_left_trigger: None,
            default_right_trigger: None,
            default_emulation: None,
            default_led: None,
            s,
        };
        install_fonts(&cc.egui_ctx);
        app.apply_visuals(&cc.egui_ctx);
        app.push_live();
        app.push_output();
        if !is_shot {
            if app.s.load_last_trigger {
                let mut o = lock(&app.hub.output);
                o.left = app.s.last_left.clone();
                o.right = app.s.last_right.clone();
            }
            if app.s.udp_listen {
                app.start_udp();
            }
            if let Some(path) = request.file_location {
                app.text_path = path;
                app.start_text();
            }
            if request.run_silent || app.s.start_minimized {
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                app.window_hidden = true;
            }
            if app.s.auto_connect {
                lock(&app.hub.live).want_connection = true;
            }
        }
        // Diagnóstico: captura de tela com o controle conectado de verdade.
        if is_shot && std::env::var_os("SENSEDECK_CONNECT").is_some() {
            lock(&app.hub.live).want_connection = true;
        }
        app
    }

    fn lang(&self) -> Language {
        self.s.language
    }

    fn palette(&self) -> Palette {
        Palette::new(self.s.dark_mode)
    }

    fn apply_visuals(&self, ctx: &egui::Context) {
        let p = self.palette();
        let mut visuals = egui::Visuals::dark();
        visuals.override_text_color = Some(p.text);
        visuals.selection.bg_fill = p.accent;
        visuals.panel_fill = p.bg;
        visuals.window_fill = p.bg;
        visuals.extreme_bg_color = Color32::from_rgb(16, 18, 24);
        let widgets = &mut visuals.widgets;
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.card_border);
        widgets.noninteractive.bg_fill = p.card;
        widgets.noninteractive.corner_radius = CornerRadius::same(6);
        for (w, fill_alpha) in [(&mut widgets.inactive, 40), (&mut widgets.hovered, 80), (&mut widgets.active, 120), (&mut widgets.open, 80)] {
            w.weak_bg_fill = Color32::from_rgba_unmultiplied(35, 40, 54, fill_alpha);
            w.bg_fill = p.card;
            w.bg_stroke = Stroke::new(1.0, p.card_border);
            w.corner_radius = CornerRadius::same(6);
            w.expansion = 0.0;
        }
        ctx.set_visuals(visuals);
        ctx.global_style_mut(|style| {
            style.spacing.item_spacing = vec2(8.0, 6.0);
            style.spacing.slider_width = 150.0;
            style.spacing.slider_rail_height = 4.0;
            style.visuals.handle_shape = egui::style::HandleShape::Circle;
            style.spacing.button_padding = vec2(10.0, 5.0);
        });
    }

    fn led_color(&self) -> [u8; 3] {
        match self.s.led_mode {
            LedMode::Custom => self.s.led_custom,
            _ => LED_COLORS[self.s.led_color_index.min(LED_COLORS.len() - 1)].1,
        }
    }

    fn push_live(&self) {
        let s = &self.s;
        let mut live = lock(&self.hub.live);
        let want = live.want_connection;
        let profile = live.profile.clone();
        *live = device::LiveConfig {
            want_connection: want,
            search_until_connected: s.search_until_connected,
            steam_coexistence_mode: s.steam_coexistence_mode,
            lightshow_on_connect: s.lightshow_on_connect,
            emulation: s.emulation,
            hide_controller: s.hide_controller,
            left_threshold: s.left_threshold,
            right_threshold: s.right_threshold,
            left_deadzone: s.left_stick_deadzone,
            right_deadzone: s.right_stick_deadzone,
            led_mode: s.led_mode,
            rainbow_speed: s.rainbow_speed,
            flash_while_charging: s.flash_while_charging,
            mic_up_game_bar: s.mic_up_game_bar,
            touchpad_mouse: s.touchpad_mouse,
            touch_scroll_speed: s.touch_scroll_speed,
            touch_invert_scroll: s.touch_invert_scroll,
            touch_normal: s.touch_normal_sens,
            touch_slow: s.touch_slow_sens,
            touch_fast: s.touch_fast_sens,
            touch_slow_button: s.touch_slow_button.clone(),
            touch_fast_button: s.touch_fast_button.clone(),
            touch_right_click_button: s.touch_right_click_button.clone(),
            touch_left_hold_button: s.touch_left_hold_button.clone(),
            profile,
        };
    }

    fn push_output(&self) {
        remote::apply_settings_to_output(&self.hub, &self.s, self.led_color());
    }

    /// Registra as mudanças: atualiza o controle e guarda em disco.
    fn commit(&self) {
        self.push_live();
        self.push_output();
        if self.screenshot.is_none() {
            settings::save_settings(&self.s);
        }
    }

    fn start_udp(&mut self) {
        self.stop_udp();
        let stop = Arc::new(AtomicBool::new(false));
        match remote::start_udp(self.hub.clone(), self.s.udp_port, stop.clone()) {
            Ok(()) => {
                self.udp_stop = Some(stop);
                self.udp_error = None;
            }
            Err(e) => self.udp_error = Some(e),
        }
    }

    fn stop_udp(&mut self) {
        if let Some(stop) = self.udp_stop.take() {
            stop.store(true, Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }

    fn start_text(&mut self) {
        self.stop_text();
        let stop = Arc::new(AtomicBool::new(false));
        remote::start_text_reader(self.hub.clone(), PathBuf::from(&self.text_path), stop.clone());
        self.text_stop = Some(stop);
    }

    fn stop_text(&mut self) {
        if let Some(stop) = self.text_stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }

    fn draw_background(&mut self, ui: &mut Ui, rect: Rect) {
        let painter = ui.painter_at(rect);
        if self.s.custom_background && !self.s.custom_background_path.is_empty() {
            let key = format!("{}|{}", self.s.custom_background_path, self.s.custom_background_blur);
            if self.background_tex.as_ref().map(|t| &t.0) != Some(&key) {
                self.background_tex = load_background(ui.ctx(), &self.s.custom_background_path, self.s.custom_background_blur)
                    .map(|tex| (key.clone(), tex));
            }
            if let Some((_, tex)) = &self.background_tex {
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                let image_rect = fit_rect(rect, tex.size_vec2(), self.s.custom_background_stretch);
                painter.rect_filled(rect, CornerRadius::ZERO, Color32::BLACK);
                painter.image(tex.id(), image_rect, uv, Color32::WHITE);
                return;
            }
        }
        if self.s.background as usize == DEFAULT_BACKGROUND {
            draw_default_backdrop(&painter, rect, self.s.dark_mode);
            return;
        }
        let (top, bottom) = BACKGROUNDS[(self.s.background as usize).min(BACKGROUNDS.len() - 1)];
        let to_color = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
        let (top, bottom) = if self.s.dark_mode {
            (to_color(top), to_color(bottom))
        } else {
            (lighten(to_color(top)), lighten(to_color(bottom)))
        };
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(rect.left_top(), top);
        mesh.colored_vertex(rect.right_top(), top);
        mesh.colored_vertex(rect.right_bottom(), bottom);
        mesh.colored_vertex(rect.left_bottom(), bottom);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(mesh));
    }

    fn card(&self, ui: &mut Ui, rect: Rect, title: &str, add: impl FnOnce(&mut Ui)) {
        let p = self.palette();
        self.card_filled(ui, rect, title, p.card, p.title, add);
    }

    fn card_filled(&self, ui: &mut Ui, rect: Rect, title: &str, fill: Color32, title_color: Color32, add: impl FnOnce(&mut Ui)) {
        let p = self.palette();
        let border = if self.s.border_color {
            let [r, g, b, a] = self.s.border_rgba;
            Stroke::new(1.5, Color32::from_rgba_unmultiplied(r, g, b, a))
        } else {
            Stroke::new(1.0, p.card_border)
        };
        ui.painter().rect(rect, CornerRadius::same(10), fill, border, egui::StrokeKind::Inside);
        let inner = rect.shrink2(vec2(16.0, 10.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        if !title.is_empty() {
            let cx = rect.center().x;
            ui.painter().text(pos2(cx, rect.top() + 17.5), Align2::CENTER_CENTER, title, FontId::new(20.0, bold()), title_color);
            let w = rect.width() * 0.7;
            ui.painter().hline(cx - w / 2.0..=cx + w / 2.0, rect.top() + 34.0, Stroke::new(1.0, p.line));
            child.add_space(34.0);
        }
        add(&mut child);
    }

    fn title_bar(&mut self, ui: &mut Ui) {
        let p = self.palette();
        let lang = self.lang();
        ui.horizontal(|ui| {
            ui.set_height(TITLE_HEIGHT);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(14.0);

            // Brand Logo & Cyberpunk Badge
            let (logo, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            draw_gamepad(ui.painter(), logo, p.cyan);
            ui.add_space(8.0);
            ui.label(RichText::new("SENSEDECK").size(14.0).family(bold()).color(p.cyan));
            ui.add_space(8.0);

            let (badge_rect, _) = ui.allocate_exact_size(vec2(76.0, 18.0), Sense::hover());
            ui.painter().rect_filled(badge_rect, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0, 229, 255, 30));
            ui.painter().rect_stroke(badge_rect, CornerRadius::same(3), Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 229, 255, 90)), egui::StrokeKind::Inside);
            ui.painter().text(badge_rect.center(), Align2::CENTER_CENTER, "PRO EDITION", FontId::new(9.5, bold()), p.cyan);

            ui.add_space(8.0);
            let (sub_rect, _) = ui.allocate_exact_size(vec2(130.0, 18.0), Sense::hover());
            ui.painter().text(sub_rect.center(), Align2::CENTER_CENTER, "1000Hz LOW-LATENCY", FontId::proportional(10.0), p.faint);

            let rest = ui.available_size();
            let (_, response) = ui.allocate_exact_size(vec2((rest.x - 138.0).max(0.0), TITLE_HEIGHT), Sense::click_and_drag());
            if response.drag_started() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if response.double_clicked() {
                let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            if window_button(ui, WindowGlyph::Minimize, p.text) {
                if self.s.minimize_to_tray && self.tray.is_some() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    self.window_hidden = true;
                } else {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            if window_button(ui, WindowGlyph::Maximize, p.text) {
                let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
            }
            if window_button(ui, WindowGlyph::Close, p.text) {
                self.exit_confirm = true;
            }
        });
        if self.exit_confirm {
            let (yes, no) = (tr(lang, "Sair", "Exit"), tr(lang, "Cancelar", "Cancel"));
            let title = tr(lang, "Tem certeza que deseja sair?", "Are you sure you want to exit?");
            egui::Window::new(title).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ui.ctx(), |ui| {
                ui.horizontal(|ui| {
                    if ui.button(yes).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.button(no).clicked() {
                        self.exit_confirm = false;
                    }
                });
            });
        }
    }

    fn tab_bar(&mut self, ui: &mut Ui, state: &device::DeviceState) {
        let p = self.palette();
        let lang = self.lang();
        ui.horizontal(|ui| {
            ui.set_height(TABS_HEIGHT);
            ui.add_space(20.0);
            let tabs = [
                (Page::Home, tr(lang, "Dashboard", "Dashboard")),
                (Page::Controller, tr(lang, "Controle", "Controller")),
                (Page::Games, tr(lang, "Jogos", "Games")),
                (Page::Sense2Key, "Sense2Key"),
                (Page::Settings, tr(lang, "Configurações", "Settings")),
                (Page::Info, "Info"),
            ];
            for (page, text) in tabs {
                let is_active = self.page == page;
                let text_color = if is_active { p.cyan } else { p.faint };
                let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::new(14.0, bold()), text_color);
                let (rect, response) = ui.allocate_exact_size(vec2(24.0 + galley.size().x, TABS_HEIGHT), Sense::click());
                if response.clicked() {
                    self.page = page;
                }
                let cy = rect.center().y - 1.0;
                let icon = Rect::from_center_size(pos2(rect.left() + 9.0, cy), vec2(16.0, 16.0));
                draw_tab_icon(ui.painter(), icon, page, text_color);
                ui.painter().galley(pos2(rect.left() + 24.0, cy - galley.size().y / 2.0), galley, text_color);
                if is_active {
                    ui.painter().hline(rect.left() - 4.0..=rect.right() + 4.0, rect.bottom() - 2.0, Stroke::new(2.5, p.cyan));
                }
                ui.add_space(18.0);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(20.0);
                let connected = state.status == Status::Connected;

                // Segmented Battery Meter
                let battery_val = if connected { state.input.battery } else { 0 };
                let is_charging = connected && state.input.charging;
                if is_charging {
                    let (charge_rect, _) = ui.allocate_exact_size(vec2(90.0, 20.0), Sense::hover());
                    ui.painter().rect_filled(charge_rect, CornerRadius::same(3), Color32::from_rgba_unmultiplied(255, 214, 0, 30));
                    ui.painter().rect_stroke(charge_rect, CornerRadius::same(3), Stroke::new(1.0, p.yellow), egui::StrokeKind::Inside);
                    ui.painter().text(charge_rect.center(), Align2::CENTER_CENTER, "⚡ CARREGANDO", FontId::new(10.0, bold()), p.yellow);
                    ui.add_space(4.0);
                }
                let bat_text = if connected { format!("{battery_val}%") } else { "--".to_string() };
                ui.label(RichText::new(bat_text).size(12.0).family(bold()).color(p.text));
                draw_battery(ui, battery_val, connected, is_charging, p);
                ui.add_space(10.0);

                // Polling Rate & Latency
                let (poll_rect, _) = ui.allocate_exact_size(vec2(136.0, 22.0), Sense::hover());
                ui.painter().rect_filled(poll_rect, CornerRadius::same(4), Color32::from_rgb(20, 24, 34));
                ui.painter().rect_stroke(poll_rect, CornerRadius::same(4), Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
                let poll_text = if connected {
                    if state.polling_hz > 0 {
                        let ms = 1000.0 / (state.polling_hz as f32);
                        format!("{} Hz · {:.1} ms", state.polling_hz, ms)
                    } else {
                        "1000 Hz · 1.0 ms".to_string()
                    }
                } else {
                    "POLLING STANDBY".to_string()
                };
                ui.painter().text(poll_rect.center(), Align2::CENTER_CENTER, poll_text, FontId::new(10.5, bold()), if connected { p.cyan } else { p.faint });
                ui.add_space(6.0);

                // Connection status pill with dynamic glowing indicator
                let (conn_rect, conn_resp) = ui.allocate_exact_size(vec2(150.0, 24.0), Sense::click());
                let (conn_text, conn_color) = match (state.status, state.connection) {
                    (Status::Connected, Some(Connection::Usb)) => ("USB CONECTADO", p.green),
                    (Status::Connected, Some(Connection::Bluetooth)) => ("BT CONECTADO", p.cyan),
                    (Status::Connecting, _) => ("CONECTANDO...", p.yellow),
                    (Status::Searching, _) => ("BUSCANDO...", p.yellow),
                    (Status::Lost, _) => ("RECONECTANDO", p.red),
                    _ => ("DESCONECTADO", p.faint),
                };
                let bg_pill = if connected { Color32::from_rgba_unmultiplied(0, 230, 118, 20) } else { Color32::from_rgb(22, 25, 33) };
                ui.painter().rect_filled(conn_rect, CornerRadius::same(4), bg_pill);
                ui.painter().rect_stroke(conn_rect, CornerRadius::same(4), Stroke::new(1.0, if connected { conn_color } else { p.line }), egui::StrokeKind::Inside);
                ui.painter().circle_filled(pos2(conn_rect.left() + 12.0, conn_rect.center().y), 4.0, conn_color);
                ui.painter().text(pos2(conn_rect.left() + 24.0, conn_rect.center().y), Align2::LEFT_CENTER, conn_text, FontId::new(11.0, bold()), conn_color);
                if conn_resp.clicked() {
                    if connected {
                        self.hub.send(Command::Disconnect);
                    } else {
                        lock(&self.hub.live).want_connection = true;
                    }
                }
            });
        });
    }

    /// Device Rack superior: Seletor de jogadores P1 a P4 e Cartão de Telemetria de Hardware
    fn device_rack_bar(&mut self, ui: &mut Ui, state: &device::DeviceState) {
        let p = self.palette();
        let lang = self.lang();
        let connected = state.status == Status::Connected;

        // Atualiza dinamicamente o modelo do Jogador 1 a partir do hardware detectado
        if connected {
            if let Some(detected) = state.controller_family {
                if self.s.player_controllers[0] != detected {
                    self.s.player_controllers[0] = detected;
                }
            }
        }

        ui.horizontal(|ui| {
            ui.set_height(RACK_HEIGHT);
            ui.add_space(20.0);

            // Slots de Jogador (Player 1 a 4)
            for slot in 0..4 {
                let is_selected = self.s.selected_player == slot;
                let family = self.s.player_controllers[slot];

                let (status_text, status_color) = if slot == 0 {
                    match (state.status, state.connection) {
                        (Status::Connected, _) => (tr(lang, "ATIVO", "ACTIVE"), p.green),
                        (Status::Connecting | Status::Searching, _) => (tr(lang, "BUSCANDO", "SEARCHING"), p.yellow),
                        (Status::Lost, _) => (tr(lang, "RECONECTANDO", "RECONNECTING"), p.red),
                        _ => (tr(lang, "DESCONECTADO", "DISCONNECTED"), p.faint),
                    }
                } else {
                    (tr(lang, "EM ESPERA", "STANDBY"), p.faint)
                };

                let slot_w = 170.0;
                let (rect, resp) = ui.allocate_exact_size(vec2(slot_w, 32.0), Sense::click());
                if resp.clicked() {
                    self.s.selected_player = slot;
                    self.commit();
                }

                let bg_color = if is_selected {
                    Color32::from_rgba_unmultiplied(0, 229, 255, 28)
                } else {
                    Color32::from_rgb(18, 20, 26)
                };
                let border_stroke = if is_selected {
                    Stroke::new(1.5, p.cyan)
                } else {
                    Stroke::new(1.0, Color32::from_rgb(34, 38, 50))
                };
                ui.painter().rect(rect, CornerRadius::same(5), bg_color, border_stroke, egui::StrokeKind::Inside);

                // Mini LEDs de jogador (1 a 4 pontinhos de LED iluminados)
                let led_cy = rect.center().y;
                let start_x = rect.left() + 9.0;
                for dot in 0..4 {
                    let dot_x = start_x + (dot as f32) * 5.5;
                    let is_lit = dot <= slot;
                    let dot_color = if is_lit {
                        if is_selected { p.cyan } else { Color32::from_rgb(80, 160, 255) }
                    } else {
                        Color32::from_rgb(36, 40, 52)
                    };
                    ui.painter().circle_filled(pos2(dot_x, led_cy), 1.6, dot_color);
                }

                let p_num = format!("P{}", slot + 1);
                let label_x = start_x + 28.0;
                let title = format!("{p_num}: {}", family.name());
                let title_galley = ui.painter().layout_no_wrap(
                    title,
                    FontId::new(10.5, bold()),
                    if is_selected { Color32::WHITE } else { p.faint },
                );
                ui.painter().galley(pos2(label_x, rect.top() + 3.0), title_galley, Color32::WHITE);

                // Indicador de status do slot
                ui.painter().circle_filled(pos2(label_x + 3.0, rect.bottom() - 8.0), 2.5, status_color);
                ui.painter().text(
                    pos2(label_x + 9.0, rect.bottom() - 8.0),
                    Align2::LEFT_CENTER,
                    status_text,
                    FontId::proportional(9.0),
                    status_color,
                );

                ui.add_space(6.0);
            }

            // Cartão de Telemetria de Hardware (Header Central)
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(20.0);

                // Polling Rate & Latência
                let (poll_r, _) = ui.allocate_exact_size(vec2(136.0, 26.0), Sense::hover());
                ui.painter().rect_filled(poll_r, CornerRadius::same(4), Color32::from_rgb(20, 24, 34));
                ui.painter().rect_stroke(poll_r, CornerRadius::same(4), Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
                let hz_text = if connected {
                    if state.polling_hz > 0 {
                        format!("⚡ {}Hz ({:.1}ms)", state.polling_hz, 1000.0 / state.polling_hz as f32)
                    } else {
                        "⚡ 1000Hz (1.0ms)".to_string()
                    }
                } else {
                    "POLLING STANDBY".to_string()
                };
                ui.painter().circle_filled(pos2(poll_r.left() + 10.0, poll_r.center().y), 3.0, if connected { p.green } else { p.faint });
                ui.painter().text(pos2(poll_r.center().x + 5.0, poll_r.center().y), Align2::CENTER_CENTER, hz_text, FontId::new(10.5, bold()), if connected { p.cyan } else { p.faint });
                ui.add_space(6.0);

                // Bateria Segmentada & Raio de Carga
                let (bat_r, _) = ui.allocate_exact_size(vec2(120.0, 26.0), Sense::hover());
                ui.painter().rect_filled(bat_r, CornerRadius::same(4), Color32::from_rgb(20, 24, 34));
                ui.painter().rect_stroke(bat_r, CornerRadius::same(4), Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
                let (bat_str, bat_col) = if connected {
                    let pct = state.input.battery;
                    if state.input.charging {
                        (format!("⚡ CARREGANDO {pct}%"), p.yellow)
                    } else {
                        (format!("🔋 BATERIA {pct}%"), if pct > 20 { p.green } else { p.red })
                    }
                } else {
                    ("🔋 BATERIA --".to_string(), p.faint)
                };
                ui.painter().text(bat_r.center(), Align2::CENTER_CENTER, bat_str, FontId::new(10.5, bold()), bat_col);
                ui.add_space(6.0);

                // Tipo de Conexão com indicador
                let (conn_r, _) = ui.allocate_exact_size(vec2(165.0, 26.0), Sense::hover());
                let (conn_label, conn_col) = match (state.status, state.connection) {
                    (Status::Connected, Some(Connection::Usb)) => ("⚡ USB ALTA VELOCIDADE", p.green),
                    (Status::Connected, Some(Connection::Bluetooth)) => ("📶 BT 5.1 LOW-LATENCY", p.cyan),
                    (Status::Connecting | Status::Searching, _) => ("⏳ LOCALIZANDO...", p.yellow),
                    _ => ("○ DESCONECTADO", p.faint),
                };
                ui.painter().rect_filled(conn_r, CornerRadius::same(4), Color32::from_rgba_unmultiplied(conn_col.r(), conn_col.g(), conn_col.b(), 20));
                ui.painter().rect_stroke(conn_r, CornerRadius::same(4), Stroke::new(1.0, conn_col), egui::StrokeKind::Inside);
                ui.painter().text(conn_r.center(), Align2::CENTER_CENTER, conn_label, FontId::new(10.5, bold()), conn_col);
            });
        });
    }

    fn apply_preset(&mut self, preset: protocol::TriggerPreset, target: ApplyTarget) {
        let cfg = preset.to_config();
        let left = target != ApplyTarget::Right;
        let right = target != ApplyTarget::Left;
        {
            let mut o = lock(&self.hub.output);
            if left {
                o.left = cfg.clone();
            }
            if right {
                o.right = cfg.clone();
            }
        }
        if left {
            self.s.last_left = cfg.clone();
        }
        if right {
            self.s.last_right = cfg;
        }
        self.commit();
    }

    fn home_page(&mut self, ui: &mut Ui, area: Rect, state: &device::DeviceState) {
        let p = self.palette();
        let lang = self.lang();
        let current_output = lock(&self.hub.output).clone();
        let l_preset = current_output.left.matching_preset();
        let r_preset = current_output.right.matching_preset();

        let telemetry_h = 242.0;
        let gap_y = 12.0;
        let telemetry_rect = Rect::from_min_size(area.min, vec2(area.width(), telemetry_h));
        let bottom_rect = Rect::from_min_max(
            pos2(area.left(), telemetry_rect.bottom() + gap_y),
            area.max,
        );

        // 1. HERO TELEMETRY CARD (Painel de Feedback Visual Dinâmico)
        self.render_telemetry_card(ui, telemetry_rect, state, &current_output, l_preset, r_preset, p, lang);

        // 2. 1-CLICK TRIGGER PRESETS & QUICK HARDWARE BAR
        self.render_presets_section(ui, bottom_rect, state, l_preset, r_preset, p, lang);
    }

    fn render_telemetry_card(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        state: &device::DeviceState,
        output: &protocol::OutputState,
        l_preset: Option<TriggerPreset>,
        r_preset: Option<TriggerPreset>,
        p: Palette,
        lang: Language,
    ) {
        ui.painter().rect(rect, CornerRadius::same(10), p.card, Stroke::new(1.0, p.card_border), egui::StrokeKind::Inside);

        // Header bar inside card
        let header_rect = Rect::from_min_size(rect.min, vec2(rect.width(), 38.0));
        let top_corners = CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 };
        ui.painter().rect_filled(header_rect, top_corners, Color32::from_rgb(18, 20, 26));
        ui.painter().hline(rect.x_range(), header_rect.bottom(), Stroke::new(1.0, p.line));

        let icon_r = Rect::from_center_size(pos2(rect.left() + 20.0, header_rect.center().y), vec2(16.0, 16.0));
        draw_gamepad(ui.painter(), icon_r, p.cyan);
        ui.painter().text(
            pos2(rect.left() + 38.0, header_rect.center().y),
            Align2::LEFT_CENTER,
            tr(lang, "PAINEL DE FEEDBACK VISUAL DINÂMICO · ATUAÇÃO EM TEMPO REAL", "DYNAMIC VISUAL FEEDBACK PANEL · REAL-TIME HAPTIC TELEMETRY"),
            FontId::new(12.5, bold()),
            Color32::WHITE,
        );

        // Header action buttons
        let mut test_vib = false;
        let mut test_light = false;
        let mut toggle_emul = false;
        let emul_name = match self.s.emulation {
            Emulation::Off => "EMULAÇÃO: DESLIGADA",
            Emulation::Xbox360 => "EMULAÇÃO: XBOX 360",
            Emulation::DualShock4 => "EMULAÇÃO: DUALSHOCK 4",
        };
        ui.scope_builder(egui::UiBuilder::new().max_rect(header_rect).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
            ui.add_space(14.0);
            if ui.add(egui::Button::new(RichText::new(emul_name).size(10.5).family(bold()).color(p.cyan)).fill(Color32::from_rgb(26, 30, 42))).clicked() {
                toggle_emul = true;
            }
            ui.add_space(6.0);
            if ui.add(egui::Button::new(RichText::new(tr(lang, "TESTAR VIBRAÇÃO", "TEST RUMBLE")).size(10.5).family(bold()).color(Color32::WHITE)).fill(Color32::from_rgb(32, 36, 48))).clicked() {
                test_vib = true;
            }
            ui.add_space(6.0);
            if ui.add(egui::Button::new(RichText::new(tr(lang, "SHOW DE LUZES", "LIGHTSHOW")).size(10.5).family(bold()).color(p.purple)).fill(Color32::from_rgb(32, 36, 48))).clicked() {
                test_light = true;
            }
        });
        if test_vib {
            self.hub.send(Command::Vibrate { left: true, right: true, intensity: 200, seconds: 1 });
        }
        if test_light {
            self.hub.send(Command::Lightshow);
        }
        if toggle_emul {
            self.s.emulation = match self.s.emulation {
                Emulation::Xbox360 => Emulation::DualShock4,
                Emulation::DualShock4 => Emulation::Off,
                Emulation::Off => Emulation::Xbox360,
            };
            self.commit();
        }

        // Two columns for L2 and R2
        let content_rect = Rect::from_min_max(pos2(rect.left() + 16.0, header_rect.bottom() + 12.0), rect.max - vec2(16.0, 14.0));
        let col_w = (content_rect.width() - 20.0) / 2.0;
        let l_col = Rect::from_min_size(content_rect.min, vec2(col_w, content_rect.height()));
        let r_col = Rect::from_min_size(pos2(l_col.right() + 20.0, content_rect.top()), vec2(col_w, content_rect.height()));

        ui.painter().vline(content_rect.center().x, content_rect.y_range(), Stroke::new(1.0, p.line));

        self.render_trigger_gauge(
            ui,
            l_col,
            "GATILHO ESQUERDO (L2)",
            state.input.l2,
            l_preset,
            &output.left,
            ApplyTarget::Left,
            p.cyan,
            p,
            lang,
        );

        self.render_trigger_gauge(
            ui,
            r_col,
            "GATILHO DIREITO (R2)",
            state.input.r2,
            r_preset,
            &output.right,
            ApplyTarget::Right,
            p.purple,
            p,
            lang,
        );
    }

    fn render_trigger_gauge(
        &mut self,
        ui: &mut Ui,
        col: Rect,
        title: &str,
        pressure: u8,
        preset: Option<TriggerPreset>,
        config: &protocol::TriggerConfig,
        target: ApplyTarget,
        accent: Color32,
        p: Palette,
        lang: Language,
    ) {
        let y0 = col.top();

        // Title and Preset Badge
        ui.painter().text(pos2(col.left(), y0 + 10.0), Align2::LEFT_CENTER, title, FontId::new(14.0, bold()), Color32::WHITE);
        let preset_text = match preset {
            Some(pr) => pr.title().to_uppercase(),
            None => format!("{:?}", config.mode).to_uppercase(),
        };
        let tag_rect = Rect::from_min_size(pos2(col.right() - 170.0, y0), vec2(170.0, 20.0));
        ui.painter().rect_filled(tag_rect, CornerRadius::same(3), Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 25));
        ui.painter().rect_stroke(tag_rect, CornerRadius::same(3), Stroke::new(1.0, accent), egui::StrokeKind::Inside);
        ui.painter().text(tag_rect.center(), Align2::CENTER_CENTER, preset_text, FontId::new(10.0, bold()), accent);

        // Digital readouts
        let pct = (pressure as f32 / 255.0 * 100.0).round() as u32;
        let pct_str = format!("{pct}%");
        ui.painter().text(pos2(col.left(), y0 + 44.0), Align2::LEFT_CENTER, pct_str, FontId::new(26.0, bold()), Color32::WHITE);
        let raw_str = format!("PRESSÃO BRUTA: {} / 255", pressure);
        ui.painter().text(pos2(col.left() + 75.0, y0 + 44.0), Align2::LEFT_CENTER, raw_str, FontId::proportional(11.5), p.faint);

        // Mechanical Actuation Point determination
        let (notch_pct, notch_label) = match preset {
            Some(TriggerPreset::HairTrigger) => (0.05, tr(lang, "Trava Rígida (0 mm)", "Rigid Lock (0 mm)")),
            Some(TriggerPreset::AbsBraking) => (0.70, tr(lang, "Pulso ABS (>70%)", "ABS Pulse (>70%)")),
            Some(TriggerPreset::MachineGun) => (0.15, tr(lang, "Recuo Cíclico (>15%)", "Cyclic Recoil (>15%)")),
            Some(TriggerPreset::CompoundBow) => (0.80, tr(lang, "Snap Release (80%)", "Snap Release (80%)")),
            _ => match config.mode {
                protocol::TriggerMode::Resistance => (config.resistance[0] as f32 / 10.0, tr(lang, "Zona Resistência", "Resistance Zone")),
                protocol::TriggerMode::Bow => (config.bow[0] as f32 / 10.0, tr(lang, "Zona Arco", "Bow Zone")),
                _ => (0.0, tr(lang, "Gatilho Livre", "Free Travel")),
            },
        };

        // Progress Bar
        let bar_h = 26.0;
        let bar_rect = Rect::from_min_size(pos2(col.left(), y0 + 64.0), vec2(col.width(), bar_h));
        ui.painter().rect_filled(bar_rect, CornerRadius::same(5), Color32::from_rgb(18, 20, 27));
        ui.painter().rect_stroke(bar_rect, CornerRadius::same(5), Stroke::new(1.0, Color32::from_rgb(34, 38, 50)), egui::StrokeKind::Inside);

        let fill_w = bar_rect.width() * (pressure as f32 / 255.0);
        if fill_w > 0.0 {
            let fill_rect = Rect::from_min_size(bar_rect.min, vec2(fill_w, bar_h));
            let fill_color = if pressure > 180 { p.purple } else { p.cyan };
            ui.painter().rect_filled(fill_rect, CornerRadius::same(5), fill_color);
        }

        if notch_pct > 0.0 && notch_pct <= 1.0 {
            let notch_x = bar_rect.left() + bar_rect.width() * notch_pct;
            ui.painter().vline(notch_x, bar_rect.y_range(), Stroke::new(2.0, p.yellow));
            ui.painter().text(pos2(notch_x, bar_rect.bottom() + 10.0), Align2::CENTER_TOP, notch_label, FontId::proportional(10.0), p.yellow);
        }

        // Mode description
        let info_y = y0 + 115.0;
        let mode_desc = match preset {
            Some(TriggerPreset::HairTrigger) => tr(lang, "Modo: Resistência Instantânea · Zona: 0 · Força: 8/8", "Mode: Instant Resistance · Zone: 0 · Force: 8/8"),
            Some(TriggerPreset::AbsBraking) => tr(lang, "Modo: Pulso de Frenagem · Início: 70% · Frequência: 12Hz", "Mode: Braking Pulse · Start: 70% · Freq: 12Hz"),
            Some(TriggerPreset::MachineGun) => tr(lang, "Modo: Recuo Automático · Freq: 10Hz · Força: 7/7", "Mode: Automatic Recoil · Freq: 10Hz · Force: 7/7"),
            Some(TriggerPreset::CompoundBow) => tr(lang, "Modo: Tensão Elástica Progressiva · Snap: 8/8", "Mode: Progressive Tension · Snap: 8/8"),
            Some(TriggerPreset::CustomStudio) => tr(lang, "Modo: Normal / Estúdio Personalizado", "Mode: Normal / Custom Studio"),
            None => tr(lang, "Modo: Efeito HID Personalizado Ativo", "Mode: Custom HID Effect Active"),
        };
        ui.painter().text(pos2(col.left(), info_y), Align2::LEFT_CENTER, mode_desc, FontId::new(11.0, bold()), p.faint);

        // Quick calibration button
        let btn_rect = Rect::from_min_size(pos2(col.left(), info_y + 16.0), vec2(120.0, 24.0));
        if ui.put(btn_rect, egui::Button::new(RichText::new(tr(lang, "CALIBRAR ZERO", "CALIBRATE ZERO")).size(10.0).family(bold())).fill(Color32::from_rgb(26, 30, 40))).clicked() {
            let mut cfg = config.clone();
            cfg.mode = protocol::TriggerMode::Calibrate;
            {
                let mut o = lock(&self.hub.output);
                match target {
                    ApplyTarget::Left => o.left = cfg.clone(),
                    ApplyTarget::Right => o.right = cfg.clone(),
                    ApplyTarget::Both => {
                        o.left = cfg.clone();
                        o.right = cfg.clone();
                    }
                }
            }
            self.commit();
        }
    }

    fn render_presets_section(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        state: &device::DeviceState,
        l_preset: Option<TriggerPreset>,
        r_preset: Option<TriggerPreset>,
        p: Palette,
        lang: Language,
    ) {
        let _ = state;

        let y0 = rect.top();
        ui.painter().text(
            pos2(rect.left(), y0 + 10.0),
            Align2::LEFT_CENTER,
            tr(lang, "SISTEMA DE PRESETS DE GATILHOS EM 1 CLIQUE", "1-CLICK ADAPTIVE TRIGGER PRESETS"),
            FontId::new(15.0, bold()),
            p.cyan,
        );
        ui.painter().text(
            pos2(rect.left() + 380.0, y0 + 10.0),
            Align2::LEFT_CENTER,
            tr(lang, "Curvas mecânicas instantâneas sem complicação · Ativação imediata", "Instant hardware response curves · Zero friction one-click apply"),
            FontId::proportional(11.5),
            p.faint,
        );

        let cards_y = y0 + 26.0;
        let card_h = 280.0;
        let gap = 12.0;
        let card_w = (rect.width() - 4.0 * gap) / 5.0;

        for (i, preset) in TriggerPreset::ALL.iter().copied().enumerate() {
            let card_rect = Rect::from_min_size(
                pos2(rect.left() + i as f32 * (card_w + gap), cards_y),
                vec2(card_w, card_h),
            );
            self.render_preset_card(ui, card_rect, preset, l_preset, r_preset, p, lang);
        }

        let strip_y = cards_y + card_h + 10.0;
        let strip_rect = Rect::from_min_size(pos2(rect.left(), strip_y), vec2(rect.width(), 36.0));
        self.render_hardware_strip(ui, strip_rect, p, lang);
    }

    fn render_preset_card(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        preset: TriggerPreset,
        l_preset: Option<TriggerPreset>,
        r_preset: Option<TriggerPreset>,
        p: Palette,
        _lang: Language,
    ) {
        let is_active_l = l_preset == Some(preset);
        let is_active_r = r_preset == Some(preset);
        let is_active = is_active_l || is_active_r;

        let (tag_color, tag_bg, icon, games) = match preset {
            TriggerPreset::HairTrigger => (
                p.cyan,
                Color32::from_rgba_unmultiplied(0, 229, 255, 25),
                "⚡",
                "Warzone · Apex · Valorant",
            ),
            TriggerPreset::AbsBraking => (
                p.purple,
                Color32::from_rgba_unmultiplied(138, 43, 226, 25),
                "🛑",
                "Forza · F1 · Assetto Corsa",
            ),
            TriggerPreset::MachineGun => (
                p.red,
                Color32::from_rgba_unmultiplied(255, 23, 68, 25),
                "💥",
                "Call of Duty · Battlefield",
            ),
            TriggerPreset::CompoundBow => (
                p.yellow,
                Color32::from_rgba_unmultiplied(255, 214, 0, 25),
                "🏹",
                "Horizon · Ghost · RPGs",
            ),
            TriggerPreset::CustomStudio => (
                p.green,
                Color32::from_rgba_unmultiplied(0, 230, 118, 25),
                "🎛️",
                "Personalizado · Tuning",
            ),
        };

        let bg_color = if is_active { Color32::from_rgb(22, 28, 38) } else { p.card };
        let border_stroke = if is_active {
            Stroke::new(1.8, tag_color)
        } else {
            Stroke::new(1.0, p.card_border)
        };
        ui.painter().rect(rect, CornerRadius::same(8), bg_color, border_stroke, egui::StrokeKind::Inside);

        let pill_rect = Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 10.0), vec2(rect.width() - 20.0, 18.0));
        ui.painter().rect_filled(pill_rect, CornerRadius::same(3), tag_bg);
        ui.painter().text(pill_rect.center(), Align2::CENTER_CENTER, preset.category(), FontId::new(9.5, bold()), tag_color);

        let title_text = format!("{icon} {}", preset.title());
        ui.painter().text(pos2(rect.left() + 10.0, rect.top() + 44.0), Align2::LEFT_CENTER, title_text, FontId::new(14.0, bold()), Color32::WHITE);

        ui.painter().text(pos2(rect.left() + 10.0, rect.top() + 62.0), Align2::LEFT_CENTER, games, FontId::proportional(10.0), p.faint);

        let desc_rect = Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 76.0), vec2(rect.width() - 20.0, 72.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(desc_rect).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.add(egui::Label::new(RichText::new(preset.description()).size(10.5).color(Color32::from_rgb(180, 186, 200))).wrap());
        });

        let status_y = rect.top() + 160.0;
        let (status_text, status_color) = if is_active_l && is_active_r {
            ("● ATIVO EM AMBOS (L2 + R2)", p.cyan)
        } else if is_active_l {
            ("● ATIVO NO GATILHO ESQ (L2)", tag_color)
        } else if is_active_r {
            ("● ATIVO NO GATILHO DIR (R2)", tag_color)
        } else {
            ("○ INATIVO", p.dim_text)
        };
        ui.painter().text(pos2(rect.left() + 10.0, status_y), Align2::LEFT_CENTER, status_text, FontId::new(10.0, bold()), status_color);

        let btn_y = rect.top() + 180.0;
        let btn_h = 28.0;
        let half_w = (rect.width() - 26.0) / 2.0;

        let mut apply_target = None;
        let l_btn_rect = Rect::from_min_size(pos2(rect.left() + 10.0, btn_y), vec2(half_w, btn_h));
        let r_btn_rect = Rect::from_min_size(pos2(l_btn_rect.right() + 6.0, btn_y), vec2(half_w, btn_h));

        if ui.put(l_btn_rect, egui::Button::new(RichText::new("ATIVAR L2").size(10.5).family(bold())).fill(Color32::from_rgb(28, 32, 44))).clicked() {
            apply_target = Some(ApplyTarget::Left);
        }
        if ui.put(r_btn_rect, egui::Button::new(RichText::new("ATIVAR R2").size(10.5).family(bold())).fill(Color32::from_rgb(28, 32, 44))).clicked() {
            apply_target = Some(ApplyTarget::Right);
        }

        let both_btn_rect = Rect::from_min_size(pos2(rect.left() + 10.0, btn_y + 34.0), vec2(rect.width() - 20.0, 34.0));
        let both_btn = egui::Button::new(RichText::new("ATIVAR EM AMBOS (L2 + R2)").size(11.0).family(bold()).color(Color32::WHITE))
            .fill(if is_active { Color32::from_rgb(0, 110, 150) } else { Color32::from_rgb(32, 38, 54) })
            .stroke(Stroke::new(1.0, tag_color));

        if ui.put(both_btn_rect, both_btn).clicked() {
            apply_target = Some(ApplyTarget::Both);
        }

        if let Some(target) = apply_target {
            self.apply_preset(preset, target);
        }
    }

    fn render_hardware_strip(&mut self, ui: &mut Ui, rect: Rect, p: Palette, lang: Language) {
        let painter = ui.painter();
        painter.rect(rect, CornerRadius::same(6), Color32::from_rgb(18, 20, 27), Stroke::new(1.0, p.card_border), egui::StrokeKind::Inside);

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.add_space(12.0);
            ui.label(RichText::new(tr(lang, "LED TOUCHPAD:", "TOUCHPAD LED:")).size(11.0).family(bold()).color(p.faint));

            let mut changed = false;
            if ui.add(egui::Button::new(RichText::new("CIANO").size(10.0).family(bold()).color(p.cyan)).fill(Color32::from_rgb(26, 32, 44))).clicked() {
                self.s.led_mode = LedMode::Custom;
                self.s.led_custom = [0, 229, 255];
                changed = true;
            }
            if ui.add(egui::Button::new(RichText::new("ROXO").size(10.0).family(bold()).color(p.purple)).fill(Color32::from_rgb(26, 32, 44))).clicked() {
                self.s.led_mode = LedMode::Custom;
                self.s.led_custom = [138, 43, 226];
                changed = true;
            }
            if ui.add(egui::Button::new(RichText::new("VERMELHO").size(10.0).family(bold()).color(p.red)).fill(Color32::from_rgb(26, 32, 44))).clicked() {
                self.s.led_mode = LedMode::Custom;
                self.s.led_custom = [255, 23, 68];
                changed = true;
            }
            if ui.add(egui::Button::new(RichText::new("ARCO-ÍRIS").size(10.0).family(bold()).color(p.yellow)).fill(Color32::from_rgb(26, 32, 44))).clicked() {
                self.s.led_mode = LedMode::Rainbow;
                changed = true;
            }
            if ui.add(egui::Button::new(RichText::new("SIRENE").size(10.0).family(bold()).color(Color32::WHITE)).fill(Color32::from_rgb(26, 32, 44))).clicked() {
                self.s.led_mode = LedMode::Police;
                changed = true;
            }

            ui.add_space(16.0);
            ui.label(RichText::new(tr(lang, "MICROFONE:", "MIC LED:")).size(11.0).family(bold()).color(p.faint));
            let mic_text = match self.s.mic_led {
                MicLed::On => "LIGADO",
                MicLed::Pulse => "PULSAR",
                MicLed::Off => "DESLIGADO",
            };
            if ui.add(egui::Button::new(RichText::new(mic_text).size(10.0).family(bold()).color(Color32::WHITE)).fill(Color32::from_rgb(26, 32, 44))).clicked() {
                self.s.mic_led = match self.s.mic_led {
                    MicLed::On => MicLed::Pulse,
                    MicLed::Pulse => MicLed::Off,
                    MicLed::Off => MicLed::On,
                };
                changed = true;
            }

            if changed {
                self.commit();
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(12.0);
                let shared_path = crate::platform::shared_dir();
                let info_label = format!("IPC: {} | UDP :6969", shared_path.display());
                ui.label(RichText::new(info_label).size(10.0).color(p.dim_text));
            });
        });
    }

    fn card_led(&mut self, ui: &mut Ui, rect: Rect, title: &str) {
        let mut changed = false;
        let lang = self.lang();
        let p = self.palette();
        let mut s = self.s.clone();
        self.card(ui, rect, title, |ui| {
            let bold13 = FontId::new(13.0, bold());
            let label = |ui: &Ui, y: f32, text: &str| label_at(ui, rect, 7.0, y, text, bold13.clone(), p.text);

            label(ui, 74.0, tr(lang, "LED do touchpad", "Touchpad LED"));
            let mode_text = match s.led_mode {
                LedMode::Static => tr(lang, "Cor fixa", "Static Color"),
                LedMode::Rainbow => tr(lang, "Arco-íris", "Rainbow"),
                LedMode::Custom => tr(lang, "Personalizada", "Custom"),
                LedMode::Police => tr(lang, "Polícia", "Police"),
            };
            combo_at(ui, place(rect, 160.0, 60.0, 80.0, 26.0), "led_mode", mode_text, 200.0, |ui| {
                for (m, text) in [
                    (LedMode::Static, tr(lang, "Cor fixa", "Static Color")),
                    (LedMode::Rainbow, tr(lang, "Arco-íris", "Rainbow")),
                    (LedMode::Custom, tr(lang, "Personalizada", "Custom")),
                    (LedMode::Police, tr(lang, "Polícia", "Police")),
                ] {
                    changed |= ui.selectable_value(&mut s.led_mode, m, text).changed();
                }
            });
            match s.led_mode {
                LedMode::Static => {
                    let color_rect = place(rect, 247.0, 60.0, 133.0, 26.0);
                    let (name, rgb) = LED_COLORS[s.led_color_index.min(LED_COLORS.len() - 1)];
                    combo_at(ui, color_rect, "led_color", &format!("     {name}"), 260.0, |ui| {
                        for (i, (text, rgb)) in LED_COLORS.iter().enumerate() {
                            let text = RichText::new(*text).color(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                            changed |= ui.selectable_value(&mut s.led_color_index, i, text).changed();
                        }
                    });
                    let swatch = Rect::from_center_size(pos2(color_rect.left() + 13.0, color_rect.center().y), vec2(12.0, 12.0));
                    ui.painter().rect_filled(swatch, 0.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                }
                LedMode::Custom => {
                    let row = place(rect, 247.0, 60.0, 133.0, 26.0);
                    ui.scope_builder(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (name, channel) in [("R", 0usize), ("G", 1), ("B", 2)] {
                            ui.label(RichText::new(name).size(11.0));
                            changed |= ui.add(egui::DragValue::new(&mut s.led_custom[channel]).range(0..=255)).changed();
                        }
                    });
                }
                LedMode::Police => {
                    // Mostra as duas cores da sirene no lugar da escolha de cor.
                    let row = place(rect, 247.0, 60.0, 133.0, 26.0);
                    let half = row.width() / 2.0;
                    for (i, rgb) in [[220u8, 30, 30], [30, 70, 230]].into_iter().enumerate() {
                        let cell = Rect::from_min_size(pos2(row.left() + half * i as f32, row.top()), vec2(half - 2.0, row.height()));
                        ui.painter().rect_filled(cell, 3.0, Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                    }
                    let text = tr(lang, "Sirene", "Siren");
                    ui.painter().text(row.center(), egui::Align2::CENTER_CENTER, text, FontId::new(12.0, bold()), Color32::WHITE);
                }
                LedMode::Rainbow => {}
            }

            label(ui, 110.0, tr(lang, "Brilho", "Brightness"));
            changed |= slider_at(ui, place(rect, 160.0, 100.0, 233.0, 20.0), &mut s.led_brightness, 0..=100);

            let speed_label = if s.led_mode == LedMode::Police {
                tr(lang, "Vel. sirene", "Siren Speed")
            } else {
                tr(lang, "Vel. arco-íris", "Rainbow Speed")
            };
            label(ui, 140.0, speed_label);
            for (x, v, text) in [
                (160.0, RainbowSpeed::Slow, tr(lang, "Lento", "Slow")),
                (220.0, RainbowSpeed::Medium, tr(lang, "Médio", "Medium")),
                (280.0, RainbowSpeed::Fast, tr(lang, "Rápido", "Fast")),
                (340.0, RainbowSpeed::Hyper, "Hyper"),
            ] {
                if seg_button(ui, place(rect, x, 124.0, 53.0, 26.0), s.rainbow_speed == v, text, p) {
                    s.rainbow_speed = v;
                    changed = true;
                }
            }
            card_line(ui, rect, 163.0, p.line);

            label(ui, 184.0, tr(lang, "LED do microfone", "Mic LED"));
            for (x, v, text) in [
                (160.0, MicLed::On, tr(lang, "LIGADO", "ON")),
                (243.0, MicLed::Pulse, tr(lang, "PULSAR", "PULSE")),
                (320.0, MicLed::Off, tr(lang, "DESLIGADO", "OFF")),
            ] {
                if seg_button(ui, place(rect, x, 170.0, 60.0, 28.0), s.mic_led == v, text, p) {
                    s.mic_led = v;
                    changed = true;
                }
            }
            card_line(ui, rect, 210.0, p.line);

            label(ui, 231.0, tr(lang, "LED de jogador", "Player LED"));
            let current = PLAYER_ITEMS.iter().find(|i| i.2 == s.player_led).map_or("", |i| tr(lang, i.0, i.1));
            combo_at(ui, place(rect, 160.0, 218.0, 106.0, 26.0), "player_led", current, 260.0, |ui| {
                for item in PLAYER_ITEMS {
                    changed |= ui.selectable_value(&mut s.player_led, item.2, tr(lang, item.0, item.1)).changed();
                }
            });
            if s.player_led == PlayerLed::Custom {
                for (led, x) in s.player_custom.iter_mut().zip([276.0f32, 303.0, 321.0, 340.0, 367.0]) {
                    if led_square(ui, place(rect, x, 224.0, 14.0, 14.0), *led, p) {
                        *led = !*led;
                        changed = true;
                    }
                }
            }
            if s.player_led == PlayerLed::BatteryLevel {
                let text = tr(lang, "Piscar carregando", "Flash while charging");
                if check_at(ui, place(rect, 276.0, 222.0, 118.0, 18.0), s.flash_while_charging, text, p) {
                    s.flash_while_charging = !s.flash_while_charging;
                    changed = true;
                }
            }

            label(ui, 271.0, tr(lang, "Brilho", "Brightness"));
            for (x, v, text) in [
                (160.0, PlayerBrightness::Low, tr(lang, "Baixo", "Low")),
                (243.0, PlayerBrightness::Medium, tr(lang, "Médio", "Medium")),
                (320.0, PlayerBrightness::High, tr(lang, "Alto", "High")),
            ] {
                if seg_button(ui, place(rect, x, 258.0, 60.0, 26.0), s.player_brightness == v, text, p) {
                    s.player_brightness = v;
                    changed = true;
                }
            }
        });
        if changed {
            self.s = s;
            self.commit();
        }
    }

    fn card_status(&mut self, ui: &mut Ui, rect: Rect, title: &str, state: &device::DeviceState) {
        let lang = self.lang();
        let p = self.palette();
        let mut changed = false;
        let mut connect = false;
        let mut disconnect = false;
        let mut emulation = self.s.emulation;
        let want = lock(&self.hub.live).want_connection;
        self.card(ui, rect, title, |ui| {
            let text = match state.status {
                Status::Connected => tr(lang, "Controle conectado", "Controller Connected"),
                Status::Searching => tr(lang, "Procurando o controle...", "Searching for Controller..."),
                Status::Connecting => tr(lang, "Conectando...", "Connecting..."),
                Status::Lost => tr(lang, "Conexão perdida, tentando reconectar...", "Connection lost, attempting to reconnect..."),
                Status::Failed => tr(lang, "Falha ao conectar, verifique a conexão!", "Failed to connect, please check the connection!"),
                Status::NotConnected => tr(lang, "Não conectado", "Not Connected"),
            };
            ui.painter().text(point(rect, 200.0, 92.0), Align2::CENTER_CENTER, text, FontId::proportional(24.0), p.text);

            label_at(ui, rect, 38.0, 167.0, tr(lang, "Emulação do controle:", "Controller Emulation:"), FontId::proportional(14.5), p.text);
            let name = |e: Emulation| match e {
                Emulation::Off => tr(lang, "Desligada", "Off"),
                Emulation::Xbox360 => "Xbox 360",
                Emulation::DualShock4 => "DualShock 4",
            };
            combo_at(ui, place(rect, 195.0, 154.0, 167.0, 26.0), "emulation", name(emulation), 200.0, |ui| {
                for e in [Emulation::Off, Emulation::Xbox360, Emulation::DualShock4] {
                    changed |= ui.selectable_value(&mut emulation, e, name(e)).changed();
                }
            });
            card_line(ui, rect, 190.0, p.line);

            let emulating = match emulation {
                Emulation::Off => tr(lang, "Sem emulação", "Not Emulating"),
                Emulation::Xbox360 => tr(lang, "Emulando Xbox 360", "Emulating Xbox 360"),
                Emulation::DualShock4 => tr(lang, "Emulando DualShock 4", "Emulating DualShock 4"),
            };
            let link = match state.connection {
                Some(Connection::Usb) => "USB",
                Some(Connection::Bluetooth) => "Bluetooth",
                None => tr(lang, "Nenhuma", "None"),
            };
            let line = format!("{emulating} — {}: {link}", tr(lang, "Conexão", "Connection Type"));
            ui.painter().text(point(rect, 200.0, 216.0), Align2::CENTER_CENTER, line, FontId::proportional(13.0), p.text);
            if let Some(error) = state.device_error.as_ref().or(state.emulation_error.as_ref()) {
                ui.put(place(rect, 20.0, 224.0, 360.0, 12.0), egui::Label::new(RichText::new(error).size(11.0).color(Color32::from_rgb(255, 170, 120))).truncate());
            }

            let button = place(rect, 66.0, 237.0, 267.0, 46.0);
            if state.status == Status::Connected {
                disconnect = button_at(ui, button, tr(lang, "Desconectar", "Disconnect"), 27.0);
            } else {
                ui.add_enabled_ui(!want, |ui| {
                    connect = button_at(ui, button, tr(lang, "Conectar controle", "Connect Controller"), 27.0);
                });
            }
        });
        if changed {
            self.s.emulation = emulation;
            self.commit();
        }
        if connect {
            lock(&self.hub.live).want_connection = true;
        }
        if disconnect {
            self.hub.send(Command::Disconnect);
        }
    }

    fn card_mode(&mut self, ui: &mut Ui, rect: Rect, title: &str) {
        let lang = self.lang();
        let p = self.palette();
        let mut item = self.mode_item;
        let mut draft = self.draft.clone();
        let mut intensity = self.vibrate_intensity;
        let mut seconds = self.vibrate_seconds;
        let (mut randomize_values, mut randomize_all) = (false, false);
        self.card(ui, rect, title, |ui| {
            let selected = tr(lang, MODE_ITEMS[item].0, MODE_ITEMS[item].1);
            combo_at(ui, place(rect, 60.0, 98.0, 280.0, 40.0), "mode", selected, 360.0, |ui| {
                for (i, entry) in MODE_ITEMS.iter().enumerate() {
                    ui.selectable_value(&mut item, i, tr(lang, entry.0, entry.1));
                }
            });
            card_line(ui, rect, 190.0, p.line);
            ui.scope_builder(egui::UiBuilder::new().max_rect(place(rect, 20.0, 196.0, 376.0, 98.0)), |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    match MODE_ITEMS[item].2 {
                        // No Gatilho normal o original mostra os mesmos controles e não usa os valores.
                        ModeItem::Vibration | ModeItem::Trigger(TriggerMode::Normal) => {
                            ui.add_space(8.0);
                            ui.scope(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                range_row(ui, tr(lang, "Intensidade", "Intensity"), &mut intensity, 1..=255, 99.0, 181.0);
                                range_row(
                                    ui,
                                    tr(lang, "Duração da vibração (s)", "Vibration Duration (Sec)"),
                                    &mut seconds,
                                    1..=10,
                                    198.0,
                                    220.0,
                                );
                            });
                        }
                        ModeItem::Trigger(mode) => mode_controls(ui, lang, mode, &mut draft, p),
                    }
                    // No original os botões de sortear ficam só no painel de valores personalizados.
                    if matches!(MODE_ITEMS[item].2, ModeItem::Trigger(TriggerMode::CustomTriggerValue)) {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            randomize_all = ui.button(tr(lang, "Sortear modo + valores", "Randomize Mode + Values")).clicked();
                            randomize_values = ui.button(tr(lang, "Sortear valores", "Randomize Values")).clicked();
                        });
                    }
                });
            });
        });
        if randomize_all {
            item = random_below(MODE_ITEMS.len() as u32 - 1) as usize;
        }
        if randomize_values || randomize_all {
            randomize_config(&mut draft);
            intensity = random_byte(1, 255);
        }
        self.mode_item = item;
        self.draft = draft;
        self.vibrate_intensity = intensity;
        self.vibrate_seconds = seconds;
    }

    fn card_text(&mut self, ui: &mut Ui, rect: Rect, title: &str, state: &device::DeviceState) {
        let lang = self.lang();
        let p = self.palette();
        let mut pick = false;
        let mut stop = false;
        let path = self.text_path.clone();
        self.card(ui, rect, title, |ui| {
            pick = button_at(ui, place(rect, 83.0, 51.0, 234.0, 30.0), tr(lang, "Selecionar arquivo de texto", "Select Text File Location"), 15.0);
            stop = button_at(ui, place(rect, 83.0, 100.0, 234.0, 31.0), tr(lang, "Parar de ler o arquivo", "Stop Reading Text File"), 15.0);
            card_line(ui, rect, 144.0, p.line);
            label_at(ui, rect, 20.0, 161.0, "Status:", FontId::new(13.0, bold()), p.text);
            label_at(ui, rect, 68.0, 161.0, text_status_label(lang, state.text_status), FontId::proportional(13.0), p.text);
            let location = tr(lang, "Arquivo:", "File Location:");
            label_at(ui, rect, 20.0, 191.0, location, FontId::new(13.0, bold()), p.text);
            let value = place(rect, if location.len() > 8 { 118.0 } else { 80.0 }, 182.0, 260.0, 18.0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(value).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                ui.add(egui::Label::new(RichText::new(path).size(13.0)).truncate());
            });
        });
        if pick {
            if let Some(file) = rfd::FileDialog::new().add_filter("txt", &["txt"]).pick_file() {
                self.text_path = file.display().to_string();
                self.start_text();
            }
        }
        if stop {
            self.stop_text();
        }
    }

    fn card_game(&mut self, ui: &mut Ui, rect: Rect, title: &str) {
        let lang = self.lang();
        let name = self.game_name.clone();
        let p = self.palette();
        let active = name.is_some();
        let (fill, title_color, soft) = if active { (p.card, p.title, p.text) } else { (p.card_dim, p.dim_text, p.dim_text) };
        self.card_filled(ui, rect, title, fill, title_color, |ui| {
            let headline = name.as_deref().unwrap_or(tr(lang, "Nenhum parâmetro encontrado", "No Parameters Found"));
            ui.painter().text(point(rect, 200.0, 69.0), Align2::CENTER_CENTER, headline, FontId::proportional(19.0), soft);
            ui.add_enabled_ui(false, |ui| {
                button_at(ui, place(rect, 83.0, 109.0, 234.0, 31.0), tr(lang, "Parar de ler o arquivo", "Stop Reading Text File"), 15.0);
            });
            card_line(ui, rect, 143.0, p.line);
            label_at(ui, rect, 20.0, 159.0, "Status:", FontId::new(13.0, bold()), soft);
            let status = if active { tr(lang, "Ativo", "Active") } else { tr(lang, "Inativo", "Not Active") };
            label_at(ui, rect, 68.0, 159.0, status, FontId::proportional(13.0), soft);
            label_at(ui, rect, 20.0, 189.0, tr(lang, "Arquivo:", "File Location:"), FontId::new(13.0, bold()), soft);
        });
    }

    fn card_apply(&mut self, ui: &mut Ui, rect: Rect, title: &str) {
        let lang = self.lang();
        let p = self.palette();
        let mut target = self.apply_target;
        let mut apply = false;
        self.card(ui, rect, title, |ui| {
            for (x, value, text) in [
                (19.0, ApplyTarget::Left, tr(lang, "Gatilho/motor esq.", "Left Trigger/Motor")),
                (142.0, ApplyTarget::Right, tr(lang, "Gatilho/motor dir.", "Right Trigger/Motor")),
                (269.0, ApplyTarget::Both, tr(lang, "Ambos", "Both Trigger/Motor")),
            ] {
                if check_at(ui, place(rect, x, 83.0, 122.0, 18.0), target == value, text, p) {
                    target = value;
                }
            }
            card_line(ui, rect, 144.0, p.line);
            apply = button_at(ui, place(rect, 66.0, 201.0, 267.0, 46.0), tr(lang, "Aplicar", "Apply"), 27.0);
        });
        self.apply_target = target;
        if apply {
            self.apply_mode();
        }
    }

    fn apply_mode(&mut self) {
        let (left, right) = (self.apply_target != ApplyTarget::Right, self.apply_target != ApplyTarget::Left);
        match MODE_ITEMS[self.mode_item].2 {
            ModeItem::Vibration => self.hub.send(Command::Vibrate {
                left,
                right,
                intensity: self.vibrate_intensity,
                seconds: self.vibrate_seconds,
            }),
            ModeItem::Trigger(mode) => {
                let mut cfg = self.draft.clone();
                cfg.mode = mode;
                {
                    let mut o = lock(&self.hub.output);
                    if left {
                        o.left = cfg.clone();
                    }
                    if right {
                        o.right = cfg.clone();
                    }
                }
                if left {
                    self.s.last_left = cfg.clone();
                }
                if right {
                    self.s.last_right = cfg;
                }
                self.commit();
            }
        }
    }

fn render_skin_bar(
    ui: &mut Ui,
    skin: &mut crate::settings::ControllerSkin,
    custom_body: &mut [u8; 3],
    custom_accent: &mut [u8; 3],
    custom_button: &mut [u8; 3],
    lang: Language,
    p: Palette,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(lang, "SKIN DO CONTROLE:", "CONTROLLER SKIN:")).size(11.0).family(bold()).color(p.cyan));
        ui.add_space(8.0);
        for s in crate::settings::ControllerSkin::ALL {
            let is_active = *skin == s;
            let dot = if s == crate::settings::ControllerSkin::Custom {
                *custom_body
            } else {
                s.preview_dot()
            };
            let swatch_color = Color32::from_rgb(dot[0], dot[1], dot[2]);

            // Círculos elegantes de 18px (raio 9.0) com área de clique confortável de 24x24
            let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
            let c = rect.center();

            // Círculo preenchido da cor da skin (18px de diâmetro)
            ui.painter().circle_filled(c, 9.0, swatch_color);

            // Borda de contraste
            let border_stroke = if is_active {
                Stroke::new(1.0, Color32::from_rgb(20, 22, 28))
            } else {
                Stroke::new(1.0, Color32::from_rgb(60, 65, 78))
            };
            ui.painter().circle_stroke(c, 9.0, border_stroke);

            // Anel de seleção ativo ao redor da skin escolhida ou anel sutil no hover
            if is_active {
                ui.painter().circle_stroke(c, 12.0, Stroke::new(2.0, p.cyan));
            } else if resp.hovered() {
                ui.painter().circle_stroke(c, 11.5, Stroke::new(1.2, Color32::from_rgb(140, 150, 175)));
            }

            if resp.clicked() {
                *skin = s;
                changed = true;
            }

            resp.on_hover_text(s.label(lang));
            ui.add_space(2.0);
        }
    });

    if *skin == crate::settings::ControllerSkin::Custom {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(lang, "Cores Personalizadas:", "Custom Tuning:")).size(11.0).family(bold()).color(p.purple));
            ui.add_space(4.0);
            ui.label(RichText::new(tr(lang, "Carcaça:", "Body:")).size(10.0).color(p.faint));
            changed |= ui.color_edit_button_srgb(custom_body).changed();
            ui.add_space(8.0);
            ui.label(RichText::new(tr(lang, "Queixo/Centro:", "Chin:")).size(10.0).color(p.faint));
            changed |= ui.color_edit_button_srgb(custom_accent).changed();
            ui.add_space(8.0);
            ui.label(RichText::new(tr(lang, "Botões:", "Buttons:")).size(10.0).color(p.faint));
            changed |= ui.color_edit_button_srgb(custom_button).changed();
        });
    }
    ui.add_space(4.0);
    changed
}

    fn controller_page(&mut self, ui: &mut Ui, area: Rect, state: &device::DeviceState) {
        let lang = self.lang();
        let p = self.palette();
        let mut tab = self.controller_tab;
        let mut overlay = self.overlay_open;
        let mut pos = self.s.overlay_pos;
        let mut changed = false;
        let mut xbox = self.s.use_xbox_labels;
        let mut skin = self.s.skin;
        let mut custom_body = self.s.custom_skin_body;
        let mut custom_accent = self.s.custom_skin_accent;
        let mut custom_button = self.s.custom_skin_button;
        let mut left_deadzone = self.s.left_stick_deadzone;
        let mut right_deadzone = self.s.right_stick_deadzone;
        let led_rgb = self.led_color();
        let led_color = Color32::from_rgb(led_rgb[0], led_rgb[1], led_rgb[2]);
        let input = state.input;
        let mut offsets = self.s.overlay_offset;
        self.card(ui, area, "", |ui| {
            ui.horizontal(|ui| {
                for (t, label) in [
                    (ControllerTab::Input, tr(lang, "Entradas", "Input")),
                    (ControllerTab::Overlay, "Overlay"),
                    (ControllerTab::Details, tr(lang, "Detalhes", "Detailed Info")),
                ] {
                    if ui.selectable_label(tab == t, label).clicked() {
                        tab = t;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    changed |= ui.checkbox(&mut xbox, tr(lang, "Usar nomes Xbox", "Use Xbox Labels")).changed();
                });
            });
            ui.separator();
            match tab {
                ControllerTab::Input => {
                    let active_family = self.s.player_controllers[self.s.selected_player.min(3)];
                    // Tag de identificação no topo do palco modular
                    let badge_text = format!("🎮 {} · {}", active_family.badge_title(), active_family.name());
                    let (badge_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
                    ui.painter().rect_filled(badge_rect, CornerRadius::same(4), Color32::from_rgba_unmultiplied(0, 180, 255, 20));
                    ui.painter().rect_stroke(badge_rect, CornerRadius::same(4), Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 229, 255, 90)), egui::StrokeKind::Inside);
                    ui.painter().text(badge_rect.center(), Align2::CENTER_CENTER, badge_text, FontId::new(11.0, bold()), p.cyan);
                    ui.add_space(4.0);

                    changed |= Self::render_skin_bar(ui, &mut skin, &mut custom_body, &mut custom_accent, &mut custom_button, lang, p);
                    let skin_colors = skin.colors(custom_body, custom_accent, custom_button);
                    draw_controller(ui, &input, xbox, p, lang, skin_colors, led_color, left_deadzone, right_deadzone, active_family);

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr(lang, "ZONA MORTA (ANTI-DRIFT)", "DEADZONE (ANTI-DRIFT)")).family(bold()).size(12.0).color(p.cyan));
                        ui.add_space(14.0);
                        ui.label(RichText::new("L3:").family(bold()).color(p.text));
                        changed |= ui.add(egui::Slider::new(&mut left_deadzone, 0..=30).suffix("%")).changed();
                        ui.add_space(16.0);
                        ui.label(RichText::new("R3:").family(bold()).color(p.text));
                        changed |= ui.add(egui::Slider::new(&mut right_deadzone, 0..=30).suffix("%")).changed();
                    });

                    // Barra de Recursos do Modelo (Feature Badges Bar)
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let render_badge = |ui: &mut Ui, label: &str, status: &str, color: Color32| {
                            let text = format!("{label} [{status}]");
                            let galley = ui.painter().layout_no_wrap(text, FontId::new(10.0, bold()), color);
                            let (r, _) = ui.allocate_exact_size(vec2(galley.size().x + 14.0, 20.0), Sense::hover());
                            ui.painter().rect_filled(r, CornerRadius::same(3), Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 25));
                            ui.painter().rect_stroke(r, CornerRadius::same(3), Stroke::new(1.0, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 90)), egui::StrokeKind::Inside);
                            ui.painter().galley(pos2(r.center().x - galley.size().x * 0.5, r.center().y - galley.size().y * 0.5), galley, color);
                        };

                        render_badge(ui, "GATILHOS HÁPTICOS", "ATIVO", p.cyan);
                        render_badge(ui, "TOUCHPAD MULTITOQUE", "ATIVO", p.cyan);
                        render_badge(ui, "GIROSCÓPIO 6-EIXOS", "STANDBY", p.yellow);
                        let (emu_label, emu_status) = match self.s.emulation {
                            Emulation::Xbox360 => ("EMULAÇÃO XINPUT XBOX 360", "RODANDO"),
                            Emulation::DualShock4 => ("EMULAÇÃO DUALSHOCK 4", "RODANDO"),
                            Emulation::Off => ("EMULAÇÃO XINPUT", "DESATIVADA"),
                        };
                        render_badge(ui, emu_label, emu_status, p.green);
                    });
                }
                ControllerTab::Details => details_table(ui, &input, state, lang),
                ControllerTab::Overlay => {
                    ui.label(tr(lang, "Mostra as entradas do controle em uma janela sempre visível.", "Shows the controller inputs in an always-on-top window."));
                    ui.add_space(6.0);
                    let label = if overlay { tr(lang, "Ocultar overlay", "Hide Overlay") } else { tr(lang, "Mostrar overlay", "Show Overlay") };
                    if ui.button(label).clicked() {
                        overlay = !overlay;
                    }
                    ui.add_space(8.0);
                    ui.strong(tr(lang, "Posição", "Position"));
                    egui::Grid::new("overlay_pos").show(ui, |ui| {
                        for row in [
                            [OverlayPos::TopLeft, OverlayPos::TopCenter, OverlayPos::TopRight],
                            [OverlayPos::LeftCenter, OverlayPos::Center, OverlayPos::RightCenter],
                            [OverlayPos::BottomLeft, OverlayPos::BottomCenter, OverlayPos::BottomRight],
                        ] {
                            for item in row {
                                if ui.selectable_label(pos == item, overlay_name(lang, item)).clicked() {
                                    pos = item;
                                    changed = true;
                                }
                            }
                            ui.end_row();
                        }
                    });
                    ui.add_space(8.0);
                    ui.strong(tr(lang, "Deslocamento", "Offset"));
                    for (i, label) in [
                        tr(lang, "Esquerda", "Left"),
                        tr(lang, "Direita", "Right"),
                        tr(lang, "Cima", "Up"),
                        tr(lang, "Baixo", "Down"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui.horizontal(|ui| {
                            row_label(ui, label, 90.0);
                            changed |= ui.add(egui::Slider::new(&mut offsets[i], 0..=500)).changed();
                        });
                    }
                }
            }
        });
        self.controller_tab = tab;
        self.overlay_open = overlay;
        if changed {
            self.s.overlay_pos = pos;
            self.s.overlay_offset = offsets;
            self.s.use_xbox_labels = xbox;
            self.s.skin = skin;
            self.s.custom_skin_body = custom_body;
            self.s.custom_skin_accent = custom_accent;
            self.s.custom_skin_button = custom_button;
            self.s.left_stick_deadzone = left_deadzone;
            self.s.right_stick_deadzone = right_deadzone;
            self.commit();
        }
    }

    fn show_overlay(&mut self, ctx: &egui::Context, state: &device::DeviceState) {
        let lang = self.lang();
        let p = self.palette();
        let input = state.input;
        let size = vec2(300.0, 180.0);
        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
        let [left, right, up, down] = self.s.overlay_offset.map(|v| v as f32);
        let margin = 20.0;
        let x_left = margin + left - right;
        let x_center = (monitor.x - size.x) / 2.0 + left - right;
        let x_right = monitor.x - size.x - margin + left - right;
        let y_top = margin + down - up;
        let y_center = (monitor.y - size.y) / 2.0 + down - up;
        let y_bottom = monitor.y - size.y - margin + down - up;
        let position = match self.s.overlay_pos {
            OverlayPos::TopLeft => pos2(x_left, y_top),
            OverlayPos::TopCenter => pos2(x_center, y_top),
            OverlayPos::TopRight => pos2(x_right, y_top),
            OverlayPos::LeftCenter => pos2(x_left, y_center),
            OverlayPos::Center => pos2(x_center, y_center),
            OverlayPos::RightCenter => pos2(x_right, y_center),
            OverlayPos::BottomLeft => pos2(x_left, y_bottom),
            OverlayPos::BottomCenter => pos2(x_center, y_bottom),
            OverlayPos::BottomRight => pos2(x_right, y_bottom),
        };
        let builder = egui::ViewportBuilder::default()
            .with_title("SenseDeck Overlay")
            .with_inner_size(size)
            .with_position(position)
            .with_decorations(false)
            .with_always_on_top()
            .with_resizable(false);
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("overlay"), builder, |ui, _| {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::from_rgb(16, 18, 24)))
                .show(ui, |ui| {
                    let skin_colors = self.s.skin.colors(self.s.custom_skin_body, self.s.custom_skin_accent, self.s.custom_skin_button);
                    let led_rgb = self.led_color();
                    let led_color = Color32::from_rgb(led_rgb[0], led_rgb[1], led_rgb[2]);
                    let active_family = self.s.player_controllers[self.s.selected_player.min(3)];
                    draw_controller(ui, &input, false, p, lang, skin_colors, led_color, self.s.left_stick_deadzone, self.s.right_stick_deadzone, active_family);
                });
        });
    }

    fn games_page(&mut self, ui: &mut Ui, area: Rect) {
        let lang = self.lang();
        let p = self.palette();
        let mut games = std::mem::take(&mut self.games);
        let mut search = std::mem::take(&mut self.game_search);
        let mut new_game = std::mem::take(&mut self.new_game);
        let mut selected = self.selected_game;
        let mut save = false;
        let mut remove = None;
        let active_name = self.active_game_profile.clone();

        self.card(ui, area, tr(lang, "AUTO-PROFILE SWITCHER (JOGOS)", "AUTO-PROFILE SWITCHER (GAMES)"), |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut search).hint_text(tr(lang, "Buscar jogos por nome ou executável (.exe)", "Search Games by Name or .exe")).desired_width((ui.available_width() - 410.0).max(180.0)));
                if ui.button(RichText::new(tr(lang, "🎮 Importar Jogos Instalados na Steam", "🎮 Import Installed Steam Games")).family(bold()).color(p.cyan)).on_hover_text(tr(lang, "Escaneia e importa automaticamente todos os jogos instalados nas bibliotecas da Steam", "Scans and imports all games installed across Steam libraries")).clicked() {
                    let steam_games = platform::find_steam_installed_games();
                    for sg in steam_games {
                        if !games.iter().any(|g| g.exe_name.eq_ignore_ascii_case(&sg.exe_name)) {
                            games.push(sg);
                            save = true;
                        }
                    }
                }
                if let Some(ref act) = active_name {
                    let (badge_rect, _) = ui.allocate_exact_size(vec2(150.0, 22.0), Sense::hover());
                    ui.painter().rect_filled(badge_rect, CornerRadius::same(4), Color32::from_rgba_unmultiplied(0, 229, 255, 35));
                    ui.painter().rect_stroke(badge_rect, CornerRadius::same(4), Stroke::new(1.0, p.cyan), egui::StrokeKind::Inside);
                    ui.painter().text(badge_rect.center(), Align2::CENTER_CENTER, format!("⚡ ATIVO: {act}"), FontId::new(10.0, bold()), p.cyan);
                }
            });
            ui.add_space(8.0);
            let term = search.to_lowercase();
            let list: Vec<usize> = games
                .iter()
                .enumerate()
                .filter(|(_, g)| term.is_empty() || g.name.to_lowercase().contains(&term) || g.exe_name.to_lowercase().contains(&term))
                .map(|(i, _)| i)
                .collect();
            ui.columns(2, |cols| {
                egui::ScrollArea::vertical().id_salt("games_list").show(&mut cols[0], |ui| {
                    if list.is_empty() {
                        ui.add_space(30.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(tr(lang, "Nenhum jogo cadastrado", "No Games Configured")).size(16.0).color(p.text));
                            ui.label(RichText::new(tr(lang, "Adicione seus jogos ao lado para troca automática.", "Add games on the right for auto-profile switching.")).color(p.faint));
                        });
                    }
                    for i in &list {
                        let g = &games[*i];
                        let is_running = active_name.as_deref() == Some(&g.name);
                        let is_selected = selected == Some(*i);
                        ui.horizontal(|ui| {
                            let label_text = format!("🎮 {}", g.name);
                            if ui.selectable_label(is_selected, label_text).clicked() {
                                selected = Some(*i);
                            }
                            if is_running {
                                let (badge, _) = ui.allocate_exact_size(vec2(105.0, 18.0), Sense::hover());
                                ui.painter().rect_filled(badge, CornerRadius::same(3), Color32::from_rgba_unmultiplied(0, 229, 255, 40));
                                ui.painter().rect_stroke(badge, CornerRadius::same(3), Stroke::new(1.0, p.cyan), egui::StrokeKind::Inside);
                                ui.painter().text(badge.center(), Align2::CENTER_CENTER, "⚡ EM EXECUÇÃO", FontId::new(9.5, bold()), p.cyan);
                            }
                        });
                    }
                });

                let ui = &mut cols[1];
                if let Some(i) = selected {
                    if let Some(game) = games.get_mut(i) {
                        let is_running = active_name.as_deref() == Some(&game.name);
                        ui.horizontal(|ui| {
                            ui.heading(&game.name);
                            if is_running {
                                ui.label(RichText::new("⚡ EM EXECUÇÃO").color(p.cyan).family(bold()));
                            }
                        });
                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            row_label(ui, tr(lang, "Executável:", "Executable:"), 80.0);
                            save |= ui.text_edit_singleline(&mut game.exe_name).changed();
                            if ui.button(tr(lang, "📂 Alterar", "📂 Change")).clicked() {
                                if let Some(path) = rfd::FileDialog::new().add_filter("Executável (*.exe)", &["exe"]).pick_file() {
                                    game.exe_path = path.display().to_string();
                                    game.exe_name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                                    save = true;
                                }
                            }
                        });

                        ui.add_space(4.0);
                        ui.strong(tr(lang, "Preset de Gatilho ao Iniciar:", "Trigger Preset on Launch:"));
                        ui.horizontal_wrapped(|ui| {
                            for preset in TriggerPreset::ALL {
                                if ui.selectable_label(game.preset == preset, preset.title()).clicked() {
                                    game.preset = preset;
                                    save = true;
                                }
                            }
                        });

                        ui.add_space(4.0);
                        ui.strong(tr(lang, "Emulação:", "Emulation:"));
                        ui.horizontal(|ui| {
                            for (emu, label) in [
                                (Emulation::Xbox360, "Xbox 360"),
                                (Emulation::DualShock4, "DualShock 4"),
                                (Emulation::Off, tr(lang, "Desativado", "Off")),
                            ] {
                                if ui.selectable_label(game.emulation == emu, label).clicked() {
                                    game.emulation = emu;
                                    save = true;
                                }
                            }
                        });

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            row_label(ui, tr(lang, "Cor do LED:", "LED Color:"), 80.0);
                            save |= ui.color_edit_button_srgb(&mut game.led_color).changed();
                        });

                        ui.add_space(6.0);
                        if ui.button(tr(lang, "🗑 Excluir Jogo", "🗑 Delete Game")).clicked() {
                            remove = selected;
                        }
                        ui.separator();
                    }
                }

                ui.add_space(6.0);
                ui.heading(tr(lang, "Adicionar Novo Jogo", "Add New Game"));
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, "📂 Procurar Arquivo .exe...", "📂 Browse .exe file...")).clicked() {
                        if let Some(path) = rfd::FileDialog::new().add_filter("Executável (*.exe)", &["exe"]).pick_file() {
                            new_game.exe_path = path.display().to_string();
                            new_game.exe_name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
                            if new_game.name.trim().is_empty() {
                                new_game.name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
                            }
                        }
                    }
                });

                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Nome:", "Name:"), 80.0);
                    ui.text_edit_singleline(&mut new_game.name);
                });
                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Executável:", "Executable:"), 80.0);
                    ui.text_edit_singleline(&mut new_game.exe_name);
                });

                ui.strong(tr(lang, "Preset de Gatilho:", "Trigger Preset:"));
                ui.horizontal_wrapped(|ui| {
                    for preset in TriggerPreset::ALL {
                        if ui.selectable_label(new_game.preset == preset, preset.title()).clicked() {
                            new_game.preset = preset;
                        }
                    }
                });

                ui.strong(tr(lang, "Emulação:", "Emulation:"));
                ui.horizontal(|ui| {
                    for (emu, label) in [
                        (Emulation::Xbox360, "Xbox 360"),
                        (Emulation::DualShock4, "DualShock 4"),
                        (Emulation::Off, tr(lang, "Desativado", "Off")),
                    ] {
                        if ui.selectable_label(new_game.emulation == emu, label).clicked() {
                            new_game.emulation = emu;
                        }
                    }
                });

                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Cor do LED:", "LED Color:"), 80.0);
                    ui.color_edit_button_srgb(&mut new_game.led_color);
                });

                ui.add_space(4.0);
                let can_add = !new_game.name.trim().is_empty() && !new_game.exe_name.trim().is_empty();
                if ui.add_enabled(can_add, egui::Button::new(tr(lang, "➕ Salvar Jogo no SenseDeck", "➕ Save Game to SenseDeck"))).clicked() {
                    games.push(std::mem::take(&mut new_game));
                    save = true;
                }
            });
        });
        if let Some(i) = remove {
            games.remove(i);
            selected = None;
            save = true;
        }
        if save && self.screenshot.is_none() {
            settings::save_games(&games);
            self.s.game_profiles = games.clone();
            settings::save_settings(&self.s);
        }
        self.games = games;
        self.game_search = search;
        self.new_game = new_game;
        self.selected_game = selected;
    }

    fn sense2key_page(&mut self, ui: &mut Ui, area: Rect) {
        let lang = self.lang();
        let p = self.palette();
        let left_w = 300.0;
        let left = Rect::from_min_size(area.min, vec2(left_w, area.height()));
        let right = Rect::from_min_max(pos2(area.left() + left_w + 18.0, area.top()), area.max);
        let mut profiles = std::mem::take(&mut self.profiles);
        let mut selected = self.selected_profile;
        let mut new_name = std::mem::take(&mut self.new_profile_name);
        let mut status = std::mem::take(&mut self.profile_status);
        let mut delay_text = std::mem::take(&mut self.delay_text);
        let mut editing = self.editing_keys;
        let active_name = lock(&self.hub.live).profile.as_ref().map(|p| p.ProfileName.clone());
        let mut set_active: Option<Option<Profile>> = None;
        let mut save = false;

        self.card(ui, left, tr(lang, "PERFIS", "PROFILES"), |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut new_name).hint_text(tr(lang, "Nome do perfil", "Enter Profile Name")).desired_width(150.0));
                if ui.button(tr(lang, "Criar", "Create Profile")).clicked() {
                    let name = new_name.trim().to_string();
                    if name.is_empty() {
                        status = tr(lang, "O nome não pode ficar vazio", "Profile Name cannot be empty").into();
                    } else if profiles.iter().any(|x| x.ProfileName == name) {
                        status = tr(lang, "Esse perfil já existe", "Profile already exists").into();
                    } else {
                        profiles.push(Profile { ProfileName: name, ..Profile::default() });
                        selected = Some(profiles.len() - 1);
                        new_name.clear();
                        status = tr(lang, "Perfil criado", "Profile Created").into();
                        save = true;
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "Importar", "Import Profile")).clicked() {
                    if let Some(path) = rfd::FileDialog::new().add_filter("json", &["json"]).pick_file() {
                        if let Some(list) = import_profiles(&path) {
                            for profile in list {
                                if !profiles.iter().any(|x| x.ProfileName == profile.ProfileName) {
                                    profiles.push(profile);
                                }
                            }
                            save = true;
                        }
                    }
                }
                if ui.add_enabled(selected.is_some(), egui::Button::new(tr(lang, "Exportar", "Export Profile"))).clicked() {
                    if let (Some(i), Some(path)) = (selected, rfd::FileDialog::new().set_file_name("perfil.json").save_file()) {
                        if let Ok(text) = serde_json::to_string_pretty(&profiles[i]) {
                            let _ = std::fs::write(path, text);
                        }
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().id_salt("profiles").show(ui, |ui| {
                if profiles.is_empty() {
                    ui.label(RichText::new(tr(lang, "Nenhum perfil adicionado", "No Profiles Added")).color(p.faint));
                }
                for (i, profile) in profiles.iter().enumerate() {
                    if ui.selectable_label(selected == Some(i), &profile.ProfileName).clicked() {
                        selected = Some(i);
                        editing = false;
                        delay_text = profile.DelayNumber.to_string();
                    }
                }
            });
        });

        self.card(ui, right, tr(lang, "Detalhes", "Details"), |ui| {
            let Some(index) = selected.filter(|i| *i < profiles.len()) else {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.0);
                    ui.label(RichText::new(tr(lang, "Comece criando um novo perfil", "Get started by creating a new Profile")).size(18.0));
                });
                return;
            };
            let running = active_name.as_deref() == Some(profiles[index].ProfileName.as_str());
            if !editing {
                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Nome", "Profile Name"), 120.0);
                    if ui.text_edit_singleline(&mut profiles[index].ProfileName).changed() {
                        save = true;
                    }
                });
                ui.horizontal(|ui| {
                    row_label(ui, tr(lang, "Atraso (ms)", "Delay (Milliseconds)"), 120.0);
                    ui.add(egui::TextEdit::singleline(&mut delay_text).desired_width(80.0));
                    if ui.button(tr(lang, "Atualizar", "Update Delay")).clicked() {
                        match delay_text.trim().parse::<i32>() {
                            Ok(v) if v >= 0 => {
                                profiles[index].DelayNumber = v;
                                status = tr(lang, "Atraso atualizado", "Delay Updated").into();
                                save = true;
                            }
                            Ok(_) => status = tr(lang, "O atraso não pode ser negativo", "Delay cannot be negative").into(),
                            Err(_) => status = tr(lang, "O atraso não pode ficar vazio", "Delay cannot be empty").into(),
                        }
                    }
                });
                ui.add_space(8.0);
                let mut delete = false;
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, "Editar configuração", "Edit Configuration")).clicked() {
                        editing = true;
                    }
                    if running {
                        if ui.button(tr(lang, "Parar", "Stop")).clicked() {
                            set_active = Some(None);
                        }
                    } else if ui.button(tr(lang, "Iniciar", "Start")).clicked() {
                        set_active = Some(Some(profiles[index].clone()));
                    }
                    delete = ui.button(tr(lang, "Excluir", "Delete")).clicked();
                });
                ui.add_space(8.0);
                let label = if running { tr(lang, "Status: perfil ativo", "Status: Profile Active") } else { tr(lang, "Status: perfil inativo", "Status: Profile NOT Active") };
                ui.label(label);
                ui.label(RichText::new(status.clone()).color(p.faint));
                if delete {
                    profiles.remove(index);
                    selected = None;
                    save = true;
                }
            } else {
                ui.label(tr(lang, "Escolha a tecla de cada botão do controle.", "Select the key for each controller button."));
                egui::ScrollArea::vertical().id_salt("keys").max_height(ui.available_height() - 40.0).show(ui, |ui| {
                    egui::Grid::new("keymap").num_columns(4).spacing([24.0, 6.0]).show(ui, |ui| {
                        let map = profiles[index].keys_mut();
                        let mut column = 0;
                        for (button, value) in map.entries_mut() {
                            ui.label(button);
                            egui::ComboBox::from_id_salt(button).selected_text(value.clone()).width(110.0).show_ui(ui, |ui| {
                                for key in platform::KEYS {
                                    if ui.selectable_value(value, key.0.to_string(), key.0).changed() {
                                        save = true;
                                    }
                                }
                            });
                            column += 1;
                            if column % 2 == 0 {
                                ui.end_row();
                            }
                        }
                    });
                });
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, "Salvar configuração", "Save Configuration")).clicked() {
                        editing = false;
                        save = true;
                    }
                    if ui.button(tr(lang, "Cancelar", "Cancel")).clicked() {
                        editing = false;
                    }
                });
            }
        });

        if let Some(active) = set_active {
            lock(&self.hub.live).profile = active;
        }
        if save && self.screenshot.is_none() {
            settings::save_profiles(&profiles);
        }
        self.profiles = profiles;
        self.selected_profile = selected;
        self.new_profile_name = new_name;
        self.profile_status = status;
        self.delay_text = delay_text;
        self.editing_keys = editing;
    }

    fn settings_page(&mut self, ui: &mut Ui, area: Rect, state: &device::DeviceState) {
        let lang = self.lang();
        let mut tab = self.settings_tab;
        let mut changed = false;
        let mut udp_changed = false;
        let mut autostart_changed = false;
        let mut preview = false;
        let mut reset = false;
        let mut pick_image = false;
        let autostart_error = self.autostart_error.clone();
        let udp_error = self.udp_error.clone();
        let hide_error = state.hide_error.clone();
        let mut reset_confirm = self.reset_confirm;
        let mut s = self.s.clone();
        let p = self.palette();
        self.card(ui, area, "", |ui| {
            ui.horizontal(|ui| {
                for (t, label) in [
                    (SettingsTab::App, tr(lang, "APLICATIVO", "APP")),
                    (SettingsTab::Controller, tr(lang, "CONTROLE", "Controller")),
                    (SettingsTab::Background, tr(lang, "FUNDO", "Background")),
                ] {
                    if ui.selectable_label(tab == t, RichText::new(label).strong()).clicked() {
                        tab = t;
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match tab {
                SettingsTab::App => {
                    ui.horizontal(|ui| {
                        row_label(ui, tr(lang, "Idioma", "Language"), 220.0);
                        egui::ComboBox::from_id_salt("language")
                            .selected_text(if s.language == Language::PtBr { "Português (Brasil)" } else { "English (United States)" })
                            .show_ui(ui, |ui| {
                                changed |= ui.selectable_value(&mut s.language, Language::PtBr, "Português (Brasil)").changed();
                                changed |= ui.selectable_value(&mut s.language, Language::EnUs, "English (United States)").changed();
                            });
                    });
                    changed |= ui.checkbox(&mut s.dark_mode, tr(lang, "Modo escuro", "Dark Mode")).changed();
                    changed |= ui.checkbox(&mut s.minimize_to_tray, tr(lang, "Manter na bandeja ao minimizar", "Keep App in tray when minimized")).changed();
                    let c1 = ui.checkbox(&mut s.start_with_system, tr(lang, "Abrir junto com o sistema", "Launch with the system")).changed();
                    let c2 = ui.add_enabled(s.start_with_system, egui::Checkbox::new(&mut s.start_minimized, tr(lang, "Abrir minimizado", "Launch Minimized"))).changed();
                    if c1 || c2 {
                        changed = true;
                        autostart_changed = true;
                    }
                    if let Some(e) = &autostart_error {
                        ui.label(RichText::new(e).color(Color32::from_rgb(230, 120, 90)));
                    }
                    ui.separator();
                    changed |= ui.checkbox(&mut s.border_color, tr(lang, "Cor da borda", "Border Color")).changed();
                    if s.border_color {
                        for (i, label) in [
                            tr(lang, "Vermelho", "Red"),
                            tr(lang, "Verde", "Green"),
                            tr(lang, "Azul", "Blue"),
                            tr(lang, "Alfa (transparência)", "Alpha (Transparency)"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            changed |= slider_row(ui, label, &mut s.border_rgba[i], 0..=255);
                        }
                    }
                    ui.separator();
                    if ui.button(tr(lang, "Restaurar configurações", "Reset App Settings")).clicked() {
                        reset_confirm = true;
                    }
                    if reset_confirm {
                        ui.label(tr(lang, "Tem certeza que deseja voltar às configurações padrão?", "Are you sure you want to reset back to default settings?"));
                        ui.horizontal(|ui| {
                            if ui.button(tr(lang, "Restaurar", "Reset")).clicked() {
                                reset = true;
                                reset_confirm = false;
                            }
                            if ui.button(tr(lang, "Cancelar", "Cancel")).clicked() {
                                reset_confirm = false;
                            }
                        });
                    }
                }
                SettingsTab::Controller => controller_settings(ui, lang, &mut s, &mut changed, &mut udp_changed, &mut preview, &udp_error, &hide_error),
                SettingsTab::Background => {
                    ui.strong(tr(lang, "Fundos", "Background"));
                    egui::Grid::new("backgrounds").spacing([10.0, 10.0]).show(ui, |ui| {
                        for (i, (top, bottom)) in BACKGROUNDS.iter().enumerate() {
                            let (rect, response) = ui.allocate_exact_size(vec2(150.0, 80.0), Sense::click());
                            let mut mesh = egui::Mesh::default();
                            let to = |c: [u8; 3]| Color32::from_rgb(c[0], c[1], c[2]);
                            mesh.colored_vertex(rect.left_top(), to(*top));
                            mesh.colored_vertex(rect.right_top(), to(*top));
                            mesh.colored_vertex(rect.right_bottom(), to(*bottom));
                            mesh.colored_vertex(rect.left_bottom(), to(*bottom));
                            mesh.add_triangle(0, 1, 2);
                            mesh.add_triangle(0, 2, 3);
                            ui.painter().add(egui::Shape::mesh(mesh));
                            if s.background as usize == i && !s.custom_background {
                                ui.painter().rect_stroke(rect, 4.0, Stroke::new(2.5, p.accent), egui::StrokeKind::Inside);
                                ui.painter().text(rect.center(), Align2::CENTER_CENTER, tr(lang, "Selecionado", "Selected"), FontId::proportional(14.0), Color32::WHITE);
                            }
                            if response.clicked() {
                                s.background = i as u8;
                                s.custom_background = false;
                                changed = true;
                            }
                            if i % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });
                    ui.separator();
                    changed |= ui.checkbox(&mut s.custom_background, tr(lang, "Imagem de fundo personalizada", "Custom Background Image")).changed();
                    ui.add_enabled_ui(s.custom_background, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button(tr(lang, "Selecionar imagem", "Select Image")).clicked() {
                                pick_image = true;
                            }
                            ui.add(egui::Label::new(&s.custom_background_path).truncate());
                        });
                        changed |= slider_row(ui, tr(lang, "Desfoque", "Blur"), &mut s.custom_background_blur, 0..=50);
                        ui.horizontal(|ui| {
                            row_label(ui, tr(lang, "Esticar", "Stretch"), 118.0);
                            let name = |v: Stretch| match v {
                                Stretch::None => tr(lang, "Nenhum", "None"),
                                Stretch::Fill => tr(lang, "Preencher", "Fill"),
                                Stretch::Uniform => tr(lang, "Uniforme", "Uniform"),
                                Stretch::UniformToFill => tr(lang, "Uniforme até preencher", "Uniform to Fill"),
                            };
                            egui::ComboBox::from_id_salt("stretch").selected_text(name(s.custom_background_stretch)).show_ui(ui, |ui| {
                                for v in [Stretch::None, Stretch::Fill, Stretch::Uniform, Stretch::UniformToFill] {
                                    changed |= ui.selectable_value(&mut s.custom_background_stretch, v, name(v)).changed();
                                }
                            });
                        });
                    });
                }
            });
        });
        self.settings_tab = tab;
        self.reset_confirm = reset_confirm;
        if changed {
            self.s = s;
        }
        if pick_image {
            if let Some(path) = rfd::FileDialog::new().add_filter("imagem", &["png", "jpg", "jpeg"]).pick_file() {
                self.s.custom_background_path = path.display().to_string();
                changed = true;
            }
        }
        if reset {
            self.s = Settings::default();
            self.s.setup_complete = true;
            changed = true;
            udp_changed = true;
            autostart_changed = true;
        }
        if autostart_changed {
            self.autostart_error = platform::set_autostart(self.s.start_with_system, self.s.start_minimized).err();
        }
        if changed {
            self.apply_visuals(ui.ctx());
            self.commit();
        }
        if udp_changed {
            if self.s.udp_listen {
                self.start_udp();
            } else {
                self.stop_udp();
            }
            remote::publish_port(self.s.udp_port);
        }
        if preview {
            self.hub.send(Command::Lightshow);
        }
    }

    fn info_page(&mut self, ui: &mut Ui, area: Rect) {
        let lang = self.lang();
        let p = self.palette();
        self.card(ui, area, "Info", |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.label(RichText::new("SenseDeck").size(30.0).strong());
                ui.label(RichText::new(format!("{} {}", tr(lang, "Versão", "Version"), env!("CARGO_PKG_VERSION"))).color(p.faint));
                ui.add_space(14.0);
                ui.label(tr(lang, "Utilitário para gatilhos adaptáveis, luzes e entradas do controle.", "Utility for the controller's adaptive triggers, lights and inputs."));
                ui.label(tr(lang, "Funciona no Windows e no Linux.", "Works on Windows and Linux."));
            });
        });
    }

    fn take_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        static SAVED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        self.frame += 1;
        // O pedido se perde se a janela não apresentar o quadro (tela bloqueada, por exemplo): repete até vir.
        if self.frame >= SCREENSHOT_FRAME && (self.frame - SCREENSHOT_FRAME) % SCREENSHOT_RETRY_FRAMES == 0 {
            let context = ctx.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::ScreenshotCallback::new(move |image: Arc<egui::ColorImage>| {
                if SAVED.swap(true, Ordering::Relaxed) {
                    return;
                }
                let [w, h] = image.size;
                let rgba: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_srgba_unmultiplied()).collect();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = image::save_buffer(&path, &rgba, w as u32, h as u32, image::ColorType::Rgba8);
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            })));
        }
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 1.0]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.tray_flags.exit.swap(false, Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.tray_flags.show.swap(false, Ordering::Relaxed) {
            self.window_hidden = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        // Auto-profile switcher: monitora janela ativa em primeiro plano a cada 500ms
        if self.last_fg_check.elapsed() >= std::time::Duration::from_millis(500) {
            self.last_fg_check = std::time::Instant::now();
            if let Some((exe_name, _exe_path)) = platform::get_foreground_process() {
                let matched = self.games.iter().find(|g| {
                    !g.exe_name.is_empty() && g.exe_name.eq_ignore_ascii_case(&exe_name)
                }).cloned();

                match matched {
                    Some(profile) => {
                        if self.active_game_profile.as_deref() != Some(&profile.name) {
                            if self.active_game_profile.is_none() {
                                let out = lock(&self.hub.output);
                                self.default_left_trigger = Some(out.left.clone());
                                self.default_right_trigger = Some(out.right.clone());
                                self.default_emulation = Some(self.s.emulation);
                                self.default_led = Some(self.led_color());
                            }
                            self.active_game_profile = Some(profile.name.clone());
                            let cfg = profile.preset.to_config();
                            {
                                let mut o = lock(&self.hub.output);
                                o.left = cfg.clone();
                                o.right = cfg;
                            }
                            self.s.emulation = profile.emulation;
                            self.s.led_mode = LedMode::Custom;
                            self.s.led_custom = profile.led_color;
                            self.push_live();
                            self.push_output();
                        }
                    }
                    None => {
                        if self.active_game_profile.is_some() {
                            self.active_game_profile = None;
                            if let Some(left) = self.default_left_trigger.take() {
                                let mut o = lock(&self.hub.output);
                                o.left = left;
                            }
                            if let Some(right) = self.default_right_trigger.take() {
                                let mut o = lock(&self.hub.output);
                                o.right = right;
                            }
                            if let Some(emu) = self.default_emulation.take() {
                                self.s.emulation = emu;
                            }
                            if let Some(led) = self.default_led.take() {
                                self.s.led_custom = led;
                            }
                            self.push_live();
                            self.push_output();
                        }
                    }
                }
            }
        }

        self.take_screenshot(ctx);
        if self.window_hidden {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        if self.window_hidden {
            return;
        }
        let state = lock(&self.hub.state).clone();
        let full = ui.max_rect();
        self.draw_background(ui, full);
        let p = self.palette();

        let bar_height = TITLE_HEIGHT + TABS_HEIGHT + RACK_HEIGHT;
        let bar = Rect::from_min_size(full.min, vec2(full.width(), bar_height));
        ui.painter().rect_filled(bar, 0.0, p.bar);
        let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::top_down(egui::Align::Min)));
        bar_ui.spacing_mut().item_spacing.y = 0.0;
        self.title_bar(&mut bar_ui);
        self.tab_bar(&mut bar_ui, &state);
        self.device_rack_bar(&mut bar_ui, &state);

        let area = Rect::from_min_max(full.min + vec2(20.0, bar_height + 14.0), full.max - vec2(20.0, 18.0));
        match self.page {
            Page::Home => self.home_page(ui, area, &state),
            Page::Controller => self.controller_page(ui, area, &state),
            Page::Games => self.games_page(ui, area),
            Page::Sense2Key => self.sense2key_page(ui, area),
            Page::Settings => self.settings_page(ui, area, &state),
            Page::Info => self.info_page(ui, area),
        }

        if self.overlay_open && !self.window_hidden {
            let ctx = ui.ctx().clone();
            self.show_overlay(&ctx, &state);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.hub.send(Command::Shutdown);
        std::thread::sleep(std::time::Duration::from_millis(100));
        if self.screenshot.is_none() {
            settings::save_settings(&self.s);
        }
    }
}

fn bold() -> egui::FontFamily {
    egui::FontFamily::Name("bold".into())
}

/// Usa a fonte do sistema quando ela existe; senão, fica com a fonte embutida.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut bold_family = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    if let Ok(data) = std::fs::read("C:/Windows/Fonts/segoeui.ttf") {
        fonts.font_data.insert("system".into(), Arc::new(egui::FontData::from_owned(data)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "system".into());
    }
    if let Ok(data) = std::fs::read("C:/Windows/Fonts/segoeuib.ttf") {
        fonts.font_data.insert("system-bold".into(), Arc::new(egui::FontData::from_owned(data)));
        bold_family.insert(0, "system-bold".into());
    }
    fonts.families.insert(bold(), bold_family);
    ctx.set_fonts(fonts);
}

/// Posição dentro de um cartão, em medidas de um cartão de 400x300.
fn point(rect: Rect, x: f32, y: f32) -> egui::Pos2 {
    rect.min + vec2(x * rect.width() / 400.0, y * rect.height() / 300.0)
}

fn place(rect: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(point(rect, x, y), vec2(w * rect.width() / 400.0, h * rect.height() / 300.0))
}

fn label_at(ui: &Ui, rect: Rect, x: f32, y: f32, text: &str, font: FontId, color: Color32) {
    ui.painter().text(point(rect, x, y), Align2::LEFT_CENTER, text, font, color);
}

fn card_line(ui: &Ui, rect: Rect, y: f32, color: Color32) {
    ui.painter().hline(rect.x_range(), point(rect, 0.0, y).y, Stroke::new(1.0, color));
}

fn button_at(ui: &mut Ui, r: Rect, text: &str, size: f32) -> bool {
    ui.put(r, egui::Button::new(RichText::new(text).size(size)).min_size(r.size())).clicked()
}

fn slider_at(ui: &mut Ui, r: Rect, value: &mut u8, range: std::ops::RangeInclusive<u8>) -> bool {
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
        ui.spacing_mut().slider_width = r.width();
        ui.add(egui::Slider::new(value, range).integer().show_value(false)).changed()
    })
    .inner
}

fn combo_at(ui: &mut Ui, r: Rect, id: &str, selected: &str, popup_height: f32, add: impl FnOnce(&mut Ui)) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
        if ui.visuals().dark_mode {
            let widgets = &mut ui.visuals_mut().widgets;
            for w in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
                w.weak_bg_fill = Color32::from_rgba_unmultiplied(44, 54, 76, 215);
                w.bg_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 110));
                w.corner_radius = CornerRadius::same(1);
            }
        }
        ui.spacing_mut().interact_size.y = r.height();
        egui::ComboBox::from_id_salt(id)
            .selected_text(RichText::new(selected).size(11.5))
            .width(r.width())
            .height(popup_height)
            .truncate()
            .show_ui(ui, add);
    });
}

/// Botão de opção: fundo translúcido e, quando escolhido, um traço azul embaixo.
fn seg_button(ui: &mut Ui, r: Rect, selected: bool, label: &str, p: Palette) -> bool {
    let response = ui.allocate_rect(r, Sense::click());
    let fill = ui.style().interact(&response).weak_bg_fill;
    ui.painter().rect_filled(r, 2.0, fill);
    let size = if label.chars().count() > 7 { 10.0 } else { 11.5 };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(size), p.text);
    if selected {
        ui.painter().hline(r.x_range(), r.bottom() + 3.0, Stroke::new(2.0, p.accent));
    }
    response.clicked()
}

fn check_at(ui: &mut Ui, r: Rect, checked: bool, label: &str, p: Palette) -> bool {
    let response = ui.allocate_rect(r, Sense::click());
    let boxed = Rect::from_center_size(pos2(r.left() + 7.0, r.center().y), vec2(14.0, 14.0));
    if checked {
        ui.painter().rect_filled(boxed, 1.0, Color32::from_rgb(63, 63, 63));
        let tick = [pos2(boxed.left() + 3.0, boxed.center().y), pos2(boxed.center().x - 1.0, boxed.bottom() - 3.5), pos2(boxed.right() - 3.0, boxed.top() + 3.5)];
        ui.painter().line(tick.to_vec(), Stroke::new(1.5, Color32::WHITE));
    } else {
        ui.painter().rect_stroke(boxed, 1.0, Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
    }
    ui.painter().text(pos2(boxed.right() + 6.0, r.center().y), Align2::LEFT_CENTER, label, FontId::proportional(11.0), p.text);
    response.clicked()
}

fn led_square(ui: &mut Ui, r: Rect, on: bool, p: Palette) -> bool {
    let response = ui.allocate_rect(r, Sense::click());
    if on {
        ui.painter().rect_filled(r, 1.0, Color32::from_rgb(52, 52, 52));
        ui.painter().rect_filled(r.shrink(4.0), 0.0, Color32::WHITE);
    } else {
        ui.painter().rect_stroke(r, 1.0, Stroke::new(1.0, p.line), egui::StrokeKind::Inside);
    }
    response.clicked()
}

#[derive(Clone, Copy)]
enum WindowGlyph {
    Minimize,
    Maximize,
    Close,
}

fn window_button(ui: &mut Ui, glyph: WindowGlyph, color: Color32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(46.0, TITLE_HEIGHT), Sense::click());
    if response.hovered() {
        let fill = match glyph {
            WindowGlyph::Close => Color32::from_rgb(196, 43, 28),
            _ => Color32::from_rgba_unmultiplied(255, 255, 255, 30),
        };
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    let c = rect.center();
    let stroke = Stroke::new(1.0, color);
    let painter = ui.painter();
    match glyph {
        WindowGlyph::Minimize => {
            painter.hline(c.x - 5.0..=c.x + 5.0, c.y, stroke);
        }
        WindowGlyph::Maximize => {
            painter.rect_stroke(Rect::from_center_size(c, vec2(10.0, 10.0)), 0.0, stroke, egui::StrokeKind::Inside);
        }
        WindowGlyph::Close => {
            painter.line_segment([c + vec2(-5.0, -5.0), c + vec2(5.0, 5.0)], stroke);
            painter.line_segment([c + vec2(5.0, -5.0), c + vec2(-5.0, 5.0)], stroke);
        }
    }
    response.clicked()
}

fn draw_gamepad(painter: &egui::Painter, r: Rect, c: Color32) {
    let stroke = Stroke::new(1.3, c);
    let body = Rect::from_center_size(r.center() - vec2(0.0, r.height() * 0.08), vec2(r.width(), r.height() * 0.58));
    painter.rect_stroke(body, r.height() * 0.24, stroke, egui::StrokeKind::Inside);
    let grip = r.height() * 0.3;
    painter.line_segment([pos2(body.left() + 2.5, body.bottom() - 2.0), pos2(body.left() + 5.5, body.bottom() + grip)], stroke);
    painter.line_segment([pos2(body.right() - 2.5, body.bottom() - 2.0), pos2(body.right() - 5.5, body.bottom() + grip)], stroke);
    let dx = r.width() * 0.24;
    painter.circle_filled(body.center() - vec2(dx, 0.0), 1.6, c);
    painter.circle_filled(body.center() + vec2(dx, 0.0), 1.6, c);
}

fn draw_bluetooth(painter: &egui::Painter, r: Rect, c: Color32) {
    let (x, y) = (r.center().x, r.center().y);
    let glyph = vec![
        pos2(x - 4.0, y - 4.0),
        pos2(x + 4.0, y + 4.0),
        pos2(x, y + 8.5),
        pos2(x, y - 8.5),
        pos2(x + 4.0, y - 4.0),
        pos2(x - 4.0, y + 4.0),
    ];
    painter.line(glyph, Stroke::new(1.3, c));
}

fn draw_tab_icon(painter: &egui::Painter, r: Rect, page: Page, c: Color32) {
    let stroke = Stroke::new(1.5, c);
    let (cx, cy) = (r.center().x, r.center().y);
    match page {
        Page::Home => {
            painter.line(vec![pos2(r.left(), cy), pos2(cx, r.top() + 1.0), pos2(r.right(), cy)], stroke);
            painter.line(
                vec![
                    pos2(r.left() + 3.0, cy - 1.0),
                    pos2(r.left() + 3.0, r.bottom()),
                    pos2(cx - 3.0, r.bottom()),
                    pos2(cx - 3.0, cy + 3.0),
                    pos2(cx + 3.0, cy + 3.0),
                    pos2(cx + 3.0, r.bottom()),
                    pos2(r.right() - 3.0, r.bottom()),
                    pos2(r.right() - 3.0, cy - 1.0),
                ],
                stroke,
            );
        }
        Page::Controller => draw_gamepad(painter, r, c),
        Page::Games => {
            painter.circle_stroke(r.center(), 9.0, stroke);
            painter.hline(cx - 5.0..=cx + 5.0, cy, stroke);
            painter.vline(cx, cy - 5.0..=cy + 5.0, stroke);
        }
        Page::Sense2Key => {
            let body = Rect::from_center_size(r.center(), vec2(r.width(), r.height() * 0.68));
            painter.rect_stroke(body, 2.0, stroke, egui::StrokeKind::Inside);
            for row in 0..2 {
                for key in 0..5 {
                    let at = pos2(body.left() + 3.5 + key as f32 * 3.0, body.top() + 3.5 + row as f32 * 3.0);
                    painter.circle_filled(at, 0.8, c);
                }
            }
            painter.hline(cx - 4.0..=cx + 4.0, body.bottom() - 3.0, stroke);
        }
        Page::Settings => {
            painter.circle_stroke(pos2(cx - 2.0, r.top() + 5.0), 3.8, stroke);
            painter.line(
                vec![pos2(r.left() + 1.0, r.bottom()), pos2(r.left() + 3.5, cy + 3.0), pos2(cx + 2.0, cy + 2.0)],
                stroke,
            );
            painter.circle_stroke(pos2(r.right() - 4.5, r.bottom() - 4.5), 3.5, stroke);
            painter.circle_filled(pos2(r.right() - 4.5, r.bottom() - 4.5), 1.0, c);
        }
        Page::Info => {
            painter.circle_stroke(r.center(), 9.0, stroke);
            painter.vline(cx, cy - 1.0..=cy + 5.0, stroke);
            painter.circle_filled(pos2(cx, cy - 4.5), 1.1, c);
        }
    }
}

/// Fundo padrão: Slate profundo com suaves auras ciano e roxo nos cantos.
fn draw_default_backdrop(painter: &egui::Painter, rect: Rect, dark: bool) {
    if dark {
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(13, 14, 18));
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(rect.left_top(), Color32::from_rgb(15, 17, 24));
        mesh.colored_vertex(rect.right_top(), Color32::from_rgb(11, 24, 34));
        mesh.colored_vertex(rect.right_bottom(), Color32::from_rgb(22, 13, 31));
        mesh.colored_vertex(rect.left_bottom(), Color32::from_rgb(13, 14, 18));
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(mesh));
    } else {
        painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(240, 242, 246));
    }
}

fn slider_row(ui: &mut Ui, label: &str, value: &mut u8, range: std::ops::RangeInclusive<u8>) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        row_label(ui, label, 118.0);
        changed = slider_u8(ui, value, range);
    });
    changed
}

/// Linha com rótulo, mínimo, controle deslizante e máximo em posições fixas.
fn range_row<N: egui::emath::Numeric + std::fmt::Display>(
    ui: &mut Ui,
    label: &str,
    value: &mut N,
    range: std::ops::RangeInclusive<N>,
    min_x: f32,
    slider_x: f32,
) {
    const SLIDER_END: f32 = 346.0;
    let (min, max) = (*range.start(), *range.end());
    let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), egui::Sense::hover());
    let color = ui.visuals().text_color();
    let y = row.center().y;
    ui.painter().text(pos2(row.left(), y), egui::Align2::LEFT_CENTER, label, egui::FontId::new(16.0, bold()), color);
    let number = egui::FontId::proportional(13.0);
    ui.painter().text(pos2(row.left() + min_x, y), egui::Align2::CENTER_CENTER, min.to_string(), number.clone(), color);
    ui.painter().text(pos2(row.left() + SLIDER_END + 18.0, y), egui::Align2::CENTER_CENTER, max.to_string(), number, color);
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = SLIDER_END - slider_x;
        let area = Rect::from_min_max(pos2(row.left() + slider_x, row.top()), pos2(row.left() + SLIDER_END, row.bottom()));
        ui.put(area, egui::Slider::new(value, range).show_value(false));
    });
}

fn labeled_values(ui: &mut Ui, rows: &mut [(&str, &mut u8, u8, u8)]) {
    for (label, value, min, max) in rows.iter_mut() {
        slider_row(ui, label, value, *min..=*max);
    }
}

fn mode_controls(ui: &mut Ui, lang: Language, mode: TriggerMode, d: &mut TriggerConfig, p: Palette) {
    let (start, end, force) = (tr(lang, "Início", "Start"), tr(lang, "Fim", "End"), tr(lang, "Força", "Force"));
    let (freq, strength) = (tr(lang, "Frequência", "Frequency"), tr(lang, "Potência", "Strength"));
    let warning = tr(lang, "Risco maior para os motores do gatilho", "Increased Risk of Trigger Motors");
    let warn_color = Color32::from_rgb(230, 170, 70);
    match mode {
        TriggerMode::VibrateTrigger => {
            slider_row(ui, tr(lang, "Intensidade", "Intensity"), &mut d.vibrate_intensity, 1..=255);
            ui.label(RichText::new(warning).color(warn_color).size(12.0));
        }
        TriggerMode::VibrateTrigger10 | TriggerMode::VibrateTriggerPulse => {
            ui.label(RichText::new(warning).color(warn_color).size(12.0));
        }
        TriggerMode::CustomTriggerValue => {
            ui.horizontal(|ui| {
                row_label(ui, tr(lang, "Modo", "Mode"), 118.0);
                egui::ComboBox::from_id_salt("custom_mode").selected_text(CUSTOM_MODE_NAMES[d.custom_mode as usize]).show_ui(ui, |ui| {
                    for (i, name) in CUSTOM_MODE_NAMES.iter().enumerate() {
                        ui.selectable_value(&mut d.custom_mode, i as u8, *name);
                    }
                });
            });
            for (i, value) in d.custom_forces.iter_mut().enumerate() {
                let label = format!("{} {}", force, i + 1);
                slider_row(ui, &label, value, 0..=255);
            }
        }
        TriggerMode::Resistance => {
            let [a, b] = &mut d.resistance;
            labeled_values(ui, &mut [(start, a, 0, 9), (force, b, 0, 8)]);
        }
        TriggerMode::Bow => {
            let [a, b, c, e] = &mut d.bow;
            labeled_values(ui, &mut [(start, a, 0, 8), (end, b, 0, 8), (force, c, 0, 8), (tr(lang, "Força do disparo", "Snap Force"), e, 0, 8)]);
        }
        TriggerMode::Galloping => {
            let [a, b, c, e, f] = &mut d.galloping;
            labeled_values(ui, &mut [(start, a, 0, 8), (end, b, 0, 9), (tr(lang, "Primeira pata", "First Foot"), c, 0, 6), (tr(lang, "Segunda pata", "Second Foot"), e, 0, 7), (freq, f, 0, 255)]);
        }
        TriggerMode::SemiAutomaticGun => {
            let [a, b, c] = &mut d.semi;
            labeled_values(ui, &mut [(start, a, 2, 7), (end, b, 0, 8), (force, c, 0, 8)]);
        }
        TriggerMode::AutomaticGun => {
            let [a, b, c] = &mut d.auto_gun;
            labeled_values(ui, &mut [(start, a, 0, 9), (strength, b, 0, 8), (freq, c, 0, 255)]);
        }
        TriggerMode::Machine => {
            let [a, b, c, e, f, g] = &mut d.machine;
            let pair = (tr(lang, "Potência A", "Strength A"), tr(lang, "Potência B", "Strength B"));
            labeled_values(ui, &mut [(start, a, 0, 8), (end, b, 0, 9), (pair.0, c, 0, 7), (pair.1, e, 0, 7), (freq, f, 0, 255), (tr(lang, "Período", "Period"), g, 0, 2)]);
        }
        _ => {
            ui.label(RichText::new(tr(lang, "Este modo não tem ajustes.", "This mode has no adjustments.")).color(p.faint));
        }
    }
}

fn random_below(limit: u32) -> u32 {
    rand::random::<u32>() % limit
}

fn random_byte(min: u8, max: u8) -> u8 {
    min + (rand::random::<u32>() % (max as u32 - min as u32 + 1)) as u8
}

fn randomize_config(d: &mut TriggerConfig) {
    for f in &mut d.custom_forces {
        *f = rand::random();
    }
    d.custom_mode = random_below(17) as u8;
    d.vibrate_intensity = random_byte(1, 255);
    d.resistance = [random_byte(0, 9), random_byte(0, 8)];
    let start = random_byte(0, 7);
    d.bow = [start, random_byte(start + 1, 8), random_byte(1, 8), random_byte(1, 8)];
    let start = random_byte(0, 7);
    let first = random_byte(0, 5);
    d.galloping = [start, random_byte(start + 1, 9), first, random_byte(first + 1, 7), random_byte(1, 255)];
    let start = random_byte(2, 6);
    d.semi = [start, random_byte(start + 1, 8), random_byte(1, 8)];
    d.auto_gun = [random_byte(0, 9), random_byte(1, 8), random_byte(1, 255)];
    let start = random_byte(0, 7);
    d.machine = [start, random_byte(start + 1, 9), random_byte(0, 7), random_byte(0, 7), random_byte(1, 255), random_byte(0, 2)];
}

fn text_status_label(lang: Language, status: TextStatus) -> &'static str {
    match status {
        TextStatus::NotActive => tr(lang, "Inativo", "Not Active"),
        TextStatus::Active => tr(lang, "Ativo", "Active"),
        TextStatus::NoMatch => tr(lang, "Ativo - nenhum valor de gatilho encontrado no arquivo!", "Active - No matching Trigger values found in text file!"),
        TextStatus::Missing => tr(lang, "Inativo - o arquivo selecionado não existe!", "Not Active - The selected file does not exist!"),
        TextStatus::NotText => tr(lang, "Inativo - este não é um arquivo de texto!", "Not Active - This is not a text file, please try again!"),
        TextStatus::NoFile => tr(lang, "Inativo - nenhum arquivo selecionado!", "Not Active - No file Selected!"),
    }
}

fn overlay_name(lang: Language, pos: OverlayPos) -> &'static str {
    match pos {
        OverlayPos::TopLeft => tr(lang, "Sup. esquerdo", "Top Left"),
        OverlayPos::TopCenter => tr(lang, "Sup. centro", "Top Center"),
        OverlayPos::TopRight => tr(lang, "Sup. direito", "Top Right"),
        OverlayPos::LeftCenter => tr(lang, "Esq. centro", "Left Center"),
        OverlayPos::Center => tr(lang, "Centro", "Center"),
        OverlayPos::RightCenter => tr(lang, "Dir. centro", "Right Center"),
        OverlayPos::BottomLeft => tr(lang, "Inf. esquerdo", "Bottom Left"),
        OverlayPos::BottomCenter => tr(lang, "Inf. centro", "Bottom Center"),
        OverlayPos::BottomRight => tr(lang, "Inf. direito", "Bottom Right"),
    }
}

#[allow(clippy::too_many_arguments)]
fn controller_settings(
    ui: &mut Ui,
    lang: Language,
    s: &mut Settings,
    changed: &mut bool,
    udp_changed: &mut bool,
    preview: &mut bool,
    udp_error: &Option<String>,
    hide_error: &Option<String>,
) {
    let warn = Color32::from_rgb(230, 120, 90);
    for (value, text) in [
        (&mut s.auto_connect, tr(lang, "Conectar automaticamente ao abrir", "Auto Connect when the app opens")),
        (&mut s.search_until_connected, tr(lang, "Procurar até o controle conectar", "Search until Controller connects")),
        (&mut s.steam_coexistence_mode, tr(lang, "Modo de Coexistência com Steam Input (otimizado para Steam)", "Steam Input Coexistence Mode (optimized for Steam)")),
        (&mut s.disable_vibration, tr(lang, "Desativar vibração do controle", "Disable Controller Vibrations")),
        (&mut s.allow_incoming_vibration, tr(lang, "Permitir vibração recebida enquanto desativada", "Enable incoming Vibrations while disabled")),
        (&mut s.lightshow_on_connect, tr(lang, "Show de luzes ao conectar", "Play Lightshow on Connect")),
    ] {
        *changed |= ui.checkbox(value, text).changed();
    }

    if platform::is_steam_running() {
        ui.horizontal(|ui| {
            ui.label(RichText::new("♨ Steam detectada:").color(Color32::from_rgb(0, 229, 255)).family(bold()));
            ui.label(RichText::new(tr(
                lang,
                "O SenseDeck está emulando Xbox 360 com 1000Hz em segundo plano.",
                "SenseDeck is emulating Xbox 360 at 1000Hz in the background."
            )).color(Color32::from_rgb(180, 220, 255)));
        });
    }

    if ui.button(tr(lang, "Pré-visualizar show de luzes", "Preview Lightshow")).clicked() {
        *preview = true;
    }
    for (value, text) in [
        (&mut s.load_last_trigger, tr(lang, "Carregar o último gatilho ao iniciar", "Load last active trigger on start")),
        (&mut s.mic_up_game_bar, tr(lang, "Mic + Cima abrem a Xbox Game Bar (Windows)", "Press Mic + UP buttons to open Xbox Game Bar (Windows)")),
        (&mut s.hide_controller, tr(lang, "Esconder o controle físico (HidHide no Windows, exclusivo no Linux)", "Hide the physical controller (HidHide on Windows, exclusive grab on Linux)")),
    ] {
        *changed |= ui.checkbox(value, text).changed();
    }
    if let Some(e) = hide_error {
        ui.label(RichText::new(e).color(warn));
    }
    *changed |= slider_row(ui, tr(lang, "Força dos motores", "Adjust Motor Strength"), &mut s.motor_strength, 0..=7);
    *changed |= slider_row(ui, tr(lang, "Limiar gatilho esq.", "Left Trigger Threshold"), &mut s.left_threshold, 0..=255);
    *changed |= slider_row(ui, tr(lang, "Limiar gatilho dir.", "Right Trigger Threshold"), &mut s.right_threshold, 0..=255);
    ui.separator();
    ui.strong("UDP");
    if ui.checkbox(&mut s.udp_listen, tr(lang, "Ativar escuta UDP", "Enable UDP Port Listener")).changed() {
        *changed = true;
        *udp_changed = true;
    }
    ui.horizontal(|ui| {
        row_label(ui, tr(lang, "Porta UDP", "UDP Port number"), 118.0);
        if ui.add(egui::DragValue::new(&mut s.udp_port).range(1..=65535)).changed() {
            *changed = true;
            *udp_changed = true;
        }
    });
    if let Some(e) = udp_error {
        ui.label(RichText::new(e).color(warn));
    }
    ui.separator();
    ui.strong(tr(lang, "Touchpad como mouse", "Touchpad to Mouse"));
    *changed |= ui.checkbox(&mut s.touchpad_mouse, tr(lang, "Ativar touchpad como mouse", "Enable Touchpad to Mouse")).changed();
    *changed |= slider_row(ui, tr(lang, "Velocidade da rolagem", "Scroll Speed"), &mut s.touch_scroll_speed, 1..=100);
    *changed |= ui.checkbox(&mut s.touch_invert_scroll, tr(lang, "Inverter rolagem", "Invert Scroll")).changed();
    *changed |= slider_row(ui, tr(lang, "Sensibilidade normal", "Normal Sensitivity"), &mut s.touch_normal_sens, 1..=200);
    *changed |= slider_row(ui, tr(lang, "Sensibilidade lenta", "Slowdown Sensitivity"), &mut s.touch_slow_sens, 1..=200);
    *changed |= slider_row(ui, tr(lang, "Sensibilidade rápida", "Fast Sensitivity"), &mut s.touch_fast_sens, 1..=200);
    for (label, value, id) in [
        (tr(lang, "Botão para lenta", "Slow Button"), &mut s.touch_slow_button, "ts"),
        (tr(lang, "Botão para rápida", "Fast Button"), &mut s.touch_fast_button, "tf"),
        (tr(lang, "Botão clique direito", "Right Click Button"), &mut s.touch_right_click_button, "tr"),
        (tr(lang, "Botão segurar clique", "Hold Left Click Button"), &mut s.touch_left_hold_button, "tl"),
    ] {
        ui.horizontal(|ui| {
            row_label(ui, label, 180.0);
            egui::ComboBox::from_id_salt(id).selected_text(value.clone()).show_ui(ui, |ui| {
                for b in TOUCH_BUTTONS {
                    *changed |= ui.selectable_value(value, b.to_string(), b).changed();
                }
            });
        });
    }
    ui.separator();
    ui.strong(tr(lang, "Áudio do controle (somente USB)", "Controller Audio System (USB ONLY)"));
    *changed |= ui.checkbox(&mut s.audio_enabled, tr(lang, "Ativar", "Enable")).changed();
    ui.horizontal(|ui| {
        row_label(ui, tr(lang, "Saída de áudio", "Audio Output Mode"), 118.0);
        for (v, label) in [
            (AudioMode::Speaker, tr(lang, "Alto-falante", "Internal Speaker")),
            (AudioMode::Headset, tr(lang, "Fone", "Headset")),
            (AudioMode::Both, tr(lang, "Ambos", "Both")),
        ] {
            if ui.selectable_label(s.audio_mode == v, label).clicked() {
                s.audio_mode = v;
                *changed = true;
            }
        }
    });
    *changed |= slider_row(ui, tr(lang, "Volume do alto-falante", "Speaker Volume"), &mut s.speaker_volume, 0..=100);
    *changed |= slider_row(ui, tr(lang, "Volume do fone", "Headset Volume"), &mut s.headset_volume, 0..=100);
    *changed |= slider_row(ui, tr(lang, "Volume do microfone", "Mic Volume"), &mut s.mic_volume, 0..=100);
    #[cfg(target_os = "linux")]
    {
        ui.separator();
        ui.strong(tr(lang, "Permissões no Linux", "Linux permissions"));
        ui.label(tr(
            lang,
            "Para o aplicativo acessar o controle sem ser administrador, copie o arquivo 70-sensedeck.rules para /etc/udev/rules.d/ e reconecte o controle.",
            "To let the app access the controller without admin rights, copy 70-sensedeck.rules into /etc/udev/rules.d/ and reconnect the controller.",
        ));
    }
}

fn details_table(ui: &mut Ui, i: &InputState, state: &device::DeviceState, lang: Language) {
    egui::Grid::new("details").num_columns(2).spacing([40.0, 6.0]).show(ui, |ui| {
        let row = |ui: &mut Ui, label: &str, value: String| {
            ui.strong(label);
            ui.label(value);
            ui.end_row();
        };
        let link = match state.connection {
            Some(Connection::Usb) => "USB",
            Some(Connection::Bluetooth) => "Bluetooth",
            None => "-",
        };
        row(ui, tr(lang, "Conexão", "Connection"), link.into());
        row(ui, tr(lang, "Bateria", "Battery"), format!("{}%{}", i.battery, if i.charging { tr(lang, " (carregando)", " (charging)") } else { "" }));
        row(ui, tr(lang, "Analógico esquerdo", "Left Joystick"), format!("{} / {}", i.lx, i.ly));
        row(ui, tr(lang, "Analógico direito", "Right Joystick"), format!("{} / {}", i.rx, i.ry));
        row(ui, "L2 / R2", format!("{} / {}", i.l2, i.r2));
        row(ui, tr(lang, "Giroscópio", "Gyroscope"), format!("{} {} {}", i.gyro[0], i.gyro[1], i.gyro[2]));
        row(ui, tr(lang, "Acelerômetro", "Accelerometer"), format!("{} {} {}", i.accel[0], i.accel[1], i.accel[2]));
        for (n, t) in i.touch.iter().enumerate() {
            let value = if t.active { format!("{}, {}", t.x, t.y) } else { "-".into() };
            row(ui, &format!("Touch {}", n + 1), value);
        }
    });
}

fn draw_battery(ui: &mut Ui, level: u8, connected: bool, _charging: bool, p: Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(44.0, 16.0), Sense::hover());
    let body = Rect::from_min_max(rect.min + vec2(0.0, 1.0), rect.max - vec2(4.0, 1.0));
    let tip = Rect::from_min_max(pos2(body.right(), body.top() + 3.5), pos2(body.right() + 2.5, body.bottom() - 3.5));

    ui.painter().rect_stroke(body, CornerRadius::same(3), Stroke::new(1.2, Color32::from_rgb(70, 76, 92)), egui::StrokeKind::Inside);
    ui.painter().rect_filled(tip, CornerRadius::same(1), Color32::from_rgb(70, 76, 92));

    if connected {
        let dynamic_color = match level {
            51..=100 => p.green,
            21..=50 => p.yellow,
            _ => p.red,
        };

        let inner = body.shrink2(vec2(2.0, 2.0));
        let num_segments = 5;
        let seg_w = (inner.width() - (num_segments - 1) as f32 * 1.5) / num_segments as f32;
        let active_segments = match level {
            0 => 0,
            1..=20 => 1,
            21..=40 => 2,
            41..=60 => 3,
            61..=80 => 4,
            _ => 5,
        };

        for i in 0..num_segments {
            let seg_rect = Rect::from_min_size(
                pos2(inner.left() + i as f32 * (seg_w + 1.5), inner.top()),
                vec2(seg_w, inner.height()),
            );
            if i < active_segments {
                ui.painter().rect_filled(seg_rect, CornerRadius::same(1), dynamic_color);
            } else {
                ui.painter().rect_filled(seg_rect, CornerRadius::same(1), Color32::from_rgb(26, 30, 40));
            }
        }
    }
}

fn sample_bezier(p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), steps: usize) -> Vec<(f32, f32)> {
    let mut out = Vec::with_capacity(steps);
    for s in 1..=steps {
        let t = s as f32 / steps as f32;
        let u = 1.0 - t;
        let x = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
        let y = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
        out.push((x, y));
    }
    out
}

fn draw_controller(
    ui: &mut Ui,
    i: &InputState,
    xbox: bool,
    p: Palette,
    _lang: Language,
    skin: settings::SkinColors,
    led_color: Color32,
    left_deadzone: u8,
    right_deadzone: u8,
    family: settings::ControllerFamily,
) {
    match family {
        settings::ControllerFamily::DualSense => {
            draw_dualsense(ui, i, xbox, p, skin, led_color, left_deadzone, right_deadzone);
        }
        settings::ControllerFamily::DualSenseEdge => {
            draw_dualsense_edge(ui, i, xbox, p, skin, led_color, left_deadzone, right_deadzone);
        }
        settings::ControllerFamily::DualShock4 => {
            draw_dualshock4(ui, i, xbox, p, skin, led_color, left_deadzone, right_deadzone);
        }
        settings::ControllerFamily::DualShock3 => {
            draw_dualshock3(ui, i, xbox, p, skin, left_deadzone, right_deadzone);
        }
    }
}

pub fn draw_dualsense(
    ui: &mut Ui,
    i: &InputState,
    xbox: bool,
    p: Palette,
    skin: settings::SkinColors,
    led_color: Color32,
    left_deadzone: u8,
    right_deadzone: u8,
) {
    draw_dualsense_internal(ui, i, xbox, p, skin, led_color, left_deadzone, right_deadzone, false);
}

pub fn draw_dualsense_edge(
    ui: &mut Ui,
    i: &InputState,
    xbox: bool,
    p: Palette,
    skin: settings::SkinColors,
    led_color: Color32,
    left_deadzone: u8,
    right_deadzone: u8,
) {
    draw_dualsense_internal(ui, i, xbox, p, skin, led_color, left_deadzone, right_deadzone, true);
}

fn draw_dualsense_internal(
    ui: &mut Ui,
    i: &InputState,
    xbox: bool,
    p: Palette,
    skin: settings::SkinColors,
    led_color: Color32,
    left_deadzone: u8,
    right_deadzone: u8,
    is_edge: bool,
) {
    let avail = ui.available_size();
    let scale = (avail.x / 620.0).min(avail.y / 360.0).clamp(0.35, 1.35);
    let size = vec2(620.0, 360.0) * scale;
    let (rect, _) = ui.allocate_exact_size(vec2(avail.x, size.y), Sense::hover());
    let origin = pos2(rect.center().x - size.x / 2.0, rect.top() + (rect.height() - size.y) * 0.5);
    let at = |x: f32, y: f32| origin + vec2(x, y) * scale;
    let painter = ui.painter();

    let body_color = Color32::from_rgb(skin.body[0], skin.body[1], skin.body[2]);
    let chin_color = if is_edge {
        Color32::from_rgb(13, 13, 17) // Acabamento do miolo em Preto Piano (#0D0D11)
    } else {
        Color32::from_rgb(skin.chin[0], skin.chin[1], skin.chin[2])
    };
    let btn_color = Color32::from_rgb(skin.buttons[0], skin.buttons[1], skin.buttons[2]);
    let stick_base = if is_edge {
        Color32::from_rgb(14, 15, 18) // Sockets de analógico em preto brilhante
    } else {
        Color32::from_rgb(skin.stick_base[0], skin.stick_base[1], skin.stick_base[2])
    };
    let stick_cap = Color32::from_rgb(skin.stick_cap[0], skin.stick_cap[1], skin.stick_cap[2]);
    let edge_color = Color32::from_rgb(skin.edge[0], skin.edge[1], skin.edge[2]);
    let pad_color = if is_edge {
        Color32::from_rgb(26, 28, 34) // Touchpad em grafite preto fosco com gravação
    } else {
        Color32::from_rgb(skin.touchpad[0], skin.touchpad[1], skin.touchpad[2])
    };
    let lit = p.accent;
    let idle = Color32::from_rgb(45, 48, 58);
    let cyan_fill = Color32::from_rgb(0, 229, 255); // Ciano de acento dinâmico para os gatilhos

    // Iluminação de chão suave (Subtle Floor Ambient Glow no estilo console PlayStation)
    let glow_center = origin + vec2(size.x * 0.5, size.y * 0.72);
    let rx = size.x * 0.44;
    let ry = size.y * 0.18;
    let glow_pts: Vec<egui::Pos2> = (0..24)
        .map(|idx| {
            let theta = (idx as f32 / 24.0) * std::f32::consts::TAU;
            glow_center + vec2(rx * theta.cos(), ry * theta.sin())
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(
        glow_pts,
        Color32::from_rgba_unmultiplied(0, 150, 255, 18),
        Stroke::NONE,
    ));

    let inner_pts: Vec<egui::Pos2> = (0..24)
        .map(|idx| {
            let theta = (idx as f32 / 24.0) * std::f32::consts::TAU;
            glow_center + vec2(rx * 0.62 * theta.cos(), ry * 0.62 * theta.sin())
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(
        inner_pts,
        Color32::from_rgba_unmultiplied(0, 229, 255, 32),
        Stroke::NONE,
    ));

    // 1. GATILHOS E OMBROS SUPERIORES (L1/L2 e R1/R2 embutidos organicamente)
    // Gatilho L2
    let l2_ratio = i.l2 as f32 / 255.0;
    let l2_dy = l2_ratio * 4.0 * scale;
    let l2_pts = vec![
        at(118.0, 14.0 + l2_dy),
        at(184.0, 12.0 + l2_dy),
        at(188.0, 32.0 + l2_dy),
        at(116.0, 36.0 + l2_dy),
    ];
    painter.add(egui::Shape::convex_polygon(l2_pts.clone(), idle, Stroke::new(1.2 * scale, edge_color)));
    if i.l2 > 0 {
        let l2_fill_w = 66.0 * l2_ratio;
        let l2_fill = vec![
            at(118.0, 14.0 + l2_dy),
            at(118.0 + l2_fill_w, 14.0 + l2_dy + (12.0 - 14.0) * (l2_fill_w / 66.0)),
            at(116.0 + l2_fill_w, 36.0 + l2_dy + (32.0 - 36.0) * (l2_fill_w / 66.0)),
            at(116.0, 36.0 + l2_dy),
        ];
        painter.add(egui::Shape::convex_polygon(l2_fill, cyan_fill.linear_multiply(0.85), Stroke::NONE));
        painter.line_segment(
            [at(118.0 + l2_fill_w, 14.0 + l2_dy + (12.0 - 14.0) * (l2_fill_w / 66.0)),
             at(116.0 + l2_fill_w, 36.0 + l2_dy + (32.0 - 36.0) * (l2_fill_w / 66.0))],
            Stroke::new(2.0 * scale, cyan_fill),
        );
    }
    painter.text(at(151.0, 24.0 + l2_dy), Align2::CENTER_CENTER, format!("L2 {}%", (l2_ratio * 100.0) as u32), FontId::proportional(10.0 * scale), Color32::WHITE);

    // Ombro L1 encaixado organicamente no chanfro superior
    let l1_pts = vec![
        at(118.0, 36.0),
        at(192.0, 32.0),
        at(196.0, 48.0),
        at(122.0, 52.0),
    ];
    painter.add(egui::Shape::convex_polygon(l1_pts, if i.l1 { cyan_fill } else { idle }, Stroke::new(1.0 * scale, edge_color)));
    painter.text(at(156.0, 42.0), Align2::CENTER_CENTER, "L1", FontId::proportional(10.0 * scale), if i.l1 { Color32::BLACK } else { Color32::WHITE });

    // Gatilho R2
    let r2_ratio = i.r2 as f32 / 255.0;
    let r2_dy = r2_ratio * 4.0 * scale;
    let r2_pts = vec![
        at(436.0, 12.0 + r2_dy),
        at(502.0, 14.0 + r2_dy),
        at(504.0, 36.0 + r2_dy),
        at(432.0, 32.0 + r2_dy),
    ];
    painter.add(egui::Shape::convex_polygon(r2_pts.clone(), idle, Stroke::new(1.2 * scale, edge_color)));
    if i.r2 > 0 {
        let r2_fill_w = 66.0 * r2_ratio;
        let r2_fill = vec![
            at(502.0 - r2_fill_w, 14.0 + r2_dy + (12.0 - 14.0) * (r2_fill_w / 66.0)),
            at(502.0, 14.0 + r2_dy),
            at(504.0, 36.0 + r2_dy),
            at(504.0 - r2_fill_w, 36.0 + r2_dy + (32.0 - 36.0) * (r2_fill_w / 66.0)),
        ];
        painter.add(egui::Shape::convex_polygon(r2_fill, cyan_fill.linear_multiply(0.85), Stroke::NONE));
        painter.line_segment(
            [at(502.0 - r2_fill_w, 14.0 + r2_dy + (12.0 - 14.0) * (r2_fill_w / 66.0)),
             at(504.0 - r2_fill_w, 36.0 + r2_dy + (32.0 - 36.0) * (r2_fill_w / 66.0))],
            Stroke::new(2.0 * scale, cyan_fill),
        );
    }
    painter.text(at(469.0, 24.0 + r2_dy), Align2::CENTER_CENTER, format!("R2 {}%", (r2_ratio * 100.0) as u32), FontId::proportional(10.0 * scale), Color32::WHITE);

    // Ombro R1 encaixado organicamente no chanfro superior
    let r1_pts = vec![
        at(428.0, 32.0),
        at(502.0, 36.0),
        at(498.0, 52.0),
        at(424.0, 48.0),
    ];
    painter.add(egui::Shape::convex_polygon(r1_pts, if i.r1 { cyan_fill } else { idle }, Stroke::new(1.0 * scale, edge_color)));
    painter.text(at(464.0, 42.0), Align2::CENTER_CENTER, "R1", FontId::proportional(10.0 * scale), if i.r1 { Color32::BLACK } else { Color32::WHITE });

    // Edge: Marcadores de Trigger Stop (Travas de gatilho mecânicas: SHORT | MED | FULL)
    if is_edge {
        let stop_l = Rect::from_min_max(at(96.0, 14.0), at(112.0, 38.0));
        painter.rect_filled(stop_l, 2.0 * scale, Color32::from_rgb(18, 20, 26));
        painter.rect_stroke(stop_l, 2.0 * scale, Stroke::new(1.0 * scale, cyan_fill.linear_multiply(0.7)), egui::StrokeKind::Inside);
        painter.line_segment([at(98.0, 18.0), at(110.0, 18.0)], Stroke::new(1.2 * scale, cyan_fill));
        painter.line_segment([at(98.0, 26.0), at(106.0, 26.0)], Stroke::new(1.0 * scale, Color32::from_rgb(90, 95, 110)));
        painter.line_segment([at(98.0, 34.0), at(106.0, 34.0)], Stroke::new(1.0 * scale, Color32::from_rgb(90, 95, 110)));

        let stop_r = Rect::from_min_max(at(508.0, 14.0), at(524.0, 38.0));
        painter.rect_filled(stop_r, 2.0 * scale, Color32::from_rgb(18, 20, 26));
        painter.rect_stroke(stop_r, 2.0 * scale, Stroke::new(1.0 * scale, cyan_fill.linear_multiply(0.7)), egui::StrokeKind::Inside);
        painter.line_segment([at(510.0, 18.0), at(522.0, 18.0)], Stroke::new(1.2 * scale, cyan_fill));
        painter.line_segment([at(514.0, 26.0), at(522.0, 26.0)], Stroke::new(1.0 * scale, Color32::from_rgb(90, 95, 110)));
        painter.line_segment([at(514.0, 34.0), at(522.0, 34.0)], Stroke::new(1.0 * scale, Color32::from_rgb(90, 95, 110)));
    }

    // 2. CARCAÇA SUPERIOR ERGONÔMICA (SUAVIZAÇÃO ORGÂNICA DOS GRIPS VIA BÉZIER)
    let centroid = at(310.0, 150.0);
    let mut left_half: Vec<(f32, f32)> = Vec::new();
    left_half.push((310.0, 48.0));
    left_half.push((260.0, 48.0));
    left_half.push((210.0, 46.0));
    left_half.push((160.0, 50.0));
    // Curva ergonômica do ombro
    left_half.extend(sample_bezier((160.0, 50.0), (126.0, 56.0), (96.0, 84.0), (80.0, 126.0), 8));
    // Afunilamento suave na descida do grip
    left_half.extend(sample_bezier((80.0, 126.0), (68.0, 172.0), (64.0, 224.0), (65.5, 275.0), 8));
    // Ponta inferior do grip com curvas suaves contínuas (eliminando qualquer aresta poligonal)
    left_half.extend(sample_bezier((65.5, 275.0), (67.0, 312.0), (80.0, 342.0), (105.0, 342.0), 12));
    left_half.extend(sample_bezier((105.0, 342.0), (125.0, 342.0), (142.0, 328.0), (150.0, 302.0), 12));
    // Curva interna anatômica do grip
    left_half.extend(sample_bezier((150.0, 302.0), (160.0, 274.0), (176.0, 252.0), (196.0, 246.0), 8));
    // Transição suave para a costura do queixo
    left_half.extend(sample_bezier((196.0, 246.0), (228.0, 252.0), (268.0, 256.0), (310.0, 258.0), 8));

    // Espelhamento bilateral matemático para simetria perfeita da carcaça
    let mut full_contour: Vec<(f32, f32)> = Vec::with_capacity(left_half.len() * 2);
    full_contour.extend_from_slice(&left_half);
    for pt in left_half.iter().rev().skip(1) {
        if pt.0 == 310.0 && pt.1 == 48.0 {
            continue;
        }
        full_contour.push((620.0 - pt.0, pt.1));
    }
    let body_contour: Vec<egui::Pos2> = full_contour.into_iter().map(|(x, y)| at(x, y)).collect();

    let mut body_mesh = egui::Mesh::default();
    let c_idx = body_mesh.vertices.len() as u32;
    body_mesh.colored_vertex(centroid, body_color);
    for p in &body_contour {
        body_mesh.colored_vertex(*p, body_color);
    }
    let n = body_contour.len() as u32;
    for j in 0..n {
        let next = (j + 1) % n;
        body_mesh.add_triangle(c_idx, j + 1, next + 1);
    }
    painter.add(egui::Shape::mesh(body_mesh));
    painter.add(egui::Shape::closed_line(body_contour, Stroke::new(1.4 * scale, edge_color)));

    // Linhas ergonômicas de relevo nos grips
    painter.line_segment([at(98.0, 96.0), at(105.0, 340.0)], Stroke::new(1.0 * scale, edge_color.linear_multiply(0.35)));
    painter.line_segment([at(522.0, 96.0), at(515.0, 340.0)], Stroke::new(1.0 * scale, edge_color.linear_multiply(0.35)));

    // 3. SEPARAÇÃO BICOLOR (QUEIXO PRETO INFERIOR ANATÔMICO)
    let chin_centroid = at(310.0, 205.0);
    let chin_contour = vec![
        at(226.0, 150.0),
        at(268.0, 152.0),
        at(310.0, 153.0),
        at(352.0, 152.0),
        at(394.0, 150.0),
        at(420.0, 168.0),
        at(434.0, 196.0),
        at(438.0, 228.0),
        at(432.0, 256.0),
        at(392.0, 252.0),
        at(352.0, 256.0),
        at(310.0, 258.0),
        at(268.0, 256.0),
        at(228.0, 252.0),
        at(188.0, 256.0),
        at(182.0, 228.0),
        at(186.0, 196.0),
        at(200.0, 168.0),
    ];

    let mut chin_mesh = egui::Mesh::default();
    let chin_c_idx = chin_mesh.vertices.len() as u32;
    chin_mesh.colored_vertex(chin_centroid, chin_color);
    for p in &chin_contour {
        chin_mesh.colored_vertex(*p, chin_color);
    }
    let cn = chin_contour.len() as u32;
    for j in 0..cn {
        let next = (j + 1) % cn;
        chin_mesh.add_triangle(chin_c_idx, j + 1, next + 1);
    }
    painter.add(egui::Shape::mesh(chin_mesh));
    painter.add(egui::Shape::closed_line(chin_contour, Stroke::new(1.2 * scale, if is_edge { Color32::from_rgb(25, 28, 35) } else { Color32::from_rgb(15, 16, 20) })));

    // 4. PROFUNDIDADE E SOMBRA DE CONTATO (#000000 com 30% de alfa)
    let shadow_color = Color32::from_rgba_unmultiplied(0, 0, 0, 76);
    let left_contact = vec![
        at(226.0, 150.0),
        at(200.0, 168.0),
        at(186.0, 196.0),
        at(182.0, 228.0),
        at(188.0, 256.0),
    ];
    let right_contact = vec![
        at(394.0, 150.0),
        at(420.0, 168.0),
        at(434.0, 196.0),
        at(438.0, 228.0),
        at(432.0, 256.0),
    ];
    let top_contact = vec![
        at(226.0, 150.0),
        at(268.0, 152.0),
        at(310.0, 153.0),
        at(352.0, 152.0),
        at(394.0, 150.0),
    ];
    // Sombra suave difusa (passagem externa 4px com 30% alfa)
    painter.add(egui::Shape::line(left_contact.clone(), Stroke::new(4.0 * scale, shadow_color)));
    painter.add(egui::Shape::line(right_contact.clone(), Stroke::new(4.0 * scale, shadow_color)));
    painter.add(egui::Shape::line(top_contact.clone(), Stroke::new(4.0 * scale, shadow_color)));
    // Borda de contato nítida (passagem interna 1.5px)
    painter.add(egui::Shape::line(left_contact, Stroke::new(1.5 * scale, Color32::from_rgba_unmultiplied(0, 0, 0, 120))));
    painter.add(egui::Shape::line(right_contact, Stroke::new(1.5 * scale, Color32::from_rgba_unmultiplied(0, 0, 0, 120))));
    painter.add(egui::Shape::line(top_contact, Stroke::new(1.5 * scale, Color32::from_rgba_unmultiplied(0, 0, 0, 120))));

    // 5. TOUCHPAD TRAPEZOIDAL COM LIGHTBAR GLOW E COR DINÂMICA
    let pad_pts = vec![
        at(226.0, 56.0),
        at(394.0, 56.0),
        at(383.0, 150.0),
        at(237.0, 150.0),
    ];
    let pad_fill = if i.touchpad { lit.linear_multiply(0.4) } else { pad_color };
    painter.add(egui::Shape::convex_polygon(pad_pts, pad_fill, Stroke::new(1.2 * scale, if is_edge { Color32::from_rgb(50, 55, 68) } else { Color32::from_rgb(70, 76, 88) })));

    // Se for Edge, desenhar sutil monograma geométrico dos botões PlayStation no Touchpad
    if is_edge {
        painter.text(at(310.0, 95.0), Align2::CENTER_CENTER, "△ ○ ✕ □", FontId::new(9.0 * scale, bold()), Color32::from_rgba_unmultiplied(200, 210, 230, 35));
    }

    // Cor dinâmica: Azul Celeste / Ciano (#00D2FF) suave por padrão ou a cor configurada no LED do controle
    let default_cyan = Color32::from_rgb(0, 210, 255); // #00D2FF
    let active_led = if led_color == Color32::from_rgb(0, 0, 0) || led_color == Color32::from_rgb(0, 0, 255) {
        default_cyan
    } else {
        led_color
    };

    // Contorno de LED do Touchpad com cantos arredondados acompanhando a curvatura real
    let mut lightbar_pts = Vec::new();
    lightbar_pts.push(at(237.0, 150.0));
    lightbar_pts.push(at(228.0, 68.0));
    for p in sample_bezier((228.0, 68.0), (226.0, 56.0), (232.0, 56.0), (242.0, 56.0), 6) {
        lightbar_pts.push(at(p.0, p.1));
    }
    lightbar_pts.push(at(378.0, 56.0));
    for p in sample_bezier((378.0, 56.0), (388.0, 56.0), (394.0, 56.0), (392.0, 68.0), 6) {
        lightbar_pts.push(at(p.0, p.1));
    }
    lightbar_pts.push(at(383.0, 150.0));

    // Efeito de glow suave em duas passagens:
    // 1. Linha externa translúcida de 4px com alfa baixo (~65)
    let glow_outer = Color32::from_rgba_unmultiplied(active_led.r(), active_led.g(), active_led.b(), 65);
    painter.add(egui::Shape::line(lightbar_pts.clone(), Stroke::new(4.0 * scale, glow_outer)));
    // 2. Linha central sólida de 1.5px
    painter.add(egui::Shape::line(lightbar_pts, Stroke::new(1.5 * scale, active_led)));

    // Pontos de toque tátil no touchpad
    let pad_left = at(237.0, 56.0).x;
    let pad_top = at(237.0, 56.0).y;
    let pad_w = (394.0 - 226.0) * scale;
    let pad_h = (150.0 - 56.0) * scale;
    for t in i.touch.iter().filter(|t| t.active) {
        let px = pad_left + pad_w * (t.x as f32 / 1920.0);
        let py = pad_top + pad_h * (t.y as f32 / 1080.0);
        painter.circle_stroke(pos2(px, py), 9.0 * scale, Stroke::new(1.5 * scale, led_color));
        painter.circle_filled(pos2(px, py), 4.0 * scale, Color32::WHITE);
    }

    // 6. ANALÓGICOS COM TEXTURA E PROFUNDIDADE 3D
    let draw_stick = |center: egui::Pos2, sx: u8, sy: u8, pressed: bool, label: &str, deadzone_pct: u8| {
        // Base / socket
        painter.circle_filled(center, 36.0 * scale, stick_base);
        painter.circle_stroke(center, 36.0 * scale, Stroke::new(1.4 * scale, Color32::from_rgb(12, 13, 16)));
        painter.circle_filled(center, 30.0 * scale, Color32::from_rgb(10, 11, 14));

        // Feedback visual de Deadzone (Zona Morta Anti-Drift)
        if deadzone_pct > 0 {
            let dz_rad = ((deadzone_pct as f32 / 30.0) * 14.0 * scale + 3.0 * scale).min(30.0 * scale);
            painter.circle_filled(center, dz_rad, Color32::from_rgba_unmultiplied(0, 229, 255, 30));
            painter.circle_stroke(center, dz_rad, Stroke::new(1.0 * scale, Color32::from_rgba_unmultiplied(0, 229, 255, 120)));
        }

        // Deslocamento do stick
        let dx = ((sx as f32 - 128.0) / 128.0) * 11.0 * scale;
        let dy = ((sy as f32 - 128.0) / 128.0) * 11.0 * scale;
        let cap_c = center + vec2(dx, dy);

        // Borda de borracha externa
        painter.circle_filled(cap_c, 21.0 * scale, stick_cap);
        painter.circle_stroke(cap_c, 21.0 * scale, Stroke::new(1.2 * scale, Color32::from_rgb(58, 62, 74)));

        // Anel de textura concêntrica
        painter.circle_stroke(cap_c, 18.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(28, 30, 36)));

        // Textura tátil nos 4 eixos
        for (nx, ny) in [(0.0, -19.5), (19.5, 0.0), (0.0, 19.5), (-19.5, 0.0)] {
            painter.circle_filled(cap_c + vec2(nx, ny) * scale, 1.2 * scale, Color32::from_rgb(70, 75, 90));
        }

        // Depressão côncava central
        let dish_color = if pressed { lit } else { Color32::from_rgb(24, 26, 32) };
        painter.circle_filled(cap_c, 14.0 * scale, dish_color);
        painter.circle_stroke(cap_c, 14.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(16, 17, 22)));

        // Brilho especular sutil
        painter.circle_filled(cap_c - vec2(3.5, 3.5) * scale, 3.5 * scale, Color32::from_rgba_premultiplied(255, 255, 255, 25));

        // Label L3 / R3
        painter.text(cap_c, Align2::CENTER_CENTER, label, FontId::proportional(9.0 * scale), if pressed { Color32::BLACK } else { Color32::WHITE });
    };

    draw_stick(at(240.0, 212.0), i.lx, i.ly, i.l3, "L3", left_deadzone);
    draw_stick(at(380.0, 212.0), i.rx, i.ry, i.r3, "R3", right_deadzone);

    // Edge: Botões de Função Fn diretamente abaixo dos analógicos L3 e R3
    if is_edge {
        let fn_l = Rect::from_center_size(at(240.0, 253.0), vec2(20.0, 10.0) * scale);
        painter.rect(fn_l, 3.0 * scale, Color32::from_rgb(16, 18, 24), Stroke::new(1.0 * scale, cyan_fill), egui::StrokeKind::Inside);
        painter.text(fn_l.center(), Align2::CENTER_CENTER, "Fn", FontId::new(8.0 * scale, bold()), cyan_fill);

        let fn_r = Rect::from_center_size(at(380.0, 253.0), vec2(20.0, 10.0) * scale);
        painter.rect(fn_r, 3.0 * scale, Color32::from_rgb(16, 18, 24), Stroke::new(1.0 * scale, cyan_fill), egui::StrokeKind::Inside);
        painter.text(fn_r.center(), Align2::CENTER_CENTER, "Fn", FontId::new(8.0 * scale, bold()), cyan_fill);

        // Indicadores dos Paddles Traseiros [LB] e [RB] nas bordas externas dos grips
        let paddle_l = Rect::from_center_size(at(48.0, 210.0), vec2(22.0, 36.0) * scale);
        painter.rect(paddle_l, 4.0 * scale, Color32::from_rgba_unmultiplied(0, 229, 255, 25), Stroke::new(1.2 * scale, cyan_fill), egui::StrokeKind::Inside);
        painter.text(paddle_l.center(), Align2::CENTER_CENTER, "LB", FontId::new(9.0 * scale, bold()), cyan_fill);

        let paddle_r = Rect::from_center_size(at(572.0, 210.0), vec2(22.0, 36.0) * scale);
        painter.rect(paddle_r, 4.0 * scale, Color32::from_rgba_unmultiplied(0, 229, 255, 25), Stroke::new(1.2 * scale, cyan_fill), egui::StrokeKind::Inside);
        painter.text(paddle_r.center(), Align2::CENTER_CENTER, "RB", FontId::new(9.0 * scale, bold()), cyan_fill);
    }

    // 7. D-PAD ERGONÔMICO
    painter.circle_filled(at(122.0, 118.0), 38.0 * scale, Color32::from_rgb(20, 22, 28));
    painter.circle_stroke(at(122.0, 118.0), 38.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(35, 38, 48)));

    let dpad_btn = |cx: f32, cy: f32, pressed: bool, glyph_type: u8| {
        let pos = at(cx, cy);
        let size = vec2(20.0, 20.0) * scale;
        let r = Rect::from_center_size(pos, size);
        let fill = if pressed { lit } else { btn_color };
        painter.rect(r, 4.0 * scale, fill, Stroke::new(1.0 * scale, Color32::from_rgb(60, 65, 78)), egui::StrokeKind::Inside);
        let s = 4.0 * scale;
        let pts = match glyph_type {
            0 => vec![pos + vec2(0.0, -s), pos + vec2(s, s), pos + vec2(-s, s)],
            1 => vec![pos + vec2(0.0, s), pos + vec2(s, -s), pos + vec2(-s, -s)],
            2 => vec![pos + vec2(-s, 0.0), pos + vec2(s, s), pos + vec2(s, -s)],
            _ => vec![pos + vec2(s, 0.0), pos + vec2(-s, s), pos + vec2(-s, -s)],
        };
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.4 * scale, if pressed { Color32::WHITE } else { p.faint })));
    };
    dpad_btn(122.0, 94.0, i.up, 0);
    dpad_btn(122.0, 142.0, i.down, 1);
    dpad_btn(98.0, 118.0, i.left, 2);
    dpad_btn(146.0, 118.0, i.right, 3);

    // 8. BOTÕES FACIAIS CRISTALINOS
    painter.circle_filled(at(498.0, 118.0), 38.0 * scale, Color32::from_rgb(20, 22, 28));
    painter.circle_stroke(at(498.0, 118.0), 38.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(35, 38, 48)));

    let face_btn = |cx: f32, cy: f32, pressed: bool, xbox_txt: &str, shape: usize, icon_color: Color32| {
        let pos = at(cx, cy);
        let r = 12.0 * scale;
        painter.circle_filled(pos, r, if pressed { icon_color } else { btn_color });
        painter.circle_stroke(pos, r, Stroke::new(1.0 * scale, Color32::from_rgb(65, 70, 84)));
        if xbox {
            painter.text(pos, Align2::CENTER_CENTER, xbox_txt, FontId::new(11.0 * scale, bold()), if pressed { Color32::BLACK } else { icon_color });
            return;
        }
        let gr = 5.0 * scale;
        let g_color = if pressed { Color32::BLACK } else { icon_color };
        let g_stroke = Stroke::new(1.8 * scale, g_color);
        match shape {
            0 => {
                let pts = vec![pos + vec2(0.0, -gr * 1.1), pos + vec2(gr, gr * 0.8), pos + vec2(-gr, gr * 0.8)];
                painter.add(egui::Shape::closed_line(pts, g_stroke));
            }
            1 => {
                painter.circle_stroke(pos, gr * 0.9, g_stroke);
            }
            2 => {
                painter.line_segment([pos + vec2(-gr, -gr), pos + vec2(gr, gr)], g_stroke);
                painter.line_segment([pos + vec2(-gr, gr), pos + vec2(gr, -gr)], g_stroke);
            }
            _ => {
                painter.rect_stroke(Rect::from_center_size(pos, vec2(gr * 1.6, gr * 1.6)), 0.0, g_stroke, egui::StrokeKind::Middle);
            }
        }
    };
    face_btn(498.0, 92.0, i.triangle, "Y", 0, Color32::from_rgb(0, 230, 118));
    face_btn(524.0, 118.0, i.circle, "B", 1, Color32::from_rgb(255, 23, 68));
    face_btn(498.0, 144.0, i.cross, "A", 2, Color32::from_rgb(0, 229, 255));
    face_btn(472.0, 118.0, i.square, "X", 3, Color32::from_rgb(235, 48, 120));

    // 9. BOTÕES AUXILIARES: CREATE, OPTIONS, PS, MIC, ALTO-FALANTE
    let create_r = Rect::from_center_size(at(218.0, 88.0), vec2(10.0, 18.0) * scale);
    painter.rect(create_r, 4.0 * scale, if i.create { lit } else { btn_color }, Stroke::new(1.0 * scale, Color32::from_rgb(60, 64, 76)), egui::StrokeKind::Inside);
    painter.line_segment([at(216.0, 84.0), at(220.0, 84.0)], Stroke::new(1.0 * scale, Color32::WHITE));
    painter.line_segment([at(215.0, 88.0), at(221.0, 88.0)], Stroke::new(1.0 * scale, Color32::WHITE));
    painter.line_segment([at(216.0, 92.0), at(220.0, 92.0)], Stroke::new(1.0 * scale, Color32::WHITE));

    let options_r = Rect::from_center_size(at(402.0, 88.0), vec2(10.0, 18.0) * scale);
    painter.rect(options_r, 4.0 * scale, if i.options { lit } else { btn_color }, Stroke::new(1.0 * scale, Color32::from_rgb(60, 64, 76)), egui::StrokeKind::Inside);
    painter.line_segment([at(399.0, 84.0), at(405.0, 84.0)], Stroke::new(1.0 * scale, Color32::WHITE));
    painter.line_segment([at(399.0, 88.0), at(405.0, 88.0)], Stroke::new(1.0 * scale, Color32::WHITE));
    painter.line_segment([at(399.0, 92.0), at(405.0, 92.0)], Stroke::new(1.0 * scale, Color32::WHITE));

    // Grade do alto-falante
    for (dx, dy) in [(-6.0, 0.0), (0.0, 0.0), (6.0, 0.0), (-3.0, -3.0), (3.0, -3.0), (-3.0, 3.0), (3.0, 3.0)] {
        painter.circle_filled(at(310.0 + dx, 172.0 + dy), 1.0 * scale, Color32::from_rgb(40, 44, 52));
    }

    // Botão PS
    let ps_c = at(310.0, 192.0);
    painter.circle_filled(ps_c, 11.0 * scale, if i.ps { lit } else { Color32::from_rgb(22, 24, 30) });
    painter.circle_stroke(ps_c, 11.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(50, 54, 64)));
    painter.text(ps_c, Align2::CENTER_CENTER, "PS", FontId::new(9.0 * scale, bold()), if i.ps { Color32::BLACK } else { Color32::WHITE });

    // Botão do Microfone
    let mic_r = Rect::from_center_size(at(310.0, 218.0), vec2(22.0, 10.0) * scale);
    painter.rect(mic_r, 4.0 * scale, if i.mic { lit } else { Color32::from_rgb(24, 26, 32) }, Stroke::new(1.0 * scale, Color32::from_rgb(45, 48, 58)), egui::StrokeKind::Inside);
    let mic_led_color = if i.mic { Color32::from_rgb(255, 152, 0) } else { Color32::from_rgb(40, 44, 52) };
    painter.rect_filled(Rect::from_center_size(at(310.0, 211.0), vec2(10.0, 2.0) * scale), 1.0 * scale, mic_led_color);
}

fn draw_dualshock4(
    ui: &mut Ui,
    i: &InputState,
    xbox: bool,
    p: Palette,
    skin: settings::SkinColors,
    led_color: Color32,
    left_deadzone: u8,
    right_deadzone: u8,
) {
    let avail = ui.available_size();
    let scale = (avail.x / 620.0).min(avail.y / 360.0).clamp(0.35, 1.35);
    let size = vec2(620.0, 360.0) * scale;
    let (rect, _) = ui.allocate_exact_size(vec2(avail.x, size.y), Sense::hover());
    let origin = pos2(rect.center().x - size.x / 2.0, rect.top() + (rect.height() - size.y) * 0.5);
    let at = |x: f32, y: f32| origin + vec2(x, y) * scale;
    let painter = ui.painter();

    let body_color = Color32::from_rgb(skin.body[0], skin.body[1], skin.body[2]);
    let btn_color = Color32::from_rgb(skin.buttons[0], skin.buttons[1], skin.buttons[2]);
    let stick_base = Color32::from_rgb(skin.stick_base[0], skin.stick_base[1], skin.stick_base[2]);
    let stick_cap = Color32::from_rgb(skin.stick_cap[0], skin.stick_cap[1], skin.stick_cap[2]);
    let edge_color = Color32::from_rgb(skin.edge[0], skin.edge[1], skin.edge[2]);
    let pad_color = Color32::from_rgb(skin.touchpad[0], skin.touchpad[1], skin.touchpad[2]);
    let lit = p.accent;
    let idle = Color32::from_rgb(42, 45, 54);
    let cyan_fill = Color32::from_rgb(0, 229, 255);

    // Floor ambient glow
    let glow_center = origin + vec2(size.x * 0.5, size.y * 0.72);
    let rx = size.x * 0.44;
    let ry = size.y * 0.18;
    let glow_pts: Vec<egui::Pos2> = (0..24)
        .map(|idx| {
            let theta = (idx as f32 / 24.0) * std::f32::consts::TAU;
            glow_center + vec2(rx * theta.cos(), ry * theta.sin())
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(
        glow_pts,
        Color32::from_rgba_unmultiplied(0, 150, 255, 18),
        Stroke::NONE,
    ));

    // 1. GATILHOS E OMBROS DS4 (L1/L2 e R1/R2)
    let l2_ratio = i.l2 as f32 / 255.0;
    let l2_dy = l2_ratio * 4.0 * scale;
    let l2_pts = vec![
        at(118.0, 16.0 + l2_dy),
        at(180.0, 14.0 + l2_dy),
        at(184.0, 32.0 + l2_dy),
        at(116.0, 36.0 + l2_dy),
    ];
    painter.add(egui::Shape::convex_polygon(l2_pts.clone(), idle, Stroke::new(1.2 * scale, edge_color)));
    if i.l2 > 0 {
        let l2_fill_w = 62.0 * l2_ratio;
        let l2_fill = vec![
            at(118.0, 16.0 + l2_dy),
            at(118.0 + l2_fill_w, 16.0 + l2_dy),
            at(116.0 + l2_fill_w, 36.0 + l2_dy),
            at(116.0, 36.0 + l2_dy),
        ];
        painter.add(egui::Shape::convex_polygon(l2_fill, cyan_fill.linear_multiply(0.85), Stroke::NONE));
    }
    painter.text(at(149.0, 25.0 + l2_dy), Align2::CENTER_CENTER, format!("L2 {}%", (l2_ratio * 100.0) as u32), FontId::proportional(10.0 * scale), Color32::WHITE);

    let l1_pts = vec![
        at(118.0, 38.0),
        at(186.0, 34.0),
        at(190.0, 50.0),
        at(122.0, 54.0),
    ];
    painter.add(egui::Shape::convex_polygon(l1_pts, if i.l1 { cyan_fill } else { idle }, Stroke::new(1.0 * scale, edge_color)));
    painter.text(at(154.0, 44.0), Align2::CENTER_CENTER, "L1", FontId::proportional(10.0 * scale), if i.l1 { Color32::BLACK } else { Color32::WHITE });

    let r2_ratio = i.r2 as f32 / 255.0;
    let r2_dy = r2_ratio * 4.0 * scale;
    let r2_pts = vec![
        at(440.0, 14.0 + r2_dy),
        at(502.0, 16.0 + r2_dy),
        at(504.0, 36.0 + r2_dy),
        at(436.0, 32.0 + r2_dy),
    ];
    painter.add(egui::Shape::convex_polygon(r2_pts.clone(), idle, Stroke::new(1.2 * scale, edge_color)));
    if i.r2 > 0 {
        let r2_fill_w = 62.0 * r2_ratio;
        let r2_fill = vec![
            at(502.0 - r2_fill_w, 16.0 + r2_dy),
            at(502.0, 16.0 + r2_dy),
            at(504.0, 36.0 + r2_dy),
            at(504.0 - r2_fill_w, 36.0 + r2_dy),
        ];
        painter.add(egui::Shape::convex_polygon(r2_fill, cyan_fill.linear_multiply(0.85), Stroke::NONE));
    }
    painter.text(at(471.0, 25.0 + r2_dy), Align2::CENTER_CENTER, format!("R2 {}%", (r2_ratio * 100.0) as u32), FontId::proportional(10.0 * scale), Color32::WHITE);

    let r1_pts = vec![
        at(434.0, 34.0),
        at(502.0, 38.0),
        at(498.0, 54.0),
        at(430.0, 50.0),
    ];
    painter.add(egui::Shape::convex_polygon(r1_pts, if i.r1 { cyan_fill } else { idle }, Stroke::new(1.0 * scale, edge_color)));
    painter.text(at(466.0, 44.0), Align2::CENTER_CENTER, "R1", FontId::proportional(10.0 * scale), if i.r1 { Color32::BLACK } else { Color32::WHITE });

    // 2. SILHUETA DUALSHOCK 4 (GRIPS CILÍNDRICOS E CONTORNO HORIZONTAL)
    let centroid = at(310.0, 160.0);
    let mut left_half: Vec<(f32, f32)> = Vec::new();
    left_half.push((310.0, 52.0));
    left_half.push((255.0, 52.0));
    left_half.push((205.0, 50.0));
    left_half.push((160.0, 54.0));
    // Curva do ombro
    left_half.extend(sample_bezier((160.0, 54.0), (125.0, 60.0), (95.0, 88.0), (80.0, 130.0), 8));
    // Grip cilíndrico arredondado
    left_half.extend(sample_bezier((80.0, 130.0), (68.0, 180.0), (64.0, 240.0), (68.0, 280.0), 8));
    left_half.extend(sample_bezier((68.0, 280.0), (74.0, 318.0), (96.0, 334.0), (120.0, 334.0), 10));
    left_half.extend(sample_bezier((120.0, 334.0), (142.0, 334.0), (156.0, 312.0), (160.0, 276.0), 10));
    // Curva interna do grip
    left_half.extend(sample_bezier((160.0, 276.0), (168.0, 242.0), (188.0, 222.0), (218.0, 220.0), 8));
    // Transição suave para o centro inferior
    left_half.extend(sample_bezier((218.0, 220.0), (250.0, 252.0), (280.0, 256.0), (310.0, 256.0), 8));

    let mut full_contour: Vec<(f32, f32)> = Vec::with_capacity(left_half.len() * 2);
    full_contour.extend_from_slice(&left_half);
    for pt in left_half.iter().rev().skip(1) {
        if pt.0 == 310.0 && pt.1 == 52.0 {
            continue;
        }
        full_contour.push((620.0 - pt.0, pt.1));
    }
    let body_contour: Vec<egui::Pos2> = full_contour.into_iter().map(|(x, y)| at(x, y)).collect();

    let mut body_mesh = egui::Mesh::default();
    let c_idx = body_mesh.vertices.len() as u32;
    body_mesh.colored_vertex(centroid, body_color);
    for p in &body_contour {
        body_mesh.colored_vertex(*p, body_color);
    }
    let n = body_contour.len() as u32;
    for j in 0..n {
        let next = (j + 1) % n;
        body_mesh.add_triangle(c_idx, j + 1, next + 1);
    }
    painter.add(egui::Shape::mesh(body_mesh));
    painter.add(egui::Shape::closed_line(body_contour, Stroke::new(1.4 * scale, edge_color)));

    // 3. TOP LIGHTBAR TRAPEZOIDAL RGB COM GLOW SUAVE
    let active_led = if led_color == Color32::from_rgb(0, 0, 0) || led_color == Color32::from_rgb(0, 0, 255) {
        Color32::from_rgb(0, 160, 255)
    } else {
        led_color
    };
    let lightbar_poly = vec![
        at(255.0, 44.0),
        at(365.0, 44.0),
        at(355.0, 54.0),
        at(265.0, 54.0),
    ];
    // Glow suave externo
    painter.add(egui::Shape::convex_polygon(
        lightbar_poly.clone(),
        Color32::from_rgba_unmultiplied(active_led.r(), active_led.g(), active_led.b(), 100),
        Stroke::new(5.0 * scale, Color32::from_rgba_unmultiplied(active_led.r(), active_led.g(), active_led.b(), 80)),
    ));
    // Barra sólida central
    painter.add(egui::Shape::convex_polygon(
        lightbar_poly,
        active_led,
        Stroke::new(1.0 * scale, Color32::WHITE),
    ));

    // 4. TOUCHPAD RETANGULAR COM CANTOS CHANFRADOS / ARREDONDADOS
    let pad_r = Rect::from_min_max(at(236.0, 60.0), at(384.0, 142.0));
    let pad_fill = if i.touchpad { lit.linear_multiply(0.4) } else { pad_color };
    painter.rect(pad_r, 6.0 * scale, pad_fill, Stroke::new(1.2 * scale, Color32::from_rgb(60, 65, 78)), egui::StrokeKind::Inside);

    // Fresta sutil de luz LED no topo do touchpad
    painter.line_segment(
        [at(244.0, 63.0), at(376.0, 63.0)],
        Stroke::new(2.0 * scale, active_led),
    );
    // Glow sutil da fresta
    painter.line_segment(
        [at(244.0, 63.0), at(376.0, 63.0)],
        Stroke::new(4.5 * scale, Color32::from_rgba_unmultiplied(active_led.r(), active_led.g(), active_led.b(), 70)),
    );

    // Toques no touchpad
    for t in i.touch.iter().filter(|t| t.active) {
        let px = pad_r.min.x + pad_r.width() * (t.x as f32 / 1920.0);
        let py = pad_r.min.y + pad_r.height() * (t.y as f32 / 1080.0);
        painter.circle_stroke(pos2(px, py), 8.0 * scale, Stroke::new(1.5 * scale, active_led));
        painter.circle_filled(pos2(px, py), 3.5 * scale, Color32::WHITE);
    }

    // Botões Ovais SHARE (à esquerda) e OPTIONS (à direita)
    let share_r = Rect::from_center_size(at(218.0, 94.0), vec2(11.0, 20.0) * scale);
    painter.rect(share_r, 5.0 * scale, if i.create { lit } else { btn_color }, Stroke::new(1.0 * scale, Color32::from_rgb(60, 64, 76)), egui::StrokeKind::Inside);
    painter.text(at(218.0, 78.0), Align2::CENTER_CENTER, "SHARE", FontId::new(7.5 * scale, bold()), p.faint);

    let opt_r = Rect::from_center_size(at(402.0, 94.0), vec2(11.0, 20.0) * scale);
    painter.rect(opt_r, 5.0 * scale, if i.options { lit } else { btn_color }, Stroke::new(1.0 * scale, Color32::from_rgb(60, 64, 76)), egui::StrokeKind::Inside);
    painter.text(at(402.0, 78.0), Align2::CENTER_CENTER, "OPTIONS", FontId::new(7.5 * scale, bold()), p.faint);

    // 5. ANALÓGICOS CÔNCAVOS COM TEXTURA
    let draw_stick = |center: egui::Pos2, sx: u8, sy: u8, pressed: bool, label: &str, deadzone_pct: u8| {
        painter.circle_filled(center, 34.0 * scale, stick_base);
        painter.circle_stroke(center, 34.0 * scale, Stroke::new(1.4 * scale, Color32::from_rgb(12, 13, 16)));
        painter.circle_filled(center, 28.0 * scale, Color32::from_rgb(10, 11, 14));

        if deadzone_pct > 0 {
            let dz_rad = ((deadzone_pct as f32 / 30.0) * 14.0 * scale + 3.0 * scale).min(28.0 * scale);
            painter.circle_filled(center, dz_rad, Color32::from_rgba_unmultiplied(0, 229, 255, 30));
            painter.circle_stroke(center, dz_rad, Stroke::new(1.0 * scale, Color32::from_rgba_unmultiplied(0, 229, 255, 120)));
        }

        let dx = ((sx as f32 - 128.0) / 128.0) * 11.0 * scale;
        let dy = ((sy as f32 - 128.0) / 128.0) * 11.0 * scale;
        let cap_c = center + vec2(dx, dy);

        painter.circle_filled(cap_c, 21.0 * scale, stick_cap);
        painter.circle_stroke(cap_c, 21.0 * scale, Stroke::new(1.2 * scale, Color32::from_rgb(58, 62, 74)));
        painter.circle_stroke(cap_c, 17.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(30, 32, 40)));

        let dish_color = if pressed { lit } else { Color32::from_rgb(22, 24, 30) };
        painter.circle_filled(cap_c, 13.0 * scale, dish_color);
        painter.circle_stroke(cap_c, 13.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(16, 17, 22)));
        painter.text(cap_c, Align2::CENTER_CENTER, label, FontId::proportional(9.0 * scale), if pressed { Color32::BLACK } else { Color32::WHITE });
    };

    draw_stick(at(242.0, 206.0), i.lx, i.ly, i.l3, "L3", left_deadzone);
    draw_stick(at(378.0, 206.0), i.rx, i.ry, i.r3, "R3", right_deadzone);

    // 6. GRADE DO ALTO-FALANTE E BOTÃO PS
    for (dx, dy) in [(-6.0, 0.0), (0.0, 0.0), (6.0, 0.0), (-3.0, -3.0), (3.0, -3.0), (-3.0, 3.0), (3.0, 3.0)] {
        painter.circle_filled(at(310.0 + dx, 168.0 + dy), 1.1 * scale, Color32::from_rgb(35, 38, 48));
    }

    let ps_c = at(310.0, 204.0);
    painter.circle_filled(ps_c, 11.0 * scale, if i.ps { lit } else { Color32::from_rgb(22, 24, 30) });
    painter.circle_stroke(ps_c, 11.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(50, 54, 64)));
    painter.text(ps_c, Align2::CENTER_CENTER, "PS", FontId::new(9.0 * scale, bold()), if i.ps { Color32::BLACK } else { Color32::WHITE });

    // 7. D-PAD DUALSHOCK 4
    painter.circle_filled(at(126.0, 122.0), 38.0 * scale, Color32::from_rgb(20, 22, 28));
    painter.circle_stroke(at(126.0, 122.0), 38.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(35, 38, 48)));

    let dpad_btn = |cx: f32, cy: f32, pressed: bool, glyph_type: u8| {
        let pos = at(cx, cy);
        let size = vec2(20.0, 20.0) * scale;
        let r = Rect::from_center_size(pos, size);
        let fill = if pressed { lit } else { btn_color };
        painter.rect(r, 4.0 * scale, fill, Stroke::new(1.0 * scale, Color32::from_rgb(60, 65, 78)), egui::StrokeKind::Inside);
        let s = 4.0 * scale;
        let pts = match glyph_type {
            0 => vec![pos + vec2(0.0, -s), pos + vec2(s, s), pos + vec2(-s, s)],
            1 => vec![pos + vec2(0.0, s), pos + vec2(s, -s), pos + vec2(-s, -s)],
            2 => vec![pos + vec2(-s, 0.0), pos + vec2(s, s), pos + vec2(s, -s)],
            _ => vec![pos + vec2(s, 0.0), pos + vec2(-s, s), pos + vec2(-s, -s)],
        };
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.4 * scale, if pressed { Color32::WHITE } else { p.faint })));
    };
    dpad_btn(126.0, 98.0, i.up, 0);
    dpad_btn(126.0, 146.0, i.down, 1);
    dpad_btn(102.0, 122.0, i.left, 2);
    dpad_btn(150.0, 122.0, i.right, 3);

    // 8. BOTÕES FACIAIS DUALSHOCK 4
    painter.circle_filled(at(494.0, 122.0), 38.0 * scale, Color32::from_rgb(20, 22, 28));
    painter.circle_stroke(at(494.0, 122.0), 38.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(35, 38, 48)));

    let face_btn = |cx: f32, cy: f32, pressed: bool, xbox_txt: &str, shape: usize, icon_color: Color32| {
        let pos = at(cx, cy);
        let r = 12.0 * scale;
        painter.circle_filled(pos, r, if pressed { icon_color } else { btn_color });
        painter.circle_stroke(pos, r, Stroke::new(1.0 * scale, Color32::from_rgb(65, 70, 84)));
        if xbox {
            painter.text(pos, Align2::CENTER_CENTER, xbox_txt, FontId::new(11.0 * scale, bold()), if pressed { Color32::BLACK } else { icon_color });
            return;
        }
        let gr = 5.0 * scale;
        let g_color = if pressed { Color32::BLACK } else { icon_color };
        let g_stroke = Stroke::new(1.8 * scale, g_color);
        match shape {
            0 => {
                let pts = vec![pos + vec2(0.0, -gr * 1.1), pos + vec2(gr, gr * 0.8), pos + vec2(-gr, gr * 0.8)];
                painter.add(egui::Shape::closed_line(pts, g_stroke));
            }
            1 => {
                painter.circle_stroke(pos, gr * 0.9, g_stroke);
            }
            2 => {
                painter.line_segment([pos + vec2(-gr, -gr), pos + vec2(gr, gr)], g_stroke);
                painter.line_segment([pos + vec2(-gr, gr), pos + vec2(gr, -gr)], g_stroke);
            }
            _ => {
                painter.rect_stroke(Rect::from_center_size(pos, vec2(gr * 1.6, gr * 1.6)), 0.0, g_stroke, egui::StrokeKind::Middle);
            }
        }
    };
    face_btn(494.0, 96.0, i.triangle, "Y", 0, Color32::from_rgb(0, 230, 118));
    face_btn(520.0, 122.0, i.circle, "B", 1, Color32::from_rgb(255, 23, 68));
    face_btn(494.0, 148.0, i.cross, "A", 2, Color32::from_rgb(0, 229, 255));
    face_btn(468.0, 122.0, i.square, "X", 3, Color32::from_rgb(235, 48, 120));
}

fn draw_dualshock3(
    ui: &mut Ui,
    i: &InputState,
    xbox: bool,
    p: Palette,
    skin: settings::SkinColors,
    left_deadzone: u8,
    right_deadzone: u8,
) {
    let avail = ui.available_size();
    let scale = (avail.x / 620.0).min(avail.y / 360.0).clamp(0.35, 1.35);
    let size = vec2(620.0, 360.0) * scale;
    let (rect, _) = ui.allocate_exact_size(vec2(avail.x, size.y), Sense::hover());
    let origin = pos2(rect.center().x - size.x / 2.0, rect.top() + (rect.height() - size.y) * 0.5);
    let at = |x: f32, y: f32| origin + vec2(x, y) * scale;
    let painter = ui.painter();

    let body_color = Color32::from_rgb(skin.body[0], skin.body[1], skin.body[2]);
    let btn_color = Color32::from_rgb(skin.buttons[0], skin.buttons[1], skin.buttons[2]);
    let stick_base = Color32::from_rgb(skin.stick_base[0], skin.stick_base[1], skin.stick_base[2]);
    let edge_color = Color32::from_rgb(skin.edge[0], skin.edge[1], skin.edge[2]);
    let lit = p.accent;
    let idle = Color32::from_rgb(45, 48, 58);
    let cyan_fill = Color32::from_rgb(0, 229, 255);

    // Floor ambient glow
    let glow_center = origin + vec2(size.x * 0.5, size.y * 0.72);
    let rx = size.x * 0.44;
    let ry = size.y * 0.18;
    let glow_pts: Vec<egui::Pos2> = (0..24)
        .map(|idx| {
            let theta = (idx as f32 / 24.0) * std::f32::consts::TAU;
            glow_center + vec2(rx * theta.cos(), ry * theta.sin())
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(
        glow_pts,
        Color32::from_rgba_unmultiplied(255, 30, 30, 16),
        Stroke::NONE,
    ));

    // 1. GATILHOS ESTILO GANCHO CURVO (L1/L2 e R1/R2)
    let l2_ratio = i.l2 as f32 / 255.0;
    let l2_dy = l2_ratio * 4.0 * scale;
    let l2_pts = vec![
        at(122.0, 18.0 + l2_dy),
        at(176.0, 16.0 + l2_dy),
        at(180.0, 36.0 + l2_dy),
        at(124.0, 38.0 + l2_dy),
    ];
    painter.add(egui::Shape::convex_polygon(l2_pts.clone(), idle, Stroke::new(1.2 * scale, edge_color)));
    if i.l2 > 0 {
        let l2_fill_w = 54.0 * l2_ratio;
        let l2_fill = vec![
            at(122.0, 18.0 + l2_dy),
            at(122.0 + l2_fill_w, 18.0 + l2_dy),
            at(124.0 + l2_fill_w, 38.0 + l2_dy),
            at(124.0, 38.0 + l2_dy),
        ];
        painter.add(egui::Shape::convex_polygon(l2_fill, cyan_fill.linear_multiply(0.85), Stroke::NONE));
    }
    painter.text(at(150.0, 27.0 + l2_dy), Align2::CENTER_CENTER, format!("L2 {}%", (l2_ratio * 100.0) as u32), FontId::proportional(10.0 * scale), Color32::WHITE);

    let l1_pts = vec![
        at(124.0, 40.0),
        at(182.0, 38.0),
        at(186.0, 54.0),
        at(126.0, 56.0),
    ];
    painter.add(egui::Shape::convex_polygon(l1_pts, if i.l1 { cyan_fill } else { idle }, Stroke::new(1.0 * scale, edge_color)));
    painter.text(at(154.0, 47.0), Align2::CENTER_CENTER, "L1", FontId::proportional(10.0 * scale), if i.l1 { Color32::BLACK } else { Color32::WHITE });

    let r2_ratio = i.r2 as f32 / 255.0;
    let r2_dy = r2_ratio * 4.0 * scale;
    let r2_pts = vec![
        at(444.0, 16.0 + r2_dy),
        at(498.0, 18.0 + r2_dy),
        at(496.0, 38.0 + r2_dy),
        at(440.0, 36.0 + r2_dy),
    ];
    painter.add(egui::Shape::convex_polygon(r2_pts.clone(), idle, Stroke::new(1.2 * scale, edge_color)));
    if i.r2 > 0 {
        let r2_fill_w = 54.0 * r2_ratio;
        let r2_fill = vec![
            at(498.0 - r2_fill_w, 18.0 + r2_dy),
            at(498.0, 18.0 + r2_dy),
            at(496.0, 38.0 + r2_dy),
            at(496.0 - r2_fill_w, 38.0 + r2_dy),
        ];
        painter.add(egui::Shape::convex_polygon(r2_fill, cyan_fill.linear_multiply(0.85), Stroke::NONE));
    }
    painter.text(at(470.0, 27.0 + r2_dy), Align2::CENTER_CENTER, format!("R2 {}%", (r2_ratio * 100.0) as u32), FontId::proportional(10.0 * scale), Color32::WHITE);

    let r1_pts = vec![
        at(438.0, 38.0),
        at(496.0, 40.0),
        at(494.0, 56.0),
        at(434.0, 54.0),
    ];
    painter.add(egui::Shape::convex_polygon(r1_pts, if i.r1 { cyan_fill } else { idle }, Stroke::new(1.0 * scale, edge_color)));
    painter.text(at(466.0, 47.0), Align2::CENTER_CENTER, "R1", FontId::proportional(10.0 * scale), if i.r1 { Color32::BLACK } else { Color32::WHITE });

    // 2. SILHUETA RETRÔ DUALSHOCK 3 (GRIPS CÔNICOS CURTOS E FACEPLATE SÓLIDA)
    let centroid = at(310.0, 150.0);
    let mut left_half: Vec<(f32, f32)> = Vec::new();
    left_half.push((310.0, 58.0));
    left_half.push((250.0, 58.0));
    left_half.push((200.0, 56.0));
    left_half.push((160.0, 58.0));
    // Curva ergonômica retrô do ombro
    left_half.extend(sample_bezier((160.0, 58.0), (128.0, 62.0), (100.0, 84.0), (88.0, 120.0), 8));
    // Grips cônicos compactos
    left_half.extend(sample_bezier((88.0, 120.0), (78.0, 160.0), (76.0, 210.0), (82.0, 250.0), 8));
    left_half.extend(sample_bezier((82.0, 250.0), (88.0, 280.0), (104.0, 298.0), (122.0, 298.0), 10));
    left_half.extend(sample_bezier((122.0, 298.0), (140.0, 298.0), (152.0, 276.0), (156.0, 246.0), 10));
    // Curva interna retrô
    left_half.extend(sample_bezier((156.0, 246.0), (164.0, 214.0), (185.0, 194.0), (212.0, 192.0), 8));
    left_half.extend(sample_bezier((212.0, 192.0), (245.0, 230.0), (280.0, 234.0), (310.0, 234.0), 8));

    let mut full_contour: Vec<(f32, f32)> = Vec::with_capacity(left_half.len() * 2);
    full_contour.extend_from_slice(&left_half);
    for pt in left_half.iter().rev().skip(1) {
        if pt.0 == 310.0 && pt.1 == 58.0 {
            continue;
        }
        full_contour.push((620.0 - pt.0, pt.1));
    }
    let body_contour: Vec<egui::Pos2> = full_contour.into_iter().map(|(x, y)| at(x, y)).collect();

    let mut body_mesh = egui::Mesh::default();
    let c_idx = body_mesh.vertices.len() as u32;
    body_mesh.colored_vertex(centroid, body_color);
    for p in &body_contour {
        body_mesh.colored_vertex(*p, body_color);
    }
    let n = body_contour.len() as u32;
    for j in 0..n {
        let next = (j + 1) % n;
        body_mesh.add_triangle(c_idx, j + 1, next + 1);
    }
    painter.add(egui::Shape::mesh(body_mesh));
    painter.add(egui::Shape::closed_line(body_contour, Stroke::new(1.4 * scale, edge_color)));

    // 3. 4 LEDS VERMELHOS DE JOGADOR NO TOPO (P1 A P4)
    let leds_box = Rect::from_center_size(at(310.0, 50.0), vec2(70.0, 12.0) * scale);
    painter.rect_filled(leds_box, 2.0 * scale, Color32::from_rgb(18, 20, 24));
    painter.rect_stroke(leds_box, 2.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(38, 42, 50)), egui::StrokeKind::Inside);

    for (dx, slot_idx) in [(-24.0f32, 1), (-8.0, 2), (8.0, 3), (24.0, 4)] {
        let led_c = at(310.0 + dx, 50.0);
        let is_p1 = slot_idx == 1;
        let scarlet_red = Color32::from_rgb(255, 30, 39); // Vermelho Escarlate (#FF1E27)
        let led_color = if is_p1 { scarlet_red } else { Color32::from_rgb(60, 15, 15) };
        if is_p1 {
            // Glow vermelho radiante para o Player 1
            painter.circle_filled(led_c, 5.5 * scale, Color32::from_rgba_unmultiplied(255, 30, 39, 85));
        }
        painter.circle_filled(led_c, 2.4 * scale, led_color);
    }

    // 4. BOTÃO PS CENTRAL EM ALTO RELEVO E BOTÕES HORIZONTAIS SELECT / START
    let ps_c = at(310.0, 140.0);
    // Borda cromada em alto relevo
    painter.circle_filled(ps_c, 14.0 * scale, Color32::from_rgb(180, 185, 200));
    painter.circle_filled(ps_c, 12.5 * scale, if i.ps { lit } else { Color32::from_rgb(22, 24, 30) });
    painter.text(ps_c, Align2::CENTER_CENTER, "PS", FontId::new(10.0 * scale, bold()), if i.ps { Color32::BLACK } else { Color32::WHITE });

    // Botões Pill Horizontais: SELECT e START
    let select_r = Rect::from_center_size(at(245.0, 140.0), vec2(24.0, 10.0) * scale);
    painter.rect(select_r, 4.0 * scale, if i.create { lit } else { btn_color }, Stroke::new(1.0 * scale, Color32::from_rgb(60, 64, 76)), egui::StrokeKind::Inside);
    painter.text(at(245.0, 126.0), Align2::CENTER_CENTER, "SELECT", FontId::new(7.5 * scale, bold()), p.faint);

    let start_r = Rect::from_center_size(at(375.0, 140.0), vec2(24.0, 10.0) * scale);
    painter.rect(start_r, 4.0 * scale, if i.options { lit } else { btn_color }, Stroke::new(1.0 * scale, Color32::from_rgb(60, 64, 76)), egui::StrokeKind::Inside);
    painter.text(at(375.0, 126.0), Align2::CENTER_CENTER, "START", FontId::new(7.5 * scale, bold()), p.faint);

    // 5. ANALÓGICOS COM DOMO CONVEXO (ARREDONDADOS PARA FORA)
    let draw_convex_stick = |center: egui::Pos2, sx: u8, sy: u8, pressed: bool, label: &str, deadzone_pct: u8| {
        painter.circle_filled(center, 34.0 * scale, stick_base);
        painter.circle_stroke(center, 34.0 * scale, Stroke::new(1.4 * scale, Color32::from_rgb(12, 13, 16)));
        painter.circle_filled(center, 28.0 * scale, Color32::from_rgb(10, 11, 14));

        if deadzone_pct > 0 {
            let dz_rad = ((deadzone_pct as f32 / 30.0) * 14.0 * scale + 3.0 * scale).min(28.0 * scale);
            painter.circle_filled(center, dz_rad, Color32::from_rgba_unmultiplied(0, 229, 255, 30));
            painter.circle_stroke(center, dz_rad, Stroke::new(1.0 * scale, Color32::from_rgba_unmultiplied(0, 229, 255, 120)));
        }

        let dx = ((sx as f32 - 128.0) / 128.0) * 11.0 * scale;
        let dy = ((sy as f32 - 128.0) / 128.0) * 11.0 * scale;
        let cap_c = center + vec2(dx, dy);

        // Borda de base do domo
        painter.circle_filled(cap_c, 21.0 * scale, Color32::from_rgb(32, 35, 44));
        painter.circle_stroke(cap_c, 21.0 * scale, Stroke::new(1.2 * scale, Color32::from_rgb(58, 62, 74)));

        // Domo convexo: centro elevado mais claro simulando relevo arredondado esférico
        let dome_color = if pressed { lit } else { Color32::from_rgb(46, 50, 62) };
        painter.circle_filled(cap_c, 16.0 * scale, dome_color);

        // Textura pontilhada concêntrica clássica do analógico PS3
        for ring_idx in 0..8 {
            let theta = (ring_idx as f32 / 8.0) * std::f32::consts::TAU;
            let dot_pos = cap_c + vec2(11.0 * scale * theta.cos(), 11.0 * scale * theta.sin());
            painter.circle_filled(dot_pos, 1.2 * scale, Color32::from_rgb(70, 75, 90));
        }

        // Brilho especular central de domo (luz zenital arredondada)
        painter.circle_filled(cap_c - vec2(2.5, 2.5) * scale, 8.0 * scale, Color32::from_rgba_unmultiplied(255, 255, 255, 30));
        painter.circle_filled(cap_c - vec2(4.0, 4.0) * scale, 3.5 * scale, Color32::from_rgba_unmultiplied(255, 255, 255, 55));

        painter.text(cap_c, Align2::CENTER_CENTER, label, FontId::proportional(9.0 * scale), if pressed { Color32::BLACK } else { Color32::WHITE });
    };

    draw_convex_stick(at(242.0, 192.0), i.lx, i.ly, i.l3, "L3", left_deadzone);
    draw_convex_stick(at(378.0, 192.0), i.rx, i.ry, i.r3, "R3", right_deadzone);

    // 6. D-PAD DUALSHOCK 3
    painter.circle_filled(at(126.0, 124.0), 38.0 * scale, Color32::from_rgb(20, 22, 28));
    painter.circle_stroke(at(126.0, 124.0), 38.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(35, 38, 48)));

    let dpad_btn = |cx: f32, cy: f32, pressed: bool, glyph_type: u8| {
        let pos = at(cx, cy);
        let size = vec2(20.0, 20.0) * scale;
        let r = Rect::from_center_size(pos, size);
        let fill = if pressed { lit } else { btn_color };
        painter.rect(r, 4.0 * scale, fill, Stroke::new(1.0 * scale, Color32::from_rgb(60, 65, 78)), egui::StrokeKind::Inside);
        let s = 4.0 * scale;
        let pts = match glyph_type {
            0 => vec![pos + vec2(0.0, -s), pos + vec2(s, s), pos + vec2(-s, s)],
            1 => vec![pos + vec2(0.0, s), pos + vec2(s, -s), pos + vec2(-s, -s)],
            2 => vec![pos + vec2(-s, 0.0), pos + vec2(s, s), pos + vec2(s, -s)],
            _ => vec![pos + vec2(s, 0.0), pos + vec2(-s, s), pos + vec2(-s, -s)],
        };
        painter.add(egui::Shape::closed_line(pts, Stroke::new(1.4 * scale, if pressed { Color32::WHITE } else { p.faint })));
    };
    dpad_btn(126.0, 100.0, i.up, 0);
    dpad_btn(126.0, 148.0, i.down, 1);
    dpad_btn(102.0, 124.0, i.left, 2);
    dpad_btn(150.0, 124.0, i.right, 3);

    // 7. BOTÕES FACIAIS DUALSHOCK 3
    painter.circle_filled(at(494.0, 124.0), 38.0 * scale, Color32::from_rgb(20, 22, 28));
    painter.circle_stroke(at(494.0, 124.0), 38.0 * scale, Stroke::new(1.0 * scale, Color32::from_rgb(35, 38, 48)));

    let face_btn = |cx: f32, cy: f32, pressed: bool, xbox_txt: &str, shape: usize, icon_color: Color32| {
        let pos = at(cx, cy);
        let r = 12.0 * scale;
        painter.circle_filled(pos, r, if pressed { icon_color } else { btn_color });
        painter.circle_stroke(pos, r, Stroke::new(1.0 * scale, Color32::from_rgb(65, 70, 84)));
        if xbox {
            painter.text(pos, Align2::CENTER_CENTER, xbox_txt, FontId::new(11.0 * scale, bold()), if pressed { Color32::BLACK } else { icon_color });
            return;
        }
        let gr = 5.0 * scale;
        let g_color = if pressed { Color32::BLACK } else { icon_color };
        let g_stroke = Stroke::new(1.8 * scale, g_color);
        match shape {
            0 => {
                let pts = vec![pos + vec2(0.0, -gr * 1.1), pos + vec2(gr, gr * 0.8), pos + vec2(-gr, gr * 0.8)];
                painter.add(egui::Shape::closed_line(pts, g_stroke));
            }
            1 => {
                painter.circle_stroke(pos, gr * 0.9, g_stroke);
            }
            2 => {
                painter.line_segment([pos + vec2(-gr, -gr), pos + vec2(gr, gr)], g_stroke);
                painter.line_segment([pos + vec2(-gr, gr), pos + vec2(gr, -gr)], g_stroke);
            }
            _ => {
                painter.rect_stroke(Rect::from_center_size(pos, vec2(gr * 1.6, gr * 1.6)), 0.0, g_stroke, egui::StrokeKind::Middle);
            }
        }
    };
    face_btn(494.0, 98.0, i.triangle, "Y", 0, Color32::from_rgb(0, 230, 118));
    face_btn(520.0, 124.0, i.circle, "B", 1, Color32::from_rgb(255, 23, 68));
    face_btn(494.0, 150.0, i.cross, "A", 2, Color32::from_rgb(0, 229, 255));
    face_btn(468.0, 124.0, i.square, "X", 3, Color32::from_rgb(235, 48, 120));
}

fn lighten(c: Color32) -> Color32 {
    let mix = |v: u8| 200u8.saturating_add(v / 4);
    Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
}

fn fit_rect(area: Rect, image: Vec2, stretch: Stretch) -> Rect {
    let scale = match stretch {
        Stretch::None => return Rect::from_center_size(area.center(), image),
        Stretch::Fill => return area,
        Stretch::Uniform => (area.width() / image.x).min(area.height() / image.y),
        Stretch::UniformToFill => (area.width() / image.x).max(area.height() / image.y),
    };
    Rect::from_center_size(area.center(), image * scale)
}

fn load_background(ctx: &egui::Context, path: &str, blur: u8) -> Option<egui::TextureHandle> {
    let mut decoded = image::open(path).ok()?;
    if blur > 0 {
        decoded = decoded.blur(blur as f32 / 2.0);
    }
    let rgba = decoded.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(ctx.load_texture("background", color, egui::TextureOptions::LINEAR))
}

fn import_profiles(path: &Path) -> Option<Vec<Profile>> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<Vec<Profile>>(&text).ok().or_else(|| serde_json::from_str::<Profile>(&text).ok().map(|p| vec![p]))
}

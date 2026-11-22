//! Configurações guardadas em disco e perfis de teclado.

use crate::protocol::{AudioMode, MicLed, PlayerBrightness, PlayerLed, TriggerConfig, TriggerPreset};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum ControllerFamily {
    #[default]
    DualSense,
    DualSenseEdge,
    DualShock4,
    DualShock3,
}

impl ControllerFamily {
    #[allow(dead_code)]
    pub const ALL: [ControllerFamily; 4] = [
        ControllerFamily::DualSense,
        ControllerFamily::DualShock4,
        ControllerFamily::DualSenseEdge,
        ControllerFamily::DualShock3,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ControllerFamily::DualSense => "DualSense (PS5)",
            ControllerFamily::DualSenseEdge => "DualSense Edge",
            ControllerFamily::DualShock4 => "DualShock 4 (PS4)",
            ControllerFamily::DualShock3 => "DualShock 3 (PS3)",
        }
    }

    pub fn badge_title(self) -> &'static str {
        match self {
            ControllerFamily::DualSense => "SONY PLAYSTATION 5 WIRELESS CONTROLLER",
            ControllerFamily::DualSenseEdge => "SONY PLAYSTATION 5 EDGE PRO CONTROLLER",
            ControllerFamily::DualShock4 => "SONY PLAYSTATION 4 WIRELESS CONTROLLER",
            ControllerFamily::DualShock3 => "SONY PLAYSTATION 3 WIRELESS CONTROLLER",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Emulation {
    Off,
    #[default]
    Xbox360,
    DualShock4,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum LedMode {
    #[default]
    Static,
    Rainbow,
    Custom,
    /// Sirene: pisca vermelho e azul (recurso novo, não existe no original).
    Police,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum RainbowSpeed {
    Slow,
    #[default]
    Medium,
    Fast,
    Hyper,
}

impl RainbowSpeed {
    pub fn step(self) -> u8 {
        match self {
            RainbowSpeed::Slow => 1,
            RainbowSpeed::Medium => 3,
            RainbowSpeed::Fast => 5,
            RainbowSpeed::Hyper => 7,
        }
    }

    /// Duração de cada passo da sirene do modo Polícia, em milissegundos.
    pub fn police_step_ms(self) -> u64 {
        match self {
            RainbowSpeed::Slow => 140,
            RainbowSpeed::Medium => 90,
            RainbowSpeed::Fast => 60,
            RainbowSpeed::Hyper => 40,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Stretch {
    #[default]
    None,
    Fill,
    Uniform,
    UniformToFill,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum OverlayPos {
    #[default]
    TopRight,
    TopLeft,
    Center,
    BottomRight,
    BottomLeft,
    TopCenter,
    BottomCenter,
    LeftCenter,
    RightCenter,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    PtBr,
    EnUs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum ControllerSkin {
    #[default]
    ClassicWhite,
    MidnightBlack,
    CosmicRed,
    NovaPink,
    StarlightBlue,
    GalacticPurple,
    SpiderEdition,
    Custom,
}

impl ControllerSkin {
    pub const ALL: [ControllerSkin; 8] = [
        ControllerSkin::ClassicWhite,
        ControllerSkin::MidnightBlack,
        ControllerSkin::CosmicRed,
        ControllerSkin::NovaPink,
        ControllerSkin::StarlightBlue,
        ControllerSkin::GalacticPurple,
        ControllerSkin::SpiderEdition,
        ControllerSkin::Custom,
    ];

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            ControllerSkin::ClassicWhite => "Classic White",
            ControllerSkin::MidnightBlack => "Midnight Black",
            ControllerSkin::CosmicRed => "Cosmic Red",
            ControllerSkin::NovaPink => "Nova Pink",
            ControllerSkin::StarlightBlue => "Starlight Blue",
            ControllerSkin::GalacticPurple => "Galactic Purple",
            ControllerSkin::SpiderEdition => "Spider Edition",
            ControllerSkin::Custom => match lang {
                Language::PtBr => "Personalizado",
                Language::EnUs => "Custom",
            },
        }
    }

    pub fn preview_dot(self) -> [u8; 3] {
        match self {
            ControllerSkin::ClassicWhite => [236, 240, 246],
            ControllerSkin::MidnightBlack => [28, 30, 36],
            ControllerSkin::CosmicRed => [175, 22, 54],
            ControllerSkin::NovaPink => [235, 48, 120],
            ControllerSkin::StarlightBlue => [58, 168, 240],
            ControllerSkin::GalacticPurple => [108, 48, 178],
            ControllerSkin::SpiderEdition => [195, 20, 32],
            ControllerSkin::Custom => [0, 229, 255],
        }
    }

    pub fn colors(self, custom_body: [u8; 3], custom_accent: [u8; 3], custom_btn: [u8; 3]) -> SkinColors {
        match self {
            ControllerSkin::ClassicWhite => SkinColors {
                body: [238, 242, 247],
                chin: [18, 20, 26],
                buttons: [44, 48, 58],
                stick_base: [20, 22, 28],
                stick_cap: [36, 40, 48],
                edge: [130, 138, 150],
                touchpad: [230, 234, 240],
            },
            ControllerSkin::MidnightBlack => SkinColors {
                body: [28, 30, 36],
                chin: [14, 15, 18],
                buttons: [42, 45, 54],
                stick_base: [16, 17, 21],
                stick_cap: [34, 37, 44],
                edge: [52, 56, 68],
                touchpad: [32, 34, 42],
            },
            ControllerSkin::CosmicRed => SkinColors {
                body: [175, 22, 54],
                chin: [22, 20, 24],
                buttons: [48, 40, 46],
                stick_base: [22, 20, 25],
                stick_cap: [38, 33, 40],
                edge: [120, 14, 36],
                touchpad: [155, 18, 46],
            },
            ControllerSkin::NovaPink => SkinColors {
                body: [235, 48, 120],
                chin: [24, 20, 26],
                buttons: [52, 42, 52],
                stick_base: [24, 20, 28],
                stick_cap: [40, 34, 44],
                edge: [180, 28, 86],
                touchpad: [215, 38, 105],
            },
            ControllerSkin::StarlightBlue => SkinColors {
                body: [58, 168, 240],
                chin: [18, 24, 32],
                buttons: [40, 48, 60],
                stick_base: [20, 25, 34],
                stick_cap: [34, 42, 54],
                edge: [35, 120, 185],
                touchpad: [48, 148, 218],
            },
            ControllerSkin::GalacticPurple => SkinColors {
                body: [108, 48, 178],
                chin: [22, 18, 30],
                buttons: [48, 40, 58],
                stick_base: [22, 18, 32],
                stick_cap: [38, 32, 48],
                edge: [76, 28, 130],
                touchpad: [96, 40, 160],
            },
            ControllerSkin::SpiderEdition => SkinColors {
                body: [195, 20, 32],
                chin: [12, 12, 16],
                buttons: [24, 24, 28],
                stick_base: [14, 14, 18],
                stick_cap: [28, 28, 34],
                edge: [36, 36, 42],
                touchpad: [18, 18, 22],
            },
            ControllerSkin::Custom => SkinColors {
                body: custom_body,
                chin: custom_accent,
                buttons: custom_btn,
                stick_base: [custom_accent[0].saturating_sub(6), custom_accent[1].saturating_sub(6), custom_accent[2].saturating_sub(6)],
                stick_cap: [custom_btn[0].saturating_add(10), custom_btn[1].saturating_add(10), custom_btn[2].saturating_add(10)],
                edge: [100, 108, 120],
                touchpad: [custom_body[0].saturating_sub(12), custom_body[1].saturating_sub(12), custom_body[2].saturating_sub(12)],
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SkinColors {
    pub body: [u8; 3],
    pub chin: [u8; 3],
    pub buttons: [u8; 3],
    pub stick_base: [u8; 3],
    pub stick_cap: [u8; 3],
    pub edge: [u8; 3],
    pub touchpad: [u8; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub setup_complete: bool,
    pub language: Language,
    pub minimize_to_tray: bool,
    pub start_with_system: bool,
    pub start_minimized: bool,
    pub emulation: Emulation,
    pub hide_controller: bool,
    pub use_xbox_labels: bool,
    pub skin: ControllerSkin,
    pub custom_skin_body: [u8; 3],
    pub custom_skin_accent: [u8; 3],
    pub custom_skin_button: [u8; 3],
    pub controller_color: u8,
    pub sync_button_colors: bool,
    pub dark_mode: bool,
    pub border_color: bool,
    pub border_rgba: [u8; 4],
    pub auto_connect: bool,
    pub search_until_connected: bool,
    pub steam_coexistence_mode: bool,
    pub disable_vibration: bool,
    pub allow_incoming_vibration: bool,
    pub motor_strength: u8,
    pub background: u8,
    pub custom_background: bool,
    pub custom_background_path: String,
    pub custom_background_stretch: Stretch,
    pub custom_background_blur: u8,
    pub led_mode: LedMode,
    pub led_custom: [u8; 3],
    pub led_color_index: usize,
    pub led_brightness: u8,
    pub rainbow_speed: RainbowSpeed,
    pub mic_led: MicLed,
    pub flash_while_charging: bool,
    pub player_custom: [bool; 5],
    pub player_led: PlayerLed,
    pub player_brightness: PlayerBrightness,
    pub lightshow_on_connect: bool,
    pub audio_enabled: bool,
    pub audio_mode: AudioMode,
    pub speaker_volume: u8,
    pub headset_volume: u8,
    pub mic_volume: u8,
    pub udp_listen: bool,
    pub udp_port: u16,
    pub load_last_trigger: bool,
    pub left_threshold: u8,
    pub right_threshold: u8,
    pub mic_up_game_bar: bool,
    pub touchpad_mouse: bool,
    pub touch_scroll_speed: u8,
    pub touch_invert_scroll: bool,
    pub touch_normal_sens: u8,
    pub touch_slow_sens: u8,
    pub touch_fast_sens: u8,
    pub touch_slow_button: String,
    pub touch_fast_button: String,
    pub touch_right_click_button: String,
    pub touch_left_hold_button: String,
    pub overlay_pos: OverlayPos,
    pub overlay_offset: [i32; 4],
    pub last_left: TriggerConfig,
    pub last_right: TriggerConfig,
    pub left_stick_deadzone: u8,
    pub right_stick_deadzone: u8,
    pub game_profiles: Vec<GameProfile>,
    pub controller_family: ControllerFamily,
    pub selected_player: usize,
    pub player_controllers: [ControllerFamily; 4],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            setup_complete: false,
            language: Language::PtBr,
            minimize_to_tray: false,
            start_with_system: true,
            start_minimized: false,
            emulation: Emulation::Xbox360,
            hide_controller: false,
            use_xbox_labels: false,
            skin: ControllerSkin::ClassicWhite,
            custom_skin_body: [238, 242, 247],
            custom_skin_accent: [18, 20, 26],
            custom_skin_button: [44, 48, 58],
            controller_color: 0,
            sync_button_colors: true,
            dark_mode: true,
            border_color: false,
            border_rgba: [0, 0, 0, 60],
            auto_connect: true,
            search_until_connected: true,
            steam_coexistence_mode: true,
            disable_vibration: false,
            allow_incoming_vibration: false,
            motor_strength: 7,
            background: 8,
            custom_background: false,
            custom_background_path: String::new(),
            custom_background_stretch: Stretch::None,
            custom_background_blur: 0,
            led_mode: LedMode::Static,
            led_custom: [0, 0, 255],
            led_color_index: 0,
            led_brightness: 75,
            rainbow_speed: RainbowSpeed::Medium,
            mic_led: MicLed::On,
            flash_while_charging: true,
            player_custom: [true, false, true, false, true],
            player_led: PlayerLed::BatteryLevel,
            player_brightness: PlayerBrightness::High,
            lightshow_on_connect: false,
            audio_enabled: false,
            audio_mode: AudioMode::Speaker,
            speaker_volume: 100,
            headset_volume: 100,
            mic_volume: 64,
            udp_listen: true,
            udp_port: 6969,
            load_last_trigger: true,
            left_threshold: 0,
            right_threshold: 0,
            mic_up_game_bar: true,
            touchpad_mouse: true,
            touch_scroll_speed: 5,
            touch_invert_scroll: false,
            touch_normal_sens: 90,
            touch_slow_sens: 20,
            touch_fast_sens: 200,
            touch_slow_button: "L2".into(),
            touch_fast_button: "R2".into(),
            touch_right_click_button: "R1".into(),
            touch_left_hold_button: "L1".into(),
            overlay_pos: OverlayPos::TopRight,
            overlay_offset: [0; 4],
            last_left: TriggerConfig::default(),
            last_right: TriggerConfig::default(),
            left_stick_deadzone: 5,
            right_stick_deadzone: 5,
            game_profiles: default_game_profiles(),
            controller_family: ControllerFamily::DualSense,
            selected_player: 0,
            player_controllers: [
                ControllerFamily::DualSense,
                ControllerFamily::DualShock4,
                ControllerFamily::DualSenseEdge,
                ControllerFamily::DualShock3,
            ],
        }
    }
}

/// Nome das teclas em cada botão. Os nomes dos campos seguem o formato de exportação de perfis.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
#[allow(non_snake_case)]
pub struct KeyMap {
    pub L2: String,
    pub L1: String,
    pub UP: String,
    pub LEFT: String,
    pub DOWN: String,
    pub RIGHT: String,
    pub START: String,
    pub SELECT: String,
    pub TOUCHPAD: String,
    pub PSBUTTON: String,
    pub MIC: String,
    pub L3: String,
    pub R3: String,
    pub R2: String,
    pub R1: String,
    pub TRIANGLE: String,
    pub CIRCLE: String,
    pub XBUTTON: String,
    pub SQUARE: String,
}

impl Default for KeyMap {
    fn default() -> Self {
        let none = || "None".to_string();
        Self {
            L2: none(),
            L1: none(),
            UP: none(),
            LEFT: none(),
            DOWN: none(),
            RIGHT: none(),
            START: none(),
            SELECT: none(),
            TOUCHPAD: none(),
            PSBUTTON: none(),
            MIC: none(),
            L3: none(),
            R3: none(),
            R2: none(),
            R1: none(),
            TRIANGLE: none(),
            CIRCLE: none(),
            XBUTTON: none(),
            SQUARE: none(),
        }
    }
}

impl KeyMap {
    pub fn entries_mut(&mut self) -> [(&'static str, &mut String); 19] {
        [
            ("L2", &mut self.L2),
            ("L1", &mut self.L1),
            ("UP", &mut self.UP),
            ("LEFT", &mut self.LEFT),
            ("DOWN", &mut self.DOWN),
            ("RIGHT", &mut self.RIGHT),
            ("START", &mut self.START),
            ("SELECT", &mut self.SELECT),
            ("TOUCHPAD", &mut self.TOUCHPAD),
            ("PS", &mut self.PSBUTTON),
            ("MIC", &mut self.MIC),
            ("L3", &mut self.L3),
            ("R3", &mut self.R3),
            ("R2", &mut self.R2),
            ("R1", &mut self.R1),
            ("TRIANGLE", &mut self.TRIANGLE),
            ("CIRCLE", &mut self.CIRCLE),
            ("CROSS", &mut self.XBUTTON),
            ("SQUARE", &mut self.SQUARE),
        ]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
#[allow(non_snake_case)]
pub struct Profile {
    pub ProfileName: String,
    pub DelayNumber: i32,
    pub Sense2Key_buttons_List: Vec<KeyMap>,
}

impl Default for Profile {
    fn default() -> Self {
        Self { ProfileName: String::new(), DelayNumber: 64, Sense2Key_buttons_List: vec![KeyMap::default()] }
    }
}

impl Profile {
    pub fn keys_mut(&mut self) -> &mut KeyMap {
        if self.Sense2Key_buttons_List.is_empty() {
            self.Sense2Key_buttons_List.push(KeyMap::default());
        }
        &mut self.Sense2Key_buttons_List[0]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameProfile {
    pub name: String,
    pub exe_name: String, // ex: "Warzone.exe" ou "forza.exe"
    pub exe_path: String,
    pub preset: TriggerPreset, // HairTrigger, AbsBraking, MachineGun, CompoundBow, CustomStudio
    pub emulation: Emulation,  // Xbox360, DualShock4 ou Off
    pub led_color: [u8; 3],
}

impl Default for GameProfile {
    fn default() -> Self {
        Self {
            name: String::new(),
            exe_name: String::new(),
            exe_path: String::new(),
            preset: TriggerPreset::HairTrigger,
            emulation: Emulation::Xbox360,
            led_color: [0, 229, 255],
        }
    }
}

pub type GameEntry = GameProfile;

pub fn default_game_profiles() -> Vec<GameProfile> {
    vec![
        GameProfile {
            name: "Call of Duty: Warzone".into(),
            exe_name: "Warzone.exe".into(),
            exe_path: String::new(),
            preset: TriggerPreset::HairTrigger,
            emulation: Emulation::Xbox360,
            led_color: [0, 229, 255],
        },
        GameProfile {
            name: "Forza Horizon 5".into(),
            exe_name: "ForzaHorizon5.exe".into(),
            exe_path: String::new(),
            preset: TriggerPreset::AbsBraking,
            emulation: Emulation::Xbox360,
            led_color: [255, 152, 0],
        },
        GameProfile {
            name: "Cyberpunk 2077".into(),
            exe_name: "Cyberpunk2077.exe".into(),
            exe_path: String::new(),
            preset: TriggerPreset::MachineGun,
            emulation: Emulation::Xbox360,
            led_color: [255, 23, 68],
        },
    ]
}

pub fn config_dir() -> PathBuf {
    let dir = dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("SenseDeck");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn load_json<T: for<'a> Deserialize<'a> + Default>(name: &str) -> T {
    std::fs::read_to_string(config_dir().join(name))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn save_json<T: Serialize>(name: &str, value: &T) {
    if let Ok(text) = serde_json::to_string_pretty(value) {
        let _ = std::fs::write(config_dir().join(name), text);
    }
}

pub fn load_settings() -> Settings {
    load_json("settings.json")
}
pub fn save_settings(s: &Settings) {
    save_json("settings.json", s);
}
pub fn load_profiles() -> Vec<Profile> {
    load_json("profiles.json")
}
pub fn save_profiles(p: &[Profile]) {
    save_json("profiles.json", &p);
}
pub fn load_games() -> Vec<GameProfile> {
    let games: Vec<GameProfile> = load_json("games.json");
    if games.is_empty() {
        default_game_profiles()
    } else {
        games
    }
}
pub fn save_games(g: &[GameProfile]) {
    save_json("games.json", &g);
}

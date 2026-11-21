//! Comunicação com o controle: efeitos de gatilho, relatórios de saída (USB e Bluetooth)
//! e leitura dos relatórios de entrada. Os valores estão descritos em MECHANICS.md.

use serde::{Deserialize, Serialize};

pub const VENDOR_ID: u16 = 0x054C;
pub const PRODUCT_ID: u16 = 3302;

// Product IDs (PIDs) oficiais da Sony Interactive Entertainment
pub const PID_DUALSENSE: u16 = 0x0CE6;
pub const PID_DUALSENSE_EDGE: u16 = 0x0DF2;
pub const PID_DUALSHOCK4_V1: u16 = 0x05C4;
pub const PID_DUALSHOCK4_V2: u16 = 0x09CC;
pub const PID_DUALSHOCK3: u16 = 0x0268;

pub fn family_from_pid(pid: u16) -> Option<crate::settings::ControllerFamily> {
    match pid {
        PID_DUALSENSE => Some(crate::settings::ControllerFamily::DualSense),
        PID_DUALSENSE_EDGE => Some(crate::settings::ControllerFamily::DualSenseEdge),
        PID_DUALSHOCK4_V1 | PID_DUALSHOCK4_V2 => Some(crate::settings::ControllerFamily::DualShock4),
        PID_DUALSHOCK3 => Some(crate::settings::ControllerFamily::DualShock3),
        _ => None,
    }
}

pub fn is_sony_controller(vendor_id: u16, product_id: u16) -> bool {
    vendor_id == VENDOR_ID && (product_id == PRODUCT_ID || family_from_pid(product_id).is_some())
}

const USB_REPORT_LEN: usize = 48;
const BT_REPORT_LEN: usize = 78;
const BT_CRC_OFFSET: usize = 74;
const BT_CRC_PREFIX: u8 = 162;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum TriggerMode {
    #[default]
    Normal,
    GameCube,
    VerySoft,
    Soft,
    Hard,
    VeryHard,
    Hardest,
    Rigid,
    VibrateTrigger,
    Choppy,
    Medium,
    VibrateTriggerPulse,
    CustomTriggerValue,
    Resistance,
    Bow,
    Galloping,
    SemiAutomaticGun,
    AutomaticGun,
    Machine,
    VibrateTrigger10,
    Calibrate,
}

impl TriggerMode {
    /// Ordem do protocolo UDP e do arquivo de texto.
    pub const WIRE_ORDER: [TriggerMode; 19] = [
        TriggerMode::Normal,
        TriggerMode::GameCube,
        TriggerMode::VerySoft,
        TriggerMode::Soft,
        TriggerMode::Hard,
        TriggerMode::VeryHard,
        TriggerMode::Hardest,
        TriggerMode::Rigid,
        TriggerMode::VibrateTrigger,
        TriggerMode::Choppy,
        TriggerMode::Medium,
        TriggerMode::VibrateTriggerPulse,
        TriggerMode::CustomTriggerValue,
        TriggerMode::Resistance,
        TriggerMode::Bow,
        TriggerMode::Galloping,
        TriggerMode::SemiAutomaticGun,
        TriggerMode::AutomaticGun,
        TriggerMode::Machine,
    ];

    pub fn wire_name(self) -> &'static str {
        match self {
            TriggerMode::Normal => "Normal",
            TriggerMode::GameCube => "GameCube",
            TriggerMode::VerySoft => "VerySoft",
            TriggerMode::Soft => "Soft",
            TriggerMode::Hard => "Hard",
            TriggerMode::VeryHard => "VeryHard",
            TriggerMode::Hardest => "Hardest",
            TriggerMode::Rigid => "Rigid",
            TriggerMode::VibrateTrigger => "VibrateTrigger",
            TriggerMode::Choppy => "Choppy",
            TriggerMode::Medium => "Medium",
            TriggerMode::VibrateTriggerPulse => "VibrateTriggerPulse",
            TriggerMode::CustomTriggerValue => "CustomTriggerValue",
            TriggerMode::Resistance => "Resistance",
            TriggerMode::Bow => "Bow",
            TriggerMode::Galloping => "Galloping",
            TriggerMode::SemiAutomaticGun => "SemiAutomaticGun",
            TriggerMode::AutomaticGun => "AutomaticGun",
            TriggerMode::Machine => "Machine",
            TriggerMode::VibrateTrigger10 => "VibrateTrigger10",
            TriggerMode::Calibrate => "Calibrate",
        }
    }
}

/// Byte de tipo de cada submodo de "Valores personalizados", na ordem da lista.
pub const CUSTOM_MODE_BYTES: [u8; 17] = [0, 1, 33, 5, 37, 2, 34, 6, 38, 6, 38, 6, 38, 39, 39, 39, 39];

pub const CUSTOM_MODE_NAMES: [&str; 17] = [
    "OFF",
    "Rigid",
    "Rigid A",
    "Rigid B",
    "Rigid AB",
    "Pulse",
    "Pulse A",
    "Pulse B",
    "Pulse AB",
    "VibrateResistance",
    "VibrateResistance A",
    "VibrateResistance B",
    "VibrateResistance AB",
    "VibratePulse",
    "VibratePulse A",
    "VibratePulse B",
    "VibratePulse AB",
];

const RAW_GAMECUBE: [u8; 8] = [2, 144, 160, 255, 0, 0, 0, 0];
const RAW_VIBRATE_PULSE: [u8; 8] = [39, 37, 35, 6, 39, 33, 35, 34];
const RAW_CHOPPY: [u8; 8] = [33, 2, 39, 33, 0, 39, 38, 2];
const RAW_MEDIUM: [u8; 8] = [34, 35, 1, 6, 6, 1, 33, 1];

const VIBRATE_TRIGGER_BASE: u64 = 71_776_119_077_928_998;
const VIBRATE_TRIGGER_10HZ: u64 = 792_352_059_457_208_358;

fn word(value: i32) -> u64 {
    value as u32 as u64
}

/// Bloco de 11 bytes que descreve o efeito de um gatilho.
pub type TriggerBlock = [u8; 11];

fn block_from_word(value: u64) -> TriggerBlock {
    let b = value.to_le_bytes();
    let mut out = [0u8; 11];
    out[..7].copy_from_slice(&b[..7]);
    out[9] = b[7];
    out
}

fn block_from_raw(values: [u8; 8]) -> TriggerBlock {
    let mut out = [0u8; 11];
    out[..7].copy_from_slice(&values[..7]);
    out[9] = values[7];
    out
}

fn reset_block() -> TriggerBlock {
    let mut out = [0u8; 11];
    out[0] = 5;
    out
}

fn zones(start: u8, end: u8) -> u16 {
    (1u16 << start) | (1u16 << end)
}

fn zoned_strength(start: u8, strength: u8) -> (u16, u32) {
    let level = (strength - 1) as u32 & 7;
    let mut active = 0u16;
    let mut strengths = 0u32;
    for i in start..10 {
        strengths |= level << (3 * i as u32);
        active |= 1 << i;
    }
    (active, strengths)
}

fn resistance(start: u8, force: u8) -> Option<TriggerBlock> {
    if start > 9 || force > 8 {
        return None;
    }
    if force == 0 {
        return Some(reset_block());
    }
    let (active, s) = zoned_strength(start, force);
    let mut b = [0u8; 11];
    b[0] = 0x21;
    b[1..3].copy_from_slice(&active.to_le_bytes());
    b[3..7].copy_from_slice(&s.to_le_bytes());
    Some(b)
}

fn bow(start: u8, end: u8, force: u8, snap: u8) -> Option<TriggerBlock> {
    if start > 8 || end > 8 || start >= end || force > 8 || snap > 8 {
        return None;
    }
    if end == 0 || force == 0 || snap == 0 {
        return Some(reset_block());
    }
    let pair = ((force - 1) & 7) as u16 | (((snap - 1) & 7) as u16) << 3;
    let mut b = [0u8; 11];
    b[0] = 0x22;
    b[1..3].copy_from_slice(&zones(start, end).to_le_bytes());
    b[3..5].copy_from_slice(&pair.to_le_bytes());
    Some(b)
}

fn galloping(start: u8, end: u8, first: u8, second: u8, freq: u8) -> Option<TriggerBlock> {
    if start > 8 || end > 9 || start >= end || second > 7 || first > 6 || first >= second {
        return None;
    }
    if freq == 0 {
        return Some(reset_block());
    }
    let mut b = [0u8; 11];
    b[0] = 0x23;
    b[1..3].copy_from_slice(&zones(start, end).to_le_bytes());
    b[3] = (second & 7) | ((first & 7) << 3);
    b[4] = freq;
    Some(b)
}

fn semi_automatic(start: u8, end: u8, force: u8) -> Option<TriggerBlock> {
    if !(2..=7).contains(&start) || end > 8 || end <= start || force > 8 {
        return None;
    }
    if force == 0 {
        return Some(reset_block());
    }
    let mut b = [0u8; 11];
    b[0] = 0x25;
    b[1..3].copy_from_slice(&zones(start, end).to_le_bytes());
    b[3] = force - 1;
    Some(b)
}

fn automatic(start: u8, strength: u8, freq: u8) -> Option<TriggerBlock> {
    if start > 9 || strength > 8 {
        return None;
    }
    if strength == 0 || freq == 0 {
        return Some(reset_block());
    }
    let (active, s) = zoned_strength(start, strength);
    let mut b = [0u8; 11];
    b[0] = 0x26;
    b[1..3].copy_from_slice(&active.to_le_bytes());
    b[3..7].copy_from_slice(&s.to_le_bytes());
    b[9] = freq;
    Some(b)
}

fn machine(start: u8, end: u8, a: u8, b_strength: u8, freq: u8, period: u8) -> Option<TriggerBlock> {
    if start > 8 || end > 9 || end <= start || a > 7 || b_strength > 7 {
        return None;
    }
    if freq == 0 {
        return Some(reset_block());
    }
    let mut b = [0u8; 11];
    b[0] = 0x27;
    b[1..3].copy_from_slice(&zones(start, end).to_le_bytes());
    b[3] = (a & 7) | ((b_strength & 7) << 3);
    b[4] = freq;
    b[5] = period;
    Some(b)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TriggerConfig {
    pub mode: TriggerMode,
    pub vibrate_intensity: u8,
    pub custom_mode: u8,
    pub custom_forces: [u8; 7],
    pub resistance: [u8; 2],
    pub bow: [u8; 4],
    pub galloping: [u8; 5],
    pub semi: [u8; 3],
    pub auto_gun: [u8; 3],
    pub machine: [u8; 6],
}

impl Default for TriggerConfig {
    fn default() -> Self {
        Self {
            mode: TriggerMode::Normal,
            vibrate_intensity: 1,
            custom_mode: 0,
            custom_forces: [0; 7],
            resistance: [0, 8],
            bow: [0, 8, 8, 8],
            galloping: [0, 9, 2, 6, 10],
            semi: [2, 7, 8],
            auto_gun: [0, 8, 10],
            machine: [0, 9, 7, 7, 10, 0],
        }
    }
}

impl TriggerConfig {
    pub fn block(&self) -> TriggerBlock {
        let built = match self.mode {
            TriggerMode::Normal => Some(block_from_word(0)),
            TriggerMode::GameCube => Some(block_from_raw(RAW_GAMECUBE)),
            TriggerMode::VerySoft => Some(block_from_word(word(-6_258_686))),
            TriggerMode::Soft => Some(block_from_word(word(-6_273_790))),
            TriggerMode::Hard => Some(block_from_word(word(-6_283_262))),
            TriggerMode::VeryHard => Some(block_from_word(word(-6_287_358))),
            TriggerMode::Hardest => Some(block_from_word(word(-65_534))),
            TriggerMode::Rigid => Some(block_from_word(16_711_682)),
            TriggerMode::Calibrate => Some(block_from_word(word(-65_284))),
            TriggerMode::VibrateTrigger10 => Some(block_from_word(VIBRATE_TRIGGER_10HZ)),
            TriggerMode::VibrateTrigger => {
                Some(block_from_word((self.vibrate_intensity as u64) << 56 | VIBRATE_TRIGGER_BASE))
            }
            TriggerMode::VibrateTriggerPulse => Some(block_from_raw(RAW_VIBRATE_PULSE)),
            TriggerMode::Choppy => Some(block_from_raw(RAW_CHOPPY)),
            TriggerMode::Medium => Some(block_from_raw(RAW_MEDIUM)),
            TriggerMode::CustomTriggerValue => {
                let f = self.custom_forces;
                let kind = CUSTOM_MODE_BYTES[(self.custom_mode as usize).min(16)];
                Some(block_from_raw([kind, f[0], f[1], f[2], f[3], f[4], f[5], f[6]]))
            }
            TriggerMode::Resistance => resistance(self.resistance[0], self.resistance[1]),
            TriggerMode::Bow => bow(self.bow[0], self.bow[1], self.bow[2], self.bow[3]),
            TriggerMode::Galloping => {
                let g = self.galloping;
                galloping(g[0], g[1], g[2], g[3], g[4])
            }
            TriggerMode::SemiAutomaticGun => semi_automatic(self.semi[0], self.semi[1], self.semi[2]),
            TriggerMode::AutomaticGun => automatic(self.auto_gun[0], self.auto_gun[1], self.auto_gun[2]),
            TriggerMode::Machine => {
                let m = self.machine;
                machine(m[0], m[1], m[2], m[3], m[4], m[5])
            }
        };
        built.unwrap_or([0; 11])
    }
}

/// Presets de gatilho em 1 clique para jogos de alta performance e simulação.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum TriggerPreset {
    HairTrigger,
    AbsBraking,
    MachineGun,
    CompoundBow,
    CustomStudio,
}

impl TriggerPreset {
    pub const ALL: [TriggerPreset; 5] = [
        TriggerPreset::HairTrigger,
        TriggerPreset::AbsBraking,
        TriggerPreset::MachineGun,
        TriggerPreset::CompoundBow,
        TriggerPreset::CustomStudio,
    ];

    pub fn title(self) -> &'static str {
        match self {
            TriggerPreset::HairTrigger => "Hair Trigger",
            TriggerPreset::AbsBraking => "ABS Braking",
            TriggerPreset::MachineGun => "Mechanical Machine Gun",
            TriggerPreset::CompoundBow => "Compound Bow",
            TriggerPreset::CustomStudio => "Custom Studio",
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            TriggerPreset::HairTrigger => "FPS COMPETITIVO",
            TriggerPreset::AbsBraking => "SIMULADOR DE CORRIDA",
            TriggerPreset::MachineGun => "TÁTICO / RECUO PESADO",
            TriggerPreset::CompoundBow => "AÇÃO & RPG",
            TriggerPreset::CustomStudio => "PRO TUNING SUITE",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            TriggerPreset::HairTrigger => "Resistência rígida imediata no 1º milímetro para disparo ultra-rápido (Warzone, Apex, Valorant).",
            TriggerPreset::AbsBraking => "Pulso tátil de vibração contínuo ao ultrapassar 70% de curso, simulando travamento de freio em corrida.",
            TriggerPreset::MachineGun => "Efeito de recuo repetitivo contínuo com alta frequência ao manter o gatilho pressionado.",
            TriggerPreset::CompoundBow => "Resistência elástica progressiva culminando em um ponto de liberação súbita (snap).",
            TriggerPreset::CustomStudio => "Modo avançado para entusiastas ajustarem tipo de efeito, força inicial, força final e frequência.",
        }
    }

    pub fn to_config(self) -> TriggerConfig {
        match self {
            TriggerPreset::HairTrigger => TriggerConfig {
                mode: TriggerMode::Resistance,
                resistance: [0, 8],
                ..TriggerConfig::default()
            },
            TriggerPreset::AbsBraking => TriggerConfig {
                mode: TriggerMode::AutomaticGun,
                auto_gun: [7, 8, 12],
                ..TriggerConfig::default()
            },
            TriggerPreset::MachineGun => TriggerConfig {
                mode: TriggerMode::Machine,
                machine: [0, 9, 7, 7, 10, 0],
                ..TriggerConfig::default()
            },
            TriggerPreset::CompoundBow => TriggerConfig {
                mode: TriggerMode::Bow,
                bow: [0, 8, 8, 8],
                ..TriggerConfig::default()
            },
            TriggerPreset::CustomStudio => TriggerConfig {
                mode: TriggerMode::Normal,
                ..TriggerConfig::default()
            },
        }
    }
}

impl TriggerConfig {
    pub fn matching_preset(&self) -> Option<TriggerPreset> {
        if self.mode == TriggerMode::Resistance && self.resistance == [0, 8] {
            Some(TriggerPreset::HairTrigger)
        } else if self.mode == TriggerMode::AutomaticGun && self.auto_gun == [7, 8, 12] {
            Some(TriggerPreset::AbsBraking)
        } else if self.mode == TriggerMode::Machine && self.machine == [0, 9, 7, 7, 10, 0] {
            Some(TriggerPreset::MachineGun)
        } else if self.mode == TriggerMode::Bow && self.bow == [0, 8, 8, 8] {
            Some(TriggerPreset::CompoundBow)
        } else if self.mode == TriggerMode::Normal {
            Some(TriggerPreset::CustomStudio)
        } else {
            None
        }
    }
}

/// Aplica filtro matemático de Deadzone (Zona Morta) e calibração anti-drift aos analógicos.
/// Se a distância radial ao centro (128, 128) for menor que o limiar (0–30%), fixa em (128, 128).
/// Além do limiar, a saída é reescalonada suavemente para resposta contínua e sem degraus.
pub fn apply_stick_deadzone(x: u8, y: u8, deadzone_pct: u8) -> (u8, u8) {
    if deadzone_pct == 0 {
        return (x, y);
    }
    let fx = x as f32 - 128.0;
    let fy = y as f32 - 128.0;
    let dist = (fx * fx + fy * fy).sqrt();
    let threshold = (deadzone_pct.min(30) as f32 / 100.0) * 128.0;
    if dist <= threshold {
        return (128, 128);
    }
    let max_dist = 128.0;
    let scaled_dist = ((dist - threshold) / (max_dist - threshold)).clamp(0.0, 1.0) * max_dist;
    let factor = scaled_dist / dist;
    let out_x = (128.0 + fx * factor).round().clamp(0.0, 255.0) as u8;
    let out_y = (128.0 + fy * factor).round().clamp(0.0, 255.0) as u8;
    (out_x, out_y)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum MicLed {
    Off,
    #[default]
    On,
    Pulse,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum PlayerLed {
    One,
    Two,
    Three,
    Four,
    Five,
    AllOn,
    AllOff,
    Custom,
    #[default]
    BatteryLevel,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum PlayerBrightness {
    Medium,
    Low,
    #[default]
    High,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum AudioMode {
    #[default]
    Speaker,
    Headset,
    Both,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioOutput {
    pub enabled: bool,
    pub mode: AudioMode,
    pub speaker_volume: u8,
    pub headset_volume: u8,
    pub mic_volume: u8,
}

/// Tudo o que é enviado ao controle.
#[derive(Clone, Debug, PartialEq)]
pub struct OutputState {
    pub left_motor: u8,
    pub right_motor: u8,
    pub led: [u8; 3],
    pub led_brightness: u8,
    pub mic: MicLed,
    pub player: PlayerLed,
    pub player_custom: [bool; 5],
    pub player_brightness: PlayerBrightness,
    pub left: TriggerConfig,
    pub right: TriggerConfig,
    pub disable_vibration: bool,
    pub allow_incoming_vibration: bool,
    pub motor_strength: u8,
    pub audio: AudioOutput,
}

impl Default for OutputState {
    fn default() -> Self {
        Self {
            left_motor: 0,
            right_motor: 0,
            led: [0, 0, 255],
            led_brightness: 75,
            mic: MicLed::On,
            player: PlayerLed::BatteryLevel,
            player_custom: [true, false, true, false, true],
            player_brightness: PlayerBrightness::High,
            left: TriggerConfig::default(),
            right: TriggerConfig::default(),
            disable_vibration: false,
            allow_incoming_vibration: false,
            motor_strength: 7,
            audio: AudioOutput {
                enabled: false,
                mode: AudioMode::Speaker,
                speaker_volume: 100,
                headset_volume: 100,
                mic_volume: 64,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Connection {
    Usb,
    Bluetooth,
}

fn crc_update(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    crc
}

/// CRC-32 padrão precedido do byte 0xA2, exigido nos relatórios Bluetooth.
fn bluetooth_crc(data: &[u8]) -> u32 {
    !crc_update(crc_update(0xFFFF_FFFF, &[BT_CRC_PREFIX]), data)
}

fn player_bits(state: &OutputState, battery_bits: u8) -> u8 {
    match state.player {
        PlayerLed::One => 1,
        PlayerLed::Two => 2,
        PlayerLed::Three => 4,
        PlayerLed::Four => 8,
        PlayerLed::Five => 16,
        PlayerLed::AllOn => 255,
        PlayerLed::AllOff => 0,
        PlayerLed::Custom => {
            let c = state.player_custom;
            (c[0] as u8) | (c[1] as u8) << 1 | (c[2] as u8) << 2 | (c[3] as u8) << 3 | (c[4] as u8) << 4 | 32
        }
        PlayerLed::BatteryLevel => battery_bits | 32,
    }
}

fn scale(value: u8, percent: u8) -> u8 {
    (value as f64 * percent as f64 / 100.0).round().clamp(0.0, 255.0) as u8
}

fn speaker_byte(volume: u8) -> u8 {
    let level = volume as f64 * -41.0 / 100.0 + 41.0;
    let raw = (41.0 - level + 61.0) as u8;
    if raw == 61 { 0 } else { raw }
}

fn headset_byte(volume: u8) -> u8 {
    let level = volume as f64 * -127.0 / 100.0;
    ((-level) as u8).wrapping_add(30)
}

/// Monta o relatório de saída completo diretamente no buffer fornecido (zero alocação).
pub fn build_output_into(conn: Connection, state: &OutputState, battery_bits: u8, out: &mut [u8]) -> usize {
    let bt = conn == Connection::Bluetooth;
    let len = if bt { BT_REPORT_LEN } else { USB_REPORT_LEN };
    assert!(out.len() >= len);
    out[..len].fill(0);
    let o = usize::from(bt);
    if bt {
        out[0] = 49;
        out[1] = 2;
    } else {
        out[0] = 2;
    }

    let motors_active = state.left_motor != 0 || state.right_motor != 0;
    let vibrate = !state.disable_vibration || (state.allow_incoming_vibration && motors_active);
    let audio = !bt && state.audio.enabled;

    let (f1, f2) = match (audio, vibrate) {
        (true, true) => (255, 215),
        (true, false) => (252, 215),
        (false, true) => (15, 85),
        (false, false) => (12, 21),
    };
    out[1 + o] = f1;
    out[2 + o] = f2;

    if vibrate {
        if bt {
            out[4] = state.right_motor;
            out[5] = state.left_motor;
        } else {
            out[3] = state.left_motor;
            out[4] = state.right_motor;
        }
    }

    if audio {
        let a = &state.audio;
        let (flags, speaker, headset) = match a.mode {
            AudioMode::Speaker => (124, true, false),
            AudioMode::Headset => (76, false, true),
            AudioMode::Both => (108, true, true),
        };
        if headset {
            out[5] = headset_byte(a.headset_volume);
        }
        if speaker {
            out[6] = speaker_byte(a.speaker_volume);
        }
        out[7] = a.mic_volume;
        out[8] = flags;
        out[38] = (out[38] & 248) | 5;
    }

    out[9 + o] = match state.mic {
        MicLed::Off => 0,
        MicLed::On => 1,
        MicLed::Pulse => 2,
    };

    out[11 + o..22 + o].copy_from_slice(&state.right.block());
    out[22 + o..33 + o].copy_from_slice(&state.left.block());

    out[37 + o] = 7 - state.motor_strength.min(7);
    out[39 + o] = 3;
    out[42 + o] = 2;
    out[43 + o] = match state.player_brightness {
        PlayerBrightness::Medium => 1,
        PlayerBrightness::Low => 2,
        PlayerBrightness::High => 0,
    };
    out[44 + o] = player_bits(state, battery_bits);
    out[45 + o] = scale(state.led[0], state.led_brightness);
    out[46 + o] = scale(state.led[1], state.led_brightness);
    out[47 + o] = scale(state.led[2], state.led_brightness);

    if bt {
        let crc = bluetooth_crc(&out[..BT_CRC_OFFSET]);
        out[BT_CRC_OFFSET..BT_CRC_OFFSET + 4].copy_from_slice(&crc.to_le_bytes());
    }
    len
}

/// Monta o relatório de saída completo para o tipo de conexão.
pub fn build_output(conn: Connection, state: &OutputState, battery_bits: u8) -> Vec<u8> {
    let bt = conn == Connection::Bluetooth;
    let len = if bt { BT_REPORT_LEN } else { USB_REPORT_LEN };
    let mut r = vec![0u8; len];
    build_output_into(conn, state, battery_bits, &mut r);
    r
}

/// Quantos LEDs de jogador acendem para o nível de bateria.
pub fn battery_bits(level: u8) -> u8 {
    match level {
        0..=20 => 1,
        21..=40 => 3,
        41..=60 => 7,
        61..=80 => 15,
        _ => 31,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    pub active: bool,
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InputState {
    pub lx: u8,
    pub ly: u8,
    pub rx: u8,
    pub ry: u8,
    pub l2: u8,
    pub r2: u8,
    pub cross: bool,
    pub circle: bool,
    pub square: bool,
    pub triangle: bool,
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub l1: bool,
    pub r1: bool,
    pub l3: bool,
    pub r3: bool,
    pub create: bool,
    pub options: bool,
    pub ps: bool,
    pub touchpad: bool,
    pub mic: bool,
    pub touch: [Touch; 2],
    pub battery: u8,
    pub charging: bool,
    pub gyro: [i16; 3],
    pub accel: [i16; 3],
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            lx: 128,
            ly: 128,
            rx: 128,
            ry: 128,
            l2: 0,
            r2: 0,
            cross: false,
            circle: false,
            square: false,
            triangle: false,
            up: false,
            down: false,
            left: false,
            right: false,
            l1: false,
            r1: false,
            l3: false,
            r3: false,
            create: false,
            options: false,
            ps: false,
            touchpad: false,
            mic: false,
            touch: [Touch::default(); 2],
            battery: 0,
            charging: false,
            gyro: [0; 3],
            accel: [0; 3],
        }
    }
}

fn read_i16(data: &[u8], at: usize) -> i16 {
    i16::from_le_bytes([data[at], data[at + 1]])
}

/// Interpreta um relatório de entrada completo. Devolve `None` para relatórios curtos.
pub fn parse_input(data: &[u8], left_threshold: u8, right_threshold: u8) -> Option<InputState> {
    let bt = data.len() >= BT_REPORT_LEN || data.first() == Some(&0x31);
    let o = usize::from(bt);
    if data.len() < 56 + o {
        return None;
    }
    let dpad = data[8 + o] & 15;
    let face = data[8 + o];
    let shoulder = data[9 + o];
    let extra = data[10 + o];
    let battery_byte = data[53 + o];

    let touch_at = |base: usize| Touch {
        active: data[base] >> 7 == 0,
        x: data[base + 1] as u16 | ((data[base + 2] & 15) as u16) << 8,
        y: ((data[base + 2] & 240) >> 4) as u16 | (data[base + 3] as u16) << 4,
    };

    Some(InputState {
        lx: data[1 + o],
        ly: data[2 + o],
        rx: data[3 + o],
        ry: data[4 + o],
        l2: remap_trigger(data[5 + o], left_threshold),
        r2: remap_trigger(data[6 + o], right_threshold),
        triangle: face & 128 != 0,
        circle: face & 64 != 0,
        cross: face & 32 != 0,
        square: face & 16 != 0,
        up: matches!(dpad, 0 | 1 | 7),
        right: matches!(dpad, 1..=3),
        down: matches!(dpad, 3..=5),
        left: matches!(dpad, 5..=7),
        r3: shoulder & 128 != 0,
        l3: shoulder & 64 != 0,
        options: shoulder & 32 != 0,
        create: shoulder & 16 != 0,
        r1: shoulder & 2 != 0,
        l1: shoulder & 1 != 0,
        ps: extra & 1 != 0,
        touchpad: extra & 2 != 0,
        mic: extra & 4 != 0,
        touch: [touch_at(33 + o), touch_at(37 + o)],
        battery: (battery_byte & 15).saturating_mul(10).min(100),
        // Como no original, só o relatório Bluetooth marca "carregando"; em USB fica desligado.
        charging: bt && (battery_byte & 240) >> 4 == 1,
        gyro: [read_i16(data, 16 + o), read_i16(data, 18 + o), read_i16(data, 20 + o)],
        accel: [read_i16(data, 22 + o), read_i16(data, 24 + o), read_i16(data, 26 + o)],
    })
}

/// Aplica o limiar: abaixo dele o gatilho vale 0, acima dele a faixa é reescalada para 0..255.
fn remap_trigger(value: u8, threshold: u8) -> u8 {
    if value < threshold {
        return 0;
    }
    if threshold == 255 {
        return value;
    }
    let scaled = (value as f32 - threshold as f32) * 255.0 / (255.0 - threshold as f32);
    scaled.clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_the_original_seed() {
        // O original guarda o estado depois de 0xA2 já invertido: 0xEADA2D49.
        assert_eq!(!crc_update(0xFFFF_FFFF, &[BT_CRC_PREFIX]), 0xEADA_2D49);
        // CRC-32 de 0xA2 + "123456789", calculado à parte.
        assert_eq!(bluetooth_crc(b"123456789"), crc_check_value());
    }

    fn crc_check_value() -> u32 {
        !crc_update(0xFFFF_FFFF, b"\xA2123456789")
    }

    #[test]
    fn usb_report_has_expected_layout() {
        let mut s = OutputState { led: [10, 20, 30], led_brightness: 100, ..OutputState::default() };
        s.right.mode = TriggerMode::Resistance;
        s.right.resistance = [0, 8];
        let r = build_output(Connection::Usb, &s, 0);
        assert_eq!(r.len(), 48);
        assert_eq!(r[0], 2);
        assert_eq!((r[1], r[2]), (15, 85));
        assert_eq!(r[11], 0x21);
        assert_eq!(&r[45..48], &[10, 20, 30]);
        assert_eq!(r[37], 0);
    }

    #[test]
    fn bluetooth_report_is_offset_and_signed() {
        let s = OutputState::default();
        let r = build_output(Connection::Bluetooth, &s, 0);
        assert_eq!(r.len(), 78);
        assert_eq!((r[0], r[1]), (49, 2));
        assert_eq!(&r[74..78], &bluetooth_crc(&r[..74]).to_le_bytes());
    }

    #[test]
    fn trigger_effects_follow_their_limits() {
        assert_eq!(semi_automatic(1, 5, 3), None);
        assert_eq!(bow(5, 2, 1, 1), None);
        let m = machine(0, 9, 1, 2, 10, 1).unwrap();
        assert_eq!(m[0], 0x27);
        assert_eq!(m[4], 10);
        assert_eq!(m[5], 1);
        assert_eq!(resistance(0, 0).unwrap()[0], 5);
    }

    #[test]
    fn input_parsing_reads_buttons_and_touch() {
        let mut data = vec![0u8; 64];
        data[0] = 1;
        data[1] = 200;
        data[8] = 0x20 | 8;
        data[9] = 2;
        data[33] = 0x80;
        data[37] = 0x05;
        data[38] = 0x34;
        data[39] = 0x12;
        data[40] = 0x56;
        data[53] = 0x18;
        let input = parse_input(&data, 0, 0).unwrap();
        assert_eq!(input.lx, 200);
        assert!(input.cross && input.r1 && !input.up);
        assert!(!input.touch[0].active);
        assert!(input.touch[1].active);
        assert_eq!(input.touch[1].x, 0x234);
        assert_eq!(input.touch[1].y, 0x561);
        assert_eq!(input.battery, 80);
    }

    #[test]
    fn threshold_cuts_low_values() {
        assert_eq!(remap_trigger(10, 50), 0);
        assert_eq!(remap_trigger(255, 50), 255);
        assert_eq!(remap_trigger(100, 0), 100);
    }

    #[test]
    fn claim_5_trigger_presets_generate_valid_hid_reports() {
        for preset in TriggerPreset::ALL {
            let mut state = OutputState::default();
            state.left = preset.to_config();
            state.right = preset.to_config();

            // USB Report validation
            let usb = build_output(Connection::Usb, &state, 15);
            assert_eq!(usb.len(), USB_REPORT_LEN, "Preset {:?} deve ter {} bytes USB", preset, USB_REPORT_LEN);
            assert_eq!(usb[0], 2, "Report ID USB deve ser 2");
            assert_eq!(usb[11..22], state.right.block(), "Bloco de gatilho direito corrompido em USB");
            assert_eq!(usb[22..33], state.left.block(), "Bloco de gatilho esquerdo corrompido em USB");

            // Bluetooth Report validation
            let bt = build_output(Connection::Bluetooth, &state, 15);
            assert_eq!(bt.len(), BT_REPORT_LEN, "Preset {:?} deve ter {} bytes BT", preset, BT_REPORT_LEN);
            assert_eq!((bt[0], bt[1]), (49, 2), "Report ID BT deve ser [49, 2]");
            assert_eq!(bt[12..23], state.right.block(), "Bloco de gatilho direito corrompido em BT");
            assert_eq!(bt[23..34], state.left.block(), "Bloco de gatilho esquerdo corrompido em BT");

            // Validar CRC Bluetooth
            let expected_crc = bluetooth_crc(&bt[..BT_CRC_OFFSET]);
            let actual_crc = u32::from_le_bytes([bt[74], bt[75], bt[76], bt[77]]);
            assert_eq!(actual_crc, expected_crc, "Preset {:?} gerou CRC BT inválido", preset);
        }
    }

    #[test]
    fn claim_6_deadzone_filter_removes_drift() {
        // Drift próximo ao centro (130, 126) com 5% de deadzone deve zerar em (128, 128)
        let (x, y) = apply_stick_deadzone(130, 126, 5);
        assert_eq!((x, y), (128, 128), "Pequeno drift deve ser eliminado");

        // Analógico no centro absoluto
        let (cx, cy) = apply_stick_deadzone(128, 128, 5);
        assert_eq!((cx, cy), (128, 128));

        // Analógico no extremo (255, 128) deve alcançar o valor máximo
        let (ex, ey) = apply_stick_deadzone(255, 128, 5);
        assert_eq!((ex, ey), (255, 128), "Deflexão total deve atingir o limite");
    }
}

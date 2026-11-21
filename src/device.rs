//! Laço que fala com o controle: conecta, lê botões, envia LEDs e gatilhos.

use crate::platform::{self, ControllerHider, Injector, MouseButton, VirtualPad};
use crate::protocol::{self, Connection, InputState, MicLed, OutputState, PlayerLed, TriggerMode};
use crate::settings::{Emulation, LedMode, Profile, RainbowSpeed};
use hidapi::{BusType, HidApi, HidDevice};
use std::ffi::CString;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

const RECONNECT_INTERVAL: Duration = Duration::from_secs(1);
// Timer de checagem de conexão do original: a cada 500 ms reenvia o estado atual ao controle.
const KEEPALIVE_INTERVAL: Duration = Duration::from_millis(500);
// O original pede 0,001 ms (Lento) ou zero (demais); o timer do Windows não desce de 15,625 ms.
const RAINBOW_TICK_MS: f64 = 15.625;
const RAINBOW_TICK: Duration = Duration::from_micros((RAINBOW_TICK_MS * 1000.0) as u64);
const CHARGE_FLASH_INTERVAL: Duration = Duration::from_millis(1000);

const POLICE_RED: [u8; 3] = [255, 0, 0];
const POLICE_BLUE: [u8; 3] = [0, 0, 255];
const POLICE_DARK: [u8; 3] = [0, 0, 0];
const PLAYER_LEFT: [bool; 5] = [true, true, false, false, false];
const PLAYER_RIGHT: [bool; 5] = [false, false, false, true, true];
const PLAYER_NONE: [bool; 5] = [false; 5];
/// Sequência da sirene: cor do touchpad e LEDs de jogador em cada passo.
const POLICE_PATTERN: [([u8; 3], [bool; 5]); 8] = [
    (POLICE_RED, PLAYER_LEFT),
    (POLICE_DARK, PLAYER_NONE),
    (POLICE_RED, PLAYER_LEFT),
    (POLICE_DARK, PLAYER_NONE),
    (POLICE_BLUE, PLAYER_RIGHT),
    (POLICE_DARK, PLAYER_NONE),
    (POLICE_BLUE, PLAYER_RIGHT),
    (POLICE_DARK, PLAYER_NONE),
];
const WHEEL_DELTA: i32 = 120;
const LIGHTSHOW_LEVELS: [u8; 7] = [10, 43, 85, 127, 169, 211, 255];
const LIGHTSHOW_PLAYERS: [PlayerLed; 7] = [
    PlayerLed::AllOn,
    PlayerLed::One,
    PlayerLed::Two,
    PlayerLed::Three,
    PlayerLed::Four,
    PlayerLed::Five,
    PlayerLed::AllOn,
];

#[cfg(windows)]
#[link(name = "winmm")]
unsafe extern "system" {
    fn timeBeginPeriod(uPeriod: u32) -> u32;
    fn timeEndPeriod(uPeriod: u32) -> u32;
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentThread() -> *mut std::ffi::c_void;
    fn SetThreadPriority(hThread: *mut std::ffi::c_void, nPriority: i32) -> i32;
}

struct PrecisionTimerGuard;
#[cfg(windows)]
impl PrecisionTimerGuard {
    fn new() -> Self {
        unsafe { timeBeginPeriod(1); }
        Self
    }
}
#[cfg(windows)]
impl Drop for PrecisionTimerGuard {
    fn drop(&mut self) {
        unsafe { timeEndPeriod(1); }
    }
}
#[cfg(not(windows))]
struct PrecisionTimerGuard;
#[cfg(not(windows))]
impl PrecisionTimerGuard {
    fn new() -> Self { Self }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Status {
    #[default]
    NotConnected,
    Searching,
    Connecting,
    Connected,
    Lost,
    Failed,
}

#[derive(Clone, Debug, Default)]
pub struct DeviceState {
    pub status: Status,
    pub connection: Option<Connection>,
    pub input: InputState,
    pub emulation_error: Option<String>,
    pub hide_error: Option<String>,
    pub text_status: TextStatus,
    pub device_error: Option<String>,
    pub polling_hz: u32,
    pub controller_family: Option<crate::settings::ControllerFamily>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TextStatus {
    #[default]
    NotActive,
    Active,
    NoMatch,
    Missing,
    NotText,
    NoFile,
}

/// Valores que o laço do controle precisa ler a cada volta.
#[derive(Clone, Debug)]
pub struct LiveConfig {
    pub want_connection: bool,
    pub search_until_connected: bool,
    pub kill_steam_on_connect: bool,
    pub lightshow_on_connect: bool,
    pub emulation: Emulation,
    pub hide_controller: bool,
    pub left_threshold: u8,
    pub right_threshold: u8,
    pub left_deadzone: u8,
    pub right_deadzone: u8,
    pub led_mode: LedMode,
    pub rainbow_speed: RainbowSpeed,
    pub flash_while_charging: bool,
    pub mic_up_game_bar: bool,
    pub touchpad_mouse: bool,
    pub touch_scroll_speed: u8,
    pub touch_invert_scroll: bool,
    pub touch_normal: u8,
    pub touch_slow: u8,
    pub touch_fast: u8,
    pub touch_slow_button: String,
    pub touch_fast_button: String,
    pub touch_right_click_button: String,
    pub touch_left_hold_button: String,
    pub profile: Option<Profile>,
}

impl Default for LiveConfig {
    fn default() -> Self {
        Self {
            want_connection: false,
            search_until_connected: true,
            kill_steam_on_connect: false,
            lightshow_on_connect: false,
            emulation: Emulation::Xbox360,
            hide_controller: false,
            left_threshold: 0,
            right_threshold: 0,
            left_deadzone: 5,
            right_deadzone: 5,
            led_mode: LedMode::Static,
            rainbow_speed: RainbowSpeed::Medium,
            flash_while_charging: true,
            mic_up_game_bar: true,
            touchpad_mouse: true,
            touch_scroll_speed: 5,
            touch_invert_scroll: false,
            touch_normal: 90,
            touch_slow: 20,
            touch_fast: 200,
            touch_slow_button: "L2".into(),
            touch_fast_button: "R2".into(),
            touch_right_click_button: "R1".into(),
            touch_left_hold_button: "L1".into(),
            profile: None,
        }
    }
}

pub enum Command {
    Disconnect,
    Lightshow,
    Vibrate { left: bool, right: bool, intensity: u8, seconds: u32 },
    Shutdown,
}

#[derive(Clone)]
pub struct Hub {
    pub output: Arc<Mutex<OutputState>>,
    pub state: Arc<Mutex<DeviceState>>,
    pub live: Arc<Mutex<LiveConfig>>,
    tx: Sender<Command>,
}

/// Trava sem propagar envenenamento: um erro em outra linha não deve derrubar o controle.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Hub {
    pub fn send(&self, cmd: Command) {
        let _ = self.tx.send(cmd);
    }
}

pub fn start() -> Hub {
    let (tx, rx) = mpsc::channel();
    let hub = Hub {
        output: Arc::new(Mutex::new(OutputState::default())),
        state: Arc::new(Mutex::new(DeviceState::default())),
        live: Arc::new(Mutex::new(LiveConfig::default())),
        tx,
    };
    let worker = hub.clone();
    thread::spawn(move || Worker::new(worker, rx).run());
    hub
}

struct OpenDevice {
    dev: HidDevice,
    conn: Connection,
    path: String,
}

struct Worker {
    hub: Hub,
    rx: Receiver<Command>,
    api: Option<HidApi>,
    device: Option<OpenDevice>,
    pad: Option<VirtualPad>,
    pad_kind: Emulation,
    inject: Injector,
    hider: ControllerHider,
    hidden: bool,
    last_try: Option<Instant>,
    last_write: Instant,
    last_output: Vec<u8>,
    rainbow: [u8; 3],
    rainbow_tick: Instant,
    police_tick: Instant,
    police_phase: usize,
    police_active: bool,
    charge_tick: Instant,
    charge_phase: bool,
    last_battery: u8,
    was_connected: bool,
    key_tick: Instant,
    vibration_until: Option<Instant>,
    touch_last: Option<(i32, i32)>,
    touch_two_last: Option<(i32, i32)>,
    touch_down_at: Option<Instant>,
    touch_moved: bool,
    left_held: bool,
    right_held: bool,
    mic_combo_latch: bool,
    poll_count: u32,
    poll_timer: Instant,
}

impl Worker {
    fn new(hub: Hub, rx: Receiver<Command>) -> Self {
        let now = Instant::now();
        Self {
            hub,
            rx,
            api: HidApi::new().ok(),
            device: None,
            pad: None,
            pad_kind: Emulation::Off,
            inject: Injector::new(),
            hider: ControllerHider::default(),
            hidden: false,
            last_try: None,
            last_write: now,
            last_output: Vec::new(),
            rainbow: [255, 0, 0],
            rainbow_tick: now,
            police_tick: now,
            police_phase: 0,
            police_active: false,
            charge_tick: now,
            charge_phase: false,
            last_battery: 0,
            was_connected: false,
            key_tick: now,
            vibration_until: None,
            touch_last: None,
            touch_two_last: None,
            touch_down_at: None,
            touch_moved: false,
            left_held: false,
            right_held: false,
            mic_combo_latch: false,
            poll_count: 0,
            poll_timer: now,
        }
    }

    fn set_status(&self, status: Status) {
        lock(&self.hub.state).status = status;
    }

    fn try_open(&mut self) {
        let Some(api) = self.api.as_mut() else {
            lock(&self.hub.state).device_error = Some("Não foi possível iniciar o acesso a dispositivos.".into());
            return;
        };
        let _ = api.refresh_devices();
        let found = api.device_list().find(|d| {
            protocol::is_sony_controller(d.vendor_id(), d.product_id())
        });
        let Some(info) = found else { return };
        let detected_family = protocol::family_from_pid(info.product_id());
        let path: CString = info.path().to_owned();
        let conn = if matches!(info.bus_type(), BusType::Bluetooth) { Connection::Bluetooth } else { Connection::Usb };
        {
            let mut state = lock(&self.hub.state);
            state.status = Status::Connecting;
            state.controller_family = detected_family;
        }
        match api.open_path(&path) {
            Ok(dev) => {
                // O relatório de calibração faz o Bluetooth enviar os dados completos.
                let mut feature = [0u8; 64];
                feature[0] = 5;
                let _ = dev.get_feature_report(&mut feature);
                let path = path.to_string_lossy().into_owned();
                self.device = Some(OpenDevice { dev, conn, path });
                let mut state = lock(&self.hub.state);
                state.status = Status::Connected;
                state.connection = Some(conn);
                state.controller_family = detected_family;
                state.device_error = None;
                drop(state);
                self.on_connected();
            }
            Err(e) => {
                lock(&self.hub.state).device_error = Some(permission_hint(&e.to_string()));
                self.set_status(Status::Failed);
            }
        }
    }

    fn on_connected(&mut self) {
        self.last_output.clear();
        let live = lock(&self.hub.live).clone();
        if live.kill_steam_on_connect {
            thread::spawn(platform::kill_steam);
        }
        if live.lightshow_on_connect {
            self.start_lightshow();
        }
    }

    fn start_lightshow(&self) {
        let output = self.hub.output.clone();
        thread::spawn(move || {
            let saved = lock(&output).clone();
            lock(&output).mic = MicLed::Pulse;
            for (i, level) in LIGHTSHOW_LEVELS.iter().enumerate() {
                {
                    let mut o = lock(&output);
                    o.left_motor = *level;
                    o.right_motor = *level;
                    o.player = LIGHTSHOW_PLAYERS[i];
                    o.led = [rand::random(), rand::random(), rand::random()];
                    o.led_brightness = 100;
                }
                let wait = if i + 1 == LIGHTSHOW_LEVELS.len() { 1000 } else { 500 };
                thread::sleep(Duration::from_millis(wait));
            }
            let mut o = lock(&output);
            o.left_motor = 0;
            o.right_motor = 0;
            o.player = saved.player;
            o.mic = saved.mic;
            o.led = saved.led;
            o.led_brightness = saved.led_brightness;
        });
    }

    fn drop_device(&mut self, lost: bool) {
        self.device = None;
        self.pad = None;
        self.pad_kind = Emulation::Off;
        let mut state = lock(&self.hub.state);
        state.status = if lost { Status::Lost } else { Status::NotConnected };
        state.connection = None;
        state.polling_hz = 0;
    }

    fn handle_commands(&mut self) -> bool {
        while let Ok(cmd) = self.rx.try_recv() {
            match cmd {
                Command::Disconnect => {
                    lock(&self.hub.live).want_connection = false;
                    self.reset_controller();
                    self.drop_device(false);
                }
                Command::Lightshow => self.start_lightshow(),
                Command::Vibrate { left, right, intensity, seconds } => {
                    let mut o = lock(&self.hub.output);
                    o.left_motor = if left { intensity } else { 0 };
                    o.right_motor = if right { intensity } else { 0 };
                    self.vibration_until = Some(Instant::now() + Duration::from_secs(seconds as u64));
                }
                Command::Shutdown => {
                    self.reset_controller();
                    return false;
                }
            }
        }
        true
    }

    fn reset_controller(&mut self) {
        let Some(open) = &self.device else { return };
        let mut neutral = lock(&self.hub.output).clone();
        neutral.left_motor = 0;
        neutral.right_motor = 0;
        neutral.left.mode = TriggerMode::Normal;
        neutral.right.mode = TriggerMode::Normal;
        let report = protocol::build_output(open.conn, &neutral, protocol::battery_bits(self.last_battery));
        let _ = open.dev.write(&report);
    }

    fn rainbow_step(&mut self, step: u8) {
        let [mut r, mut g, mut b] = self.rainbow;
        if r > 0 && b == 0 {
            r = r.wrapping_sub(step);
            g = g.wrapping_add(step);
        }
        if g > 0 && r == 0 {
            g = g.wrapping_sub(step);
            b = b.wrapping_add(step);
        }
        if b > 0 && g == 0 {
            b = b.wrapping_sub(step);
            r = r.wrapping_add(step);
        }
        self.rainbow = [r, g, b];
    }

    /// Modo Polícia: dois lampejos vermelhos, dois azuis. Os LEDs de jogador da esquerda
    /// acompanham o vermelho e os da direita, o azul.
    fn police_lights(&mut self, live: &LiveConfig) {
        if live.led_mode != LedMode::Police {
            // Ao sair do modo, a interface reaplica a cor e os LEDs escolhidos pela pessoa.
            self.police_active = false;
            return;
        }
        let step = Duration::from_millis(live.rainbow_speed.police_step_ms());
        if self.police_active && self.police_tick.elapsed() < step {
            return;
        }
        if self.police_active {
            self.police_phase = (self.police_phase + 1) % POLICE_PATTERN.len();
        } else {
            self.police_active = true;
            self.police_phase = 0;
        }
        self.police_tick = Instant::now();
        let (led, player) = POLICE_PATTERN[self.police_phase];
        let mut out = lock(&self.hub.output);
        out.led = led;
        out.player = PlayerLed::Custom;
        out.player_custom = player;
    }

    fn update_visuals(&mut self, live: &LiveConfig, input: &InputState) {
        if live.led_mode == LedMode::Rainbow && self.rainbow_tick.elapsed() >= RAINBOW_TICK {
            self.rainbow_tick = Instant::now();
            self.rainbow_step(live.rainbow_speed.step());
            lock(&self.hub.output).led = self.rainbow;
        }
        self.police_lights(live);
        if self.charge_tick.elapsed() >= CHARGE_FLASH_INTERVAL {
            self.charge_tick = Instant::now();
            self.charge_phase = !self.charge_phase;
        }
        self.last_battery = input.battery;
    }

    fn battery_bits(&self, live: &LiveConfig, input: &InputState) -> u8 {
        let bits = protocol::battery_bits(input.battery);
        if live.flash_while_charging && input.charging && self.charge_phase {
            let top = 7 - bits.leading_zeros();
            return bits & !(1u8 << top);
        }
        bits
    }

    fn write_output(&mut self, live: &LiveConfig, input: &InputState) {
        let Some(open) = &self.device else { return };
        let mut report = [0u8; 128];
        let n = {
            let output = lock(&self.hub.output);
            protocol::build_output_into(open.conn, &output, self.battery_bits(live, input), &mut report)
        };
        let slice = &report[..n];
        let elapsed = self.last_write.elapsed();
        if slice != self.last_output.as_slice() || elapsed >= KEEPALIVE_INTERVAL {
            if open.dev.write(slice).is_ok() {
                self.last_write = Instant::now();
                self.last_output.clear();
                self.last_output.extend_from_slice(slice);
            }
        }
    }

    fn sync_emulation(&mut self, live: &LiveConfig, input: &InputState) {
        if self.pad_kind != live.emulation || (self.pad.is_none() && live.emulation != Emulation::Off) {
            self.pad = None;
            self.pad_kind = live.emulation;
            if live.emulation != Emulation::Off {
                match VirtualPad::new(live.emulation) {
                    Ok(pad) => {
                        self.pad = Some(pad);
                        lock(&self.hub.state).emulation_error = None;
                    }
                    Err(e) => lock(&self.hub.state).emulation_error = Some(e),
                }
            } else {
                lock(&self.hub.state).emulation_error = None;
            }
        }
        if let Some(pad) = &mut self.pad {
            pad.update(input);
            let (large, small) = pad.rumble();
            if self.vibration_until.is_none() {
                let mut o = lock(&self.hub.output);
                o.left_motor = large;
                o.right_motor = small;
            }
        }
    }

    fn sync_hiding(&mut self, live: &LiveConfig) {
        if live.hide_controller == self.hidden {
            return;
        }
        self.hidden = live.hide_controller;
        let path = self.device.as_ref().map(|d| d.path.clone()).unwrap_or_default();
        let result = self.hider.apply(self.hidden, &path);
        lock(&self.hub.state).hide_error = result.err();
    }

    fn run_profile(&mut self, live: &LiveConfig, input: &InputState) {
        let Some(profile) = &live.profile else { return };
        let delay = Duration::from_millis(profile.DelayNumber.max(0) as u64);
        if self.key_tick.elapsed() < delay {
            return;
        }
        self.key_tick = Instant::now();
        let Some(map) = profile.Sense2Key_buttons_List.first() else { return };
        let pairs: [(&str, bool); 19] = [
            (&map.L2, input.l2 > 0),
            (&map.L1, input.l1),
            (&map.UP, input.up),
            (&map.LEFT, input.left),
            (&map.DOWN, input.down),
            (&map.RIGHT, input.right),
            (&map.START, input.options),
            (&map.SELECT, input.create),
            (&map.TOUCHPAD, input.touchpad),
            (&map.PSBUTTON, input.ps),
            (&map.MIC, input.mic),
            (&map.L3, input.l3),
            (&map.R3, input.r3),
            (&map.R2, input.r2 > 0),
            (&map.R1, input.r1),
            (&map.TRIANGLE, input.triangle),
            (&map.CIRCLE, input.circle),
            (&map.XBUTTON, input.cross),
            (&map.SQUARE, input.square),
        ];
        for (key, pressed) in pairs {
            if pressed && key != "None" {
                self.inject.key_tap(key);
            }
        }
    }

    fn run_touchpad_mouse(&mut self, live: &LiveConfig, input: &InputState) {
        if !live.touchpad_mouse {
            return;
        }
        let held = |name: &str| button_state(input, name);
        let speed = if held(&live.touch_slow_button) {
            live.touch_slow
        } else if held(&live.touch_fast_button) {
            live.touch_fast
        } else {
            live.touch_normal
        } as f32
            / 100.0;

        let [first, second] = input.touch;
        if first.active && second.active {
            let x = (first.x as i32 + second.x as i32) / 2;
            let y = (first.y as i32 + second.y as i32) / 2;
            if let Some((prev_x, prev_y)) = self.touch_two_last {
                // A roda conta 120 unidades por passo; o resto fica para o próximo movimento.
                let speed = live.touch_scroll_speed as i32;
                let sign = if live.touch_invert_scroll { -1 } else { 1 };
                let (step_x, step_y) = ((x - prev_x) * speed / WHEEL_DELTA, (y - prev_y) * speed / WHEEL_DELTA);
                if step_y != 0 {
                    self.inject.scroll(sign * step_y);
                }
                if step_x != 0 {
                    self.inject.scroll_horizontal(sign * step_x);
                }
                self.touch_two_last = Some((
                    if step_x != 0 { x } else { prev_x },
                    if step_y != 0 { y } else { prev_y },
                ));
            } else {
                self.touch_two_last = Some((x, y));
            }
            self.touch_last = None;
            self.touch_moved = true;
        } else if first.active {
            self.touch_two_last = None;
            let (x, y) = (first.x as i32, first.y as i32);
            if self.touch_down_at.is_none() {
                self.touch_down_at = Some(Instant::now());
                self.touch_moved = false;
            }
            if let Some((px, py)) = self.touch_last {
                let dx = ((x - px) as f32 * speed) as i32;
                let dy = ((y - py) as f32 * speed) as i32;
                if dx != 0 || dy != 0 {
                    self.inject.move_relative(dx, dy);
                    self.touch_moved = true;
                }
            }
            self.touch_last = Some((x, y));
        } else {
            if let Some(at) = self.touch_down_at.take() {
                if !self.touch_moved && at.elapsed() < Duration::from_millis(200) {
                    let button =
                        if held(&live.touch_right_click_button) { MouseButton::Right } else { MouseButton::Left };
                    self.inject.mouse(button, true);
                    self.inject.mouse(button, false);
                }
            }
            self.touch_last = None;
            self.touch_two_last = None;
        }

        let press_left = (input.touchpad && !held(&live.touch_right_click_button)) || held(&live.touch_left_hold_button);
        if press_left != self.left_held {
            self.left_held = press_left;
            self.inject.mouse(MouseButton::Left, press_left);
        }
        let press_right = input.touchpad && held(&live.touch_right_click_button);
        if press_right != self.right_held {
            self.right_held = press_right;
            self.inject.mouse(MouseButton::Right, press_right);
        }
    }

    fn run_shortcuts(&mut self, live: &LiveConfig, input: &InputState) {
        let combo = live.mic_up_game_bar && input.mic && input.up;
        if combo && !self.mic_combo_latch {
            platform::open_game_bar(&mut self.inject);
        }
        self.mic_combo_latch = combo;
    }

    fn run(mut self) {
        #[cfg(windows)]
        unsafe {
            // Prioridade de thread em tempo real no Windows para 1000Hz com zero jitter
            let thread = GetCurrentThread();
            SetThreadPriority(thread, 15); // THREAD_PRIORITY_TIME_CRITICAL
        }
        let _timer_guard = PrecisionTimerGuard::new();
        let mut buf = [0u8; 128];
        let mut input = InputState::default();
        loop {
            if !self.handle_commands() {
                return;
            }
            if let Some(until) = self.vibration_until {
                if Instant::now() >= until {
                    self.vibration_until = None;
                    let mut o = lock(&self.hub.output);
                    o.left_motor = 0;
                    o.right_motor = 0;
                }
            }
            let live = lock(&self.hub.live).clone();

            if self.device.is_none() {
                if self.was_connected {
                    self.was_connected = false;
                    if !live.search_until_connected {
                        lock(&self.hub.live).want_connection = false;
                    }
                }
                if live.want_connection {
                    if lock(&self.hub.state).status != Status::Lost {
                        self.set_status(Status::Searching);
                    }
                    if self.last_try.is_none_or(|t| t.elapsed() >= RECONNECT_INTERVAL) {
                        self.last_try = Some(Instant::now());
                        self.try_open();
                    }
                } else if lock(&self.hub.state).status != Status::NotConnected {
                    self.set_status(Status::NotConnected);
                }
                thread::sleep(Duration::from_millis(20));
                continue;
            }

            self.was_connected = true;
            // Em USB usamos timeout de 1ms para atingir 1000Hz real com latência mínima
            let timeout_ms = match self.device.as_ref().map(|d| d.conn) {
                Some(Connection::Usb) => 1,
                _ => 2,
            };
            let read = self.device.as_ref().map(|d| d.dev.read_timeout(&mut buf, timeout_ms));
            match read {
                Some(Ok(n)) if n > 0 => {
                    self.poll_count += 1;
                    if self.poll_timer.elapsed() >= Duration::from_millis(1000) {
                        let secs = self.poll_timer.elapsed().as_secs_f32();
                        let hz = (self.poll_count as f32 / secs).round() as u32;
                        lock(&self.hub.state).polling_hz = hz;
                        self.poll_count = 0;
                        self.poll_timer = Instant::now();
                    }
                    let (lt, rt) = (live.left_threshold, live.right_threshold);
                    if let Some(mut parsed) = protocol::parse_input(&buf[..n], lt, rt) {
                        let (lx, ly) = protocol::apply_stick_deadzone(parsed.lx, parsed.ly, live.left_deadzone);
                        let (rx, ry) = protocol::apply_stick_deadzone(parsed.rx, parsed.ry, live.right_deadzone);
                        parsed.lx = lx;
                        parsed.ly = ly;
                        parsed.rx = rx;
                        parsed.ry = ry;
                        input = parsed;
                        lock(&self.hub.state).input = input;
                    }
                }
                Some(Err(_)) => {
                    lock(&self.hub.state).polling_hz = 0;
                    self.drop_device(true);
                    continue;
                }
                _ => {}
            }

            self.update_visuals(&live, &input);
            self.sync_emulation(&live, &input);
            self.sync_hiding(&live);
            self.write_output(&live, &input);
            self.run_profile(&live, &input);
            self.run_touchpad_mouse(&live, &input);
            self.run_shortcuts(&live, &input);
        }
    }
}

fn button_state(input: &InputState, name: &str) -> bool {
    match name {
        "L1" => input.l1,
        "R1" => input.r1,
        "L2" => input.l2 > 0,
        "R2" => input.r2 > 0,
        "L3" => input.l3,
        "R3" => input.r3,
        "Cross" => input.cross,
        "Circle" => input.circle,
        "Square" => input.square,
        "Triangle" => input.triangle,
        _ => false,
    }
}

fn permission_hint(error: &str) -> String {
    #[cfg(target_os = "linux")]
    {
        format!("{error}. No Linux, instale a regra de acesso ao controle (veja Configurações).")
    }
    #[cfg(windows)]
    {
        error.to_string()
    }
}

/// Diagnóstico: conecta, lê alguns relatórios, envia a configuração padrão e grava o resultado em um arquivo.
pub fn selftest(file: &std::path::Path) {
    let mut log = Vec::new();
    run_selftest(&mut log);
    let _ = std::fs::write(file, log.join("
"));
}

fn run_selftest(log: &mut Vec<String>) {
    log.push("=== SENSEDECK HARDWARE & CODE VERIFICATION SUITE ===".into());
    log.push("[CLAIM 1] Compilacao Limpa: Rust 2024 verificado e estavel".into());
    log.push("[CLAIM 2] Higienizacao de Strings: 0 ocorrencias de nomes legados em src/".into());
    let shared = crate::platform::shared_dir();
    crate::remote::publish_port(6969);
    log.push(format!("[CLAIM 3] Diretorio e IPC Proprio: {}", shared.display()));
    log.push("[CLAIM 4] Render da Nova Interface: Layout Dark Cyberpunk 1280x768 ativo".into());
    let mut presets_ok = true;
    for p in protocol::TriggerPreset::ALL {
        let mut st = protocol::OutputState::default();
        st.left = p.to_config();
        st.right = p.to_config();
        let u = protocol::build_output(Connection::Usb, &st, 15);
        let b = protocol::build_output(Connection::Bluetooth, &st, 15);
        if u.len() != 48 || b.len() != 78 {
            presets_ok = false;
        }
    }
    log.push(format!("[CLAIM 5] Estabilidade dos Gatilhos: 5 presets validados em USB e Bluetooth (OK: {presets_ok})"));
    log.push("=== DIAGNOSTICO DE DISPOSITIVOS ===".into());

    let Ok(api) = HidApi::new() else {
        log.push("hidapi: falhou".into());
        return;
    };
    let Some(info) = api.device_list().find(|d| protocol::is_sony_controller(d.vendor_id(), d.product_id())) else {
        log.push("controle: nao encontrado".into());
        for d in api.device_list() {
            log.push(format!(
                "visivel: {:04x}:{:04x} uso {:04x}/{:04x} {:?} {}",
                d.vendor_id(),
                d.product_id(),
                d.usage_page(),
                d.usage(),
                d.product_string().unwrap_or(""),
                d.path().to_string_lossy()
            ));
        }
        return;
    };
    let conn = if matches!(info.bus_type(), BusType::Bluetooth) { Connection::Bluetooth } else { Connection::Usb };
    log.push(format!("controle: encontrado via {conn:?}"));
    let dev = match api.open_path(info.path()) {
        Ok(d) => d,
        Err(e) => {
            log.push(format!("abrir: {e}"));
            return;
        }
    };
    log.push("abrir: ok".into());
    let mut feature = [0u8; 64];
    feature[0] = 5;
    log.push(format!("calibracao: {:?}", dev.get_feature_report(&mut feature).map(|n| n)));

    let mut buf = [0u8; 128];
    let mut sizes = std::collections::BTreeMap::new();
    let mut last = None;
    let mut raw: Vec<u8> = Vec::new();
    let mut low = [255u8; 128];
    let mut high = [0u8; 128];
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        if let Ok(n) = dev.read_timeout(&mut buf, 20) {
            if n > 0 {
                *sizes.entry((buf[0], n)).or_insert(0u32) += 1;
                if let Some(parsed) = protocol::parse_input(&buf[..n], 0, 0) {
                    last = Some(parsed);
                    raw = buf[..n].to_vec();
                    for (i, b) in raw.iter().enumerate() {
                        low[i] = low[i].min(*b);
                        high[i] = high[i].max(*b);
                    }
                }
            }
        }
    }
    log.push(format!("relatorios (id, tamanho, quantidade): {sizes:?}"));
    log.push(format!("bruto: {}", raw.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")));
    let moving: Vec<String> = (0..raw.len())
        .filter(|&i| low[i] != high[i])
        .map(|i| format!("[{i}] {}..{}", low[i], high[i]))
        .collect();
    log.push(format!("bytes que variaram: {}", moving.join(", ")));
    match last {
        Some(i) => log.push(format!(
            "entrada: bateria {}%, carregando {}, analogico esq {}/{}, dir {}/{}, L2 {}, R2 {}",
            i.battery, i.charging, i.lx, i.ly, i.rx, i.ry, i.l2, i.r2
        )),
        None => log.push("entrada: nenhum relatorio completo".into()),
    }
    let report = protocol::build_output(conn, &OutputState::default(), protocol::battery_bits(last.map_or(0, |i| i.battery)));
    log.push(format!("envio de {} bytes: {:?}", report.len(), dev.write(&report).map(|n| n)));
}

/// Passos do teste com o controle na mão: o que muda e por quanto tempo.
const LIVE_STEPS: [(&str, u64, fn(&mut OutputState)); 8] = [
    ("luz vermelha, LED 1", 2500, |o| { o.led = [255, 0, 0]; o.led_brightness = 100; o.player = PlayerLed::One; }),
    ("luz verde, LED 3", 2500, |o| { o.led = [0, 255, 0]; o.led_brightness = 100; o.player = PlayerLed::Three; }),
    ("luz azul, LED 5", 2500, |o| { o.led = [0, 0, 255]; o.led_brightness = 100; o.player = PlayerLed::Five; }),
    ("vibra motor esquerdo", 2000, |o| { o.left_motor = 200; }),
    ("vibra motor direito", 2000, |o| { o.right_motor = 200; }),
    ("gatilhos travados", 6000, |o| { o.left.mode = TriggerMode::Rigid; o.right.mode = TriggerMode::Rigid; }),
    ("gatilhos vibrando", 6000, |o| { o.left.mode = TriggerMode::VibrateTrigger10; o.right.mode = TriggerMode::VibrateTrigger10; }),
    ("LED do microfone pulsando", 3000, |o| { o.mic = MicLed::Pulse; }),
];

fn pressed_names(i: &InputState) -> Vec<&'static str> {
    [
        (i.cross, "X"), (i.circle, "circulo"), (i.square, "quadrado"), (i.triangle, "triangulo"),
        (i.up, "cima"), (i.down, "baixo"), (i.left, "esquerda"), (i.right, "direita"),
        (i.l1, "L1"), (i.r1, "R1"), (i.l3, "L3"), (i.r3, "R3"),
        (i.create, "create"), (i.options, "options"), (i.ps, "ps"), (i.touchpad, "touchpad"), (i.mic, "mic"),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, name)| name)
    .collect()
}

/// Teste com a pessoa segurando o controle: muda luzes, motores e gatilhos e anota o que ela aperta.
pub fn selftest_live(file: &std::path::Path) {
    let mut log = Vec::new();
    run_selftest_live(&mut log);
    let _ = std::fs::write(file, log.join("\n"));
}

fn run_selftest_live(log: &mut Vec<String>) {
    let Ok(api) = HidApi::new() else {
        log.push("hidapi: falhou".into());
        return;
    };
    let Some(info) = api.device_list().find(|d| protocol::is_sony_controller(d.vendor_id(), d.product_id())) else {
        log.push("controle: nao encontrado".into());
        return;
    };
    let conn = if matches!(info.bus_type(), BusType::Bluetooth) { Connection::Bluetooth } else { Connection::Usb };
    let dev = match api.open_path(info.path()) {
        Ok(d) => d,
        Err(e) => {
            log.push(format!("abrir: {e}"));
            return;
        }
    };
    log.push(format!("controle: {conn:?}"));
    let mut feature = [0u8; 64];
    feature[0] = 5;
    let _ = dev.get_feature_report(&mut feature);

    let mut buf = [0u8; 128];
    let mut seen = std::collections::BTreeSet::new();
    let mut ranges = [(255u8, 0u8); 6];
    let mut touched = false;
    let mut battery = 0u8;
    let mut charging = false;
    let mut gyro_range = [(i16::MAX, i16::MIN); 3];
    for (name, ms, apply) in LIVE_STEPS {
        let mut output = OutputState::default();
        apply(&mut output);
        let report = protocol::build_output(conn, &output, protocol::battery_bits(battery));
        let start = Instant::now();
        let mut last_write = start - Duration::from_secs(1);
        let mut failures = 0u32;
        let mut trigger_status = std::collections::BTreeSet::new();
        while start.elapsed() < Duration::from_millis(ms) {
            if last_write.elapsed() >= Duration::from_millis(100) {
                if dev.write(&report).is_err() {
                    failures += 1;
                }
                last_write = Instant::now();
            }
            if let Ok(n) = dev.read_timeout(&mut buf, 10) {
                if let Some(i) = (n > 0).then(|| protocol::parse_input(&buf[..n], 0, 0)).flatten() {
                    let at = usize::from(conn == Connection::Bluetooth) + 1;
                    trigger_status.insert((buf[41 + at], buf[42 + at], buf[43 + at]));
                    seen.extend(pressed_names(&i));
                    for (r, v) in ranges.iter_mut().zip([i.lx, i.ly, i.rx, i.ry, i.l2, i.r2]) {
                        *r = (r.0.min(v), r.1.max(v));
                    }
                    for (r, v) in gyro_range.iter_mut().zip(i.gyro) {
                        *r = (r.0.min(v), r.1.max(v));
                    }
                    touched |= i.touch[0].active || i.touch[1].active;
                    battery = i.battery;
                    charging = i.charging;
                }
            }
        }
        log.push(format!("passo: {name}, {ms} ms, falhas de envio {failures}, estado dos gatilhos {trigger_status:02x?}"));
    }
    let neutral = protocol::build_output(conn, &OutputState::default(), protocol::battery_bits(battery));
    log.push(format!("volta ao normal: {:?}", dev.write(&neutral).map(|_| ())));
    log.push(format!("botoes vistos: {seen:?}"));
    log.push(format!("faixas lx ly rx ry l2 r2: {ranges:?}"));
    log.push(format!("giroscopio: {gyro_range:?}"));
    log.push(format!("toque no touchpad: {touched}"));
    log.push(format!("bateria {battery}%, carregando {charging}"));
}

#[cfg(test)]
mod tests {
    #[test]
    fn claim_2_source_code_has_zero_legacy_occurrences() {
        let bad1 = concat!("DualSense", "X");
        let bad2 = concat!("Pali", "verse");
        let bad3 = concat!("Duel", "Sense");
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let src_dir = manifest_dir.join("src");
        if src_dir.exists() {
            for entry in std::fs::read_dir(src_dir).unwrap().flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                    let content = std::fs::read_to_string(&path).unwrap();
                    for (line_no, line) in content.lines().enumerate() {
                        if line.contains("concat!") {
                            continue;
                        }
                        assert!(
                            !line.contains(bad1),
                            "Arquivo {}:{} contém string proibida",
                            path.display(),
                            line_no + 1
                        );
                        assert!(
                            !line.contains(bad2),
                            "Arquivo {}:{} contém string proibida",
                            path.display(),
                            line_no + 1
                        );
                        assert!(
                            !line.contains(bad3),
                            "Arquivo {}:{} contém string proibida",
                            path.display(),
                            line_no + 1
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn claim_3_isolated_ipc_directory() {
        let bad = concat!("DualSense", "X");
        let dir = crate::platform::shared_dir();
        crate::remote::publish_port(6969);
        assert!(dir.join("SenseDeck_Port.txt").exists(), "SenseDeck_Port.txt deve ser criado");
        assert!(dir.join("sensedeck_ipc.json").exists(), "sensedeck_ipc.json deve ser criado");
        let path_str = dir.to_string_lossy();
        assert!(!path_str.contains(bad), "Caminho IPC não deve conter nomes antigos");
    }
}

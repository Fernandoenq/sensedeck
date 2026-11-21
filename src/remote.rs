//! Comandos que chegam de fora: mensagens UDP de jogos/mods e arquivo de texto.

use crate::device::{Hub, TextStatus, lock};
use crate::protocol::{OutputState, PlayerLed, TriggerConfig, TriggerMode};
use crate::settings::Settings;
use serde_json::Value;
use std::net::{Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime};

const TEXT_POLL: Duration = Duration::from_millis(1);

fn int(params: &[Value], i: usize) -> i64 {
    match params.get(i) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(0),
        Some(Value::Bool(b)) => i64::from(*b),
        _ => 0,
    }
}

fn byte(params: &[Value], i: usize) -> u8 {
    int(params, i).clamp(0, 255) as u8
}

fn boolean(params: &[Value], i: usize) -> bool {
    match params.get(i) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true") || s == "1",
        _ => int(params, i) != 0,
    }
}

/// Aplica os valores vindos de fora a um gatilho, na mesma ordem de parâmetros do protocolo.
fn apply_trigger(cfg: &mut TriggerConfig, mode: TriggerMode, params: &[Value]) {
    cfg.mode = mode;
    match mode {
        TriggerMode::VibrateTrigger => cfg.vibrate_intensity = byte(params, 3),
        TriggerMode::CustomTriggerValue => {
            cfg.custom_mode = int(params, 3).clamp(0, 16) as u8;
            for f in 0..7 {
                cfg.custom_forces[f] = byte(params, 4 + f);
            }
        }
        TriggerMode::Resistance => cfg.resistance = [byte(params, 3), byte(params, 4)],
        TriggerMode::Bow => cfg.bow = [byte(params, 3), byte(params, 4), byte(params, 5), byte(params, 6)],
        TriggerMode::Galloping => {
            cfg.galloping = [byte(params, 3), byte(params, 4), byte(params, 5), byte(params, 6), byte(params, 7)]
        }
        TriggerMode::SemiAutomaticGun => cfg.semi = [byte(params, 3), byte(params, 4), byte(params, 5)],
        TriggerMode::AutomaticGun => cfg.auto_gun = [byte(params, 3), byte(params, 4), byte(params, 5)],
        TriggerMode::Machine => {
            cfg.machine =
                [byte(params, 3), byte(params, 4), byte(params, 5), byte(params, 6), byte(params, 7), byte(params, 8)]
        }
        _ => {}
    }
}

fn handle_trigger(output: &mut OutputState, params: &[Value]) {
    let target = int(params, 1);
    let mode_index = int(params, 2);
    let Some(mode) = usize::try_from(mode_index).ok().and_then(|i| TriggerMode::WIRE_ORDER.get(i).copied()) else {
        return;
    };
    match target {
        0 => {
            output.left.mode = TriggerMode::Normal;
            output.right.mode = TriggerMode::Normal;
        }
        1 => apply_trigger(&mut output.left, mode, params),
        2 => apply_trigger(&mut output.right, mode, params),
        _ => {}
    }
}

fn instruction_type(value: Option<&Value>) -> i64 {
    match value {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0),
        Some(Value::String(s)) => match s.as_str() {
            "TriggerUpdate" => 1,
            "RGBUpdate" => 2,
            "PlayerLED" => 3,
            "TriggerThreshold" => 4,
            other => other.parse().unwrap_or(0),
        },
        _ => 0,
    }
}

/// Executa uma mensagem JSON `{"instructions":[{"type":1,"parameters":[...]}]}`.
pub fn apply_packet(hub: &Hub, text: &str) -> bool {
    let Ok(packet) = serde_json::from_str::<Value>(text) else { return false };
    let Some(list) = packet.get("instructions").and_then(Value::as_array) else { return false };
    for instruction in list {
        let params: Vec<Value> =
            instruction.get("parameters").and_then(Value::as_array).cloned().unwrap_or_default();
        match instruction_type(instruction.get("type")) {
            1 => handle_trigger(&mut lock(&hub.output), &params),
            2 => lock(&hub.output).led = [byte(&params, 1), byte(&params, 2), byte(&params, 3)],
            3 => {
                let mut o = lock(&hub.output);
                o.player = PlayerLed::Custom;
                o.player_custom = [
                    boolean(&params, 1),
                    boolean(&params, 2),
                    boolean(&params, 3),
                    boolean(&params, 4),
                    boolean(&params, 5),
                ];
            }
            4 => {
                let mut live = lock(&hub.live);
                match int(&params, 1) {
                    0 => {
                        live.left_threshold = 0;
                        live.right_threshold = 0;
                    }
                    1 => live.left_threshold = byte(&params, 2),
                    2 => live.right_threshold = byte(&params, 2),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    true
}

/// Registra a porta no arquivo que outros programas leem para saber onde enviar.
pub fn publish_port(port: u16) {
    let dir = crate::platform::shared_dir();
    let _ = std::fs::write(dir.join("SenseDeck_Port.txt"), port.to_string());
    let ipc_meta = serde_json::json!({
        "app": "SenseDeck",
        "version": "1.0.0",
        "udp_port": port,
        "protocol": "udp_json_v1"
    });
    let _ = std::fs::write(dir.join("sensedeck_ipc.json"), ipc_meta.to_string());
}

/// Escuta UDP até `stop` ser ligado; só aceita mensagens do próprio computador.
pub fn start_udp(hub: Hub, port: u16, stop: Arc<AtomicBool>) -> Result<(), String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).map_err(|e| e.to_string())?;
    let _ = socket.set_read_timeout(Some(Duration::from_millis(200)));
    publish_port(port);
    thread::spawn(move || {
        let mut buf = vec![0u8; 65535];
        while !stop.load(Ordering::Relaxed) {
            if let Ok((n, from)) = socket.recv_from(&mut buf) {
                if from.ip().is_loopback() {
                    apply_packet(&hub, &String::from_utf8_lossy(&buf[..n]));
                }
            }
        }
    });
    Ok(())
}

fn parse_forces(value: &str) -> Vec<i64> {
    value
        .split('(')
        .skip(1)
        .filter_map(|part| part.split(')').next())
        .filter_map(|n| n.trim().parse().ok())
        .collect()
}

fn mode_by_name(name: &str) -> Option<TriggerMode> {
    TriggerMode::WIRE_ORDER.iter().copied().find(|m| m.wire_name() == name)
}

fn custom_mode_index(name: &str) -> Option<u8> {
    crate::protocol::CUSTOM_MODE_NAMES.iter().position(|n| *n == name).map(|i| i as u8)
}

fn apply_forces(cfg: &mut TriggerConfig, forces: &[i64]) {
    let values: Vec<Value> = [0, 0, 0]
        .iter()
        .map(|v| Value::from(*v))
        .chain(forces.iter().map(|f| Value::from(*f)))
        .collect();
    let mode = cfg.mode;
    let sub = cfg.custom_mode;
    apply_trigger(cfg, mode, &values);
    if mode == TriggerMode::CustomTriggerValue {
        cfg.custom_mode = sub;
        for (i, f) in forces.iter().take(7).enumerate() {
            cfg.custom_forces[i] = (*f).clamp(0, 255) as u8;
        }
    }
}

/// Lê o arquivo e aplica o que encontrar. Devolve quantas linhas reconhecidas ele tinha.
pub fn apply_text(hub: &Hub, text: &str) -> usize {
    let mut output = lock(&hub.output);
    let mut applied = 0;
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once('=') else { continue };
        let value = value.trim();
        match key.trim() {
            "LeftTrigger" => {
                if let Some(mode) = mode_by_name(value) {
                    output.left.mode = mode;
                    applied += 1;
                }
            }
            "RightTrigger" => {
                if let Some(mode) = mode_by_name(value) {
                    output.right.mode = mode;
                    applied += 1;
                }
            }
            "CustomTriggerValueLeftMode" => {
                if let Some(i) = custom_mode_index(value) {
                    output.left.custom_mode = i;
                    applied += 1;
                }
            }
            "CustomTriggerValueRightMode" => {
                if let Some(i) = custom_mode_index(value) {
                    output.right.custom_mode = i;
                    applied += 1;
                }
            }
            "ForceLeftTrigger" => {
                apply_forces(&mut output.left, &parse_forces(value));
                applied += 1;
            }
            "ForceRightTrigger" => {
                apply_forces(&mut output.right, &parse_forces(value));
                applied += 1;
            }
            _ => {}
        }
    }
    applied
}

fn text_status(path: &Path) -> TextStatus {
    if path.as_os_str().is_empty() {
        TextStatus::NoFile
    } else if !path.exists() {
        TextStatus::Missing
    } else if !path.to_string_lossy().contains(".txt") {
        TextStatus::NotText
    } else {
        TextStatus::Active
    }
}

/// Vigia o arquivo; só relê quando a data de modificação muda.
pub fn start_text_reader(hub: Hub, path: PathBuf, stop: Arc<AtomicBool>) {
    thread::spawn(move || {
        let mut last: Option<SystemTime> = None;
        while !stop.load(Ordering::Relaxed) {
            let status = text_status(&path);
            if status == TextStatus::Active {
                let modified = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                if modified != last {
                    last = modified;
                    if let Ok(text) = std::fs::read_to_string(&path) {
                        let applied = apply_text(&hub, &text);
                        lock(&hub.state).text_status =
                            if applied == 0 { TextStatus::NoMatch } else { TextStatus::Active };
                    }
                }
            } else {
                lock(&hub.state).text_status = status;
            }
            thread::sleep(TEXT_POLL);
        }
        lock(&hub.state).text_status = TextStatus::NotActive;
    });
}

/// Argumentos no formato `--GameName=Nome --FileLocation=arquivo --RunSilent=True`.
#[derive(Default, Debug, PartialEq)]
pub struct CliRequest {
    pub game_name: Option<String>,
    pub file_location: Option<String>,
    pub run_silent: bool,
}

pub fn parse_cli(args: &[String]) -> CliRequest {
    let mut request = CliRequest::default();
    let mut iter = args.iter().peekable();
    while let Some(arg) = iter.next() {
        let trimmed = arg.trim_start_matches('-');
        let (key, inline) = match trimmed.split_once('=') {
            Some((k, v)) => (k.to_string(), Some(v.to_string())),
            None => (trimmed.to_string(), None),
        };
        if !matches!(key.as_str(), "GameName" | "FileLocation" | "RunSilent") {
            continue;
        }
        let value = inline.or_else(|| iter.next_if(|n| !n.starts_with('-')).cloned());
        match key.as_str() {
            "GameName" => request.game_name = value,
            "FileLocation" => request.file_location = value,
            _ => request.run_silent = value.as_deref().is_none_or(|v| v.eq_ignore_ascii_case("true")),
        }
    }
    request
}

/// Copia para o controle o que está salvo em Configurações.
pub fn apply_settings_to_output(hub: &Hub, s: &Settings, color: [u8; 3]) {
    let mut o = lock(&hub.output);
    o.led = color;
    o.led_brightness = s.led_brightness;
    o.mic = s.mic_led;
    o.player = s.player_led;
    o.player_custom = s.player_custom;
    o.player_brightness = s.player_brightness;
    o.disable_vibration = s.disable_vibration;
    o.allow_incoming_vibration = s.allow_incoming_vibration;
    o.motor_strength = s.motor_strength;
    o.audio.enabled = s.audio_enabled;
    o.audio.mode = s.audio_mode;
    o.audio.speaker_volume = s.speaker_volume;
    o.audio.headset_volume = s.headset_volume;
    o.audio.mic_volume = s.mic_volume;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device;

    #[test]
    fn udp_packet_changes_trigger_and_led() {
        let hub = device::start();
        let json = r#"{"instructions":[
            {"type":1,"parameters":[0,2,13,1,8]},
            {"type":2,"parameters":[0,10,20,30]},
            {"type":3,"parameters":[0,true,false,true,false,true]},
            {"type":4,"parameters":[0,1,40]}]}"#;
        assert!(apply_packet(&hub, json));
        let o = lock(&hub.output).clone();
        assert_eq!(o.right.mode, TriggerMode::Resistance);
        assert_eq!(o.right.resistance, [1, 8]);
        assert_eq!(o.led, [10, 20, 30]);
        assert_eq!(o.player, PlayerLed::Custom);
        assert!(o.player_custom[0] && !o.player_custom[1]);
        assert_eq!(lock(&hub.live).left_threshold, 40);
    }

    #[test]
    fn text_file_sets_modes_and_forces() {
        let hub = device::start();
        let n = apply_text(&hub, "LeftTrigger=Bow\nForceLeftTrigger=(1)(5)(4)(3)\nRightTrigger=Rigid\n");
        assert_eq!(n, 3);
        let o = lock(&hub.output).clone();
        assert_eq!(o.left.mode, TriggerMode::Bow);
        assert_eq!(o.left.bow, [1, 5, 4, 3]);
        assert_eq!(o.right.mode, TriggerMode::Rigid);
    }

    #[test]
    fn command_line_is_read_in_both_shapes() {
        let args: Vec<String> =
            ["--GameName=Teste", "-FileLocation", "a.txt", "--RunSilent=True"].iter().map(|s| s.to_string()).collect();
        let r = parse_cli(&args);
        assert_eq!(r.game_name.as_deref(), Some("Teste"));
        assert_eq!(r.file_location.as_deref(), Some("a.txt"));
        assert!(r.run_silent);
    }

    #[test]
    fn forces_are_parsed_from_parentheses() {
        assert_eq!(parse_forces("(50)(15)(75)(0)"), vec![50, 15, 75, 0]);
    }
}

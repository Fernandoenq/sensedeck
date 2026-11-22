//! O que muda entre Windows e Linux: controle virtual, teclado/mouse simulados e integração com o sistema.

use crate::protocol::InputState;
use crate::settings::Emulation;
use std::path::PathBuf;

/// (nome no perfil, código virtual do Windows, código de tecla do Linux)
pub const KEYS: &[(&str, u16, u16)] = &[
    ("None", 0, 0),
    ("VK_A", 0x41, 30),
    ("VK_B", 0x42, 48),
    ("VK_C", 0x43, 46),
    ("VK_D", 0x44, 32),
    ("VK_E", 0x45, 18),
    ("VK_F", 0x46, 33),
    ("VK_G", 0x47, 34),
    ("VK_H", 0x48, 35),
    ("VK_I", 0x49, 23),
    ("VK_J", 0x4A, 36),
    ("VK_K", 0x4B, 37),
    ("VK_L", 0x4C, 38),
    ("VK_M", 0x4D, 50),
    ("VK_N", 0x4E, 49),
    ("VK_O", 0x4F, 24),
    ("VK_P", 0x50, 25),
    ("VK_Q", 0x51, 16),
    ("VK_R", 0x52, 19),
    ("VK_S", 0x53, 31),
    ("VK_T", 0x54, 20),
    ("VK_U", 0x55, 22),
    ("VK_V", 0x56, 47),
    ("VK_W", 0x57, 17),
    ("VK_X", 0x58, 45),
    ("VK_Y", 0x59, 21),
    ("VK_Z", 0x5A, 44),
    ("VK_0", 0x30, 11),
    ("VK_1", 0x31, 2),
    ("VK_2", 0x32, 3),
    ("VK_3", 0x33, 4),
    ("VK_4", 0x34, 5),
    ("VK_5", 0x35, 6),
    ("VK_6", 0x36, 7),
    ("VK_7", 0x37, 8),
    ("VK_8", 0x38, 9),
    ("VK_9", 0x39, 10),
    ("F1", 0x70, 59),
    ("F2", 0x71, 60),
    ("F3", 0x72, 61),
    ("F4", 0x73, 62),
    ("F5", 0x74, 63),
    ("F6", 0x75, 64),
    ("F7", 0x76, 65),
    ("F8", 0x77, 66),
    ("F9", 0x78, 67),
    ("F10", 0x79, 68),
    ("F11", 0x7A, 87),
    ("F12", 0x7B, 88),
    ("SPACE", 0x20, 57),
    ("RETURN", 0x0D, 28),
    ("ESCAPE", 0x1B, 1),
    ("TAB", 0x09, 15),
    ("BACK", 0x08, 14),
    ("SHIFT", 0x10, 42),
    ("CONTROL", 0x11, 29),
    ("MENU", 0x12, 56),
    ("LEFT", 0x25, 105),
    ("UP", 0x26, 103),
    ("RIGHT", 0x27, 106),
    ("DOWN", 0x28, 108),
    ("INSERT", 0x2D, 110),
    ("DELETE", 0x2E, 111),
    ("HOME", 0x24, 102),
    ("END", 0x23, 107),
    ("PRIOR", 0x21, 104),
    ("NEXT", 0x22, 109),
];

pub fn key_codes(name: &str) -> Option<(u16, u16)> {
    KEYS.iter().find(|k| k.0 == name && k.1 != 0).map(|k| (k.1, k.2))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MouseButton {
    Left,
    Right,
}

#[allow(dead_code)]
pub fn open_url(url: &str) {
    #[cfg(windows)]
    let _ = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(target_os = "linux")]
    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
}

/// Verifica de forma não-intrusiva se o processo da Steam (steam.exe) está em execução.
pub fn is_steam_running() -> bool {
    #[cfg(windows)]
    {
        steam_proc::is_steam_running()
    }
    #[cfg(not(windows))]
    {
        let output = std::process::Command::new("pgrep").arg("-x").arg("steam").output();
        output.map(|o| o.status.success()).unwrap_or(false)
    }
}

#[cfg(windows)]
#[allow(non_snake_case)]
mod steam_proc {
    use std::ffi::c_void;

    type HANDLE = *mut c_void;
    type DWORD = u32;
    type BOOL = i32;

    const TH32CS_SNAPPROCESS: DWORD = 0x00000002;
    const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

    #[repr(C)]
    #[allow(non_snake_case)]
    struct PROCESSENTRY32W {
        dwSize: DWORD,
        cntUsage: DWORD,
        th32ProcessID: DWORD,
        th32DefaultHeapID: usize,
        th32ModuleID: DWORD,
        cntThreads: DWORD,
        th32ParentProcessID: DWORD,
        pcPriClassBase: i32,
        dwFlags: DWORD,
        szExeFile: [u16; 260],
    }

    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(dwFlags: DWORD, th32ProcessID: DWORD) -> HANDLE;
        fn Process32FirstW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
        fn Process32NextW(hSnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> BOOL;
        fn CloseHandle(hObject: HANDLE) -> BOOL;
    }

    pub fn is_steam_running() -> bool {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return false;
            }
            let mut pe = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as DWORD,
                cntUsage: 0,
                th32ProcessID: 0,
                th32DefaultHeapID: 0,
                th32ModuleID: 0,
                cntThreads: 0,
                th32ParentProcessID: 0,
                pcPriClassBase: 0,
                dwFlags: 0,
                szExeFile: [0u16; 260],
            };
            let mut found = false;
            if Process32FirstW(snap, &mut pe) != 0 {
                loop {
                    let len = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
                    let name = String::from_utf16_lossy(&pe.szExeFile[..len]).to_lowercase();
                    if name == "steam.exe" {
                        found = true;
                        break;
                    }
                    if Process32NextW(snap, &mut pe) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
            found
        }
    }
}

/// Localiza bibliotecas da Steam através do libraryfolders.vdf e lista jogos instalados.
pub fn find_steam_installed_games() -> Vec<crate::settings::GameProfile> {
    let mut results = Vec::new();
    let mut library_dirs: Vec<PathBuf> = Vec::new();

    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        // Tenta obter o caminho pelo Registro do Windows
        if let Ok(steam_key) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam") {
            if let Ok(steam_path) = steam_key.get_value::<String, _>("SteamPath") {
                let p = PathBuf::from(steam_path.replace('/', "\\"));
                if p.is_dir() {
                    library_dirs.push(p);
                }
            }
        }
        for dp in [
            PathBuf::from(r"C:\Program Files (x86)\Steam"),
            PathBuf::from(r"C:\Program Files\Steam"),
            PathBuf::from(r"D:\Steam"),
            PathBuf::from(r"D:\SteamLibrary"),
            PathBuf::from(r"E:\SteamLibrary"),
        ] {
            if dp.is_dir() && !library_dirs.contains(&dp) {
                library_dirs.push(dp);
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = dirs::home_dir() {
            for dp in [
                home.join(".local/share/Steam"),
                home.join(".steam/steam"),
                home.join(".steam/root"),
            ] {
                if dp.is_dir() && !library_dirs.contains(&dp) {
                    library_dirs.push(dp);
                }
            }
        }
    }

    let mut all_libraries: Vec<PathBuf> = Vec::new();
    for base in &library_dirs {
        if !all_libraries.contains(base) {
            all_libraries.push(base.clone());
        }
        let vdf_path = base.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = std::fs::read_to_string(&vdf_path) {
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("\"path\"") {
                    let parts: Vec<&str> = trimmed.split('"').collect();
                    if parts.len() >= 4 {
                        let path_str = parts[3].replace(r"\\", r"\");
                        let path = PathBuf::from(path_str);
                        if path.is_dir() && !all_libraries.contains(&path) {
                            all_libraries.push(path);
                        }
                    }
                }
            }
        }
    }

    for lib in &all_libraries {
        let steamapps = lib.join("steamapps");
        let common = steamapps.join("common");
        if !common.is_dir() {
            continue;
        }

        let mut app_names: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        if let Ok(entries) = std::fs::read_dir(&steamapps) {
            for entry in entries.flatten() {
                let file_name = entry.file_name().to_string_lossy().to_string();
                if file_name.starts_with("appmanifest_") && file_name.ends_with(".acf") {
                    if let Ok(acf_text) = std::fs::read_to_string(entry.path()) {
                        let mut name = String::new();
                        let mut installdir = String::new();
                        for line in acf_text.lines() {
                            let t = line.trim();
                            if t.starts_with("\"name\"") {
                                let parts: Vec<&str> = t.split('"').collect();
                                if parts.len() >= 4 {
                                    name = parts[3].to_string();
                                }
                            } else if t.starts_with("\"installdir\"") {
                                let parts: Vec<&str> = t.split('"').collect();
                                if parts.len() >= 4 {
                                    installdir = parts[3].to_string();
                                }
                            }
                        }
                        if !name.is_empty() && !installdir.is_empty() {
                            app_names.insert(installdir.to_lowercase(), name);
                        }
                    }
                }
            }
        }

        if let Ok(entries) = std::fs::read_dir(&common) {
            for entry in entries.flatten() {
                let folder_path = entry.path();
                if !folder_path.is_dir() {
                    continue;
                }
                let folder_name = entry.file_name().to_string_lossy().to_string();
                let lower_folder = folder_name.to_lowercase();
                if lower_folder.starts_with("steamworks")
                    || lower_folder.starts_with("steam controller")
                    || lower_folder == "steamvr"
                {
                    continue;
                }

                let game_name = app_names
                    .get(&lower_folder)
                    .cloned()
                    .unwrap_or_else(|| folder_name.clone());

                let mut best_exe: Option<(String, String)> = None;
                let find_exes = |dir: &std::path::Path| -> Vec<(String, String)> {
                    let mut exes = Vec::new();
                    if let Ok(entries) = std::fs::read_dir(dir) {
                        for e in entries.flatten() {
                            let p = e.path();
                            if p.is_file() {
                                if let Some(ext) = p.extension() {
                                    if ext.eq_ignore_ascii_case("exe") {
                                        let name = e.file_name().to_string_lossy().to_string();
                                        let lower = name.to_lowercase();
                                        if !lower.contains("unins")
                                            && !lower.contains("setup")
                                            && !lower.contains("crash")
                                            && !lower.contains("vcredist")
                                            && !lower.contains("dxsetup")
                                            && !lower.contains("launcher_helper")
                                        {
                                            exes.push((name, p.to_string_lossy().to_string()));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    exes
                };

                let top_exes = find_exes(&folder_path);
                if !top_exes.is_empty() {
                    best_exe = Some(top_exes[0].clone());
                } else {
                    for sub in ["bin", "Binaries", "Binaries/Win64", "bin/x64"] {
                        let sub_p = folder_path.join(sub);
                        if sub_p.is_dir() {
                            let sub_exes = find_exes(&sub_p);
                            if !sub_exes.is_empty() {
                                best_exe = Some(sub_exes[0].clone());
                                break;
                            }
                        }
                    }
                }

                if let Some((exe_name, exe_path)) = best_exe {
                    if !results.iter().any(|g: &crate::settings::GameProfile| g.exe_name.eq_ignore_ascii_case(&exe_name)) {
                        results.push(crate::settings::GameProfile {
                            name: game_name,
                            exe_name,
                            exe_path,
                            preset: crate::protocol::TriggerPreset::HairTrigger,
                            emulation: crate::settings::Emulation::Xbox360,
                            led_color: [0, 229, 255],
                        });
                    }
                }
            }
        }
    }

    results
}

/// Identifica o processo da janela ativa em primeiro plano (nome do executável e caminho completo).
pub fn get_foreground_process() -> Option<(String, String)> {
    #[cfg(windows)]
    {
        win_fg::get_foreground_process()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
mod win_fg {
    use std::ffi::c_void;

    type HWND = *mut c_void;
    type HANDLE = *mut c_void;
    type DWORD = u32;
    type BOOL = i32;

    const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;

    unsafe extern "system" {
        fn GetForegroundWindow() -> HWND;
        fn GetWindowThreadProcessId(hWnd: HWND, lpdwProcessId: *mut DWORD) -> DWORD;
        fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
        fn QueryFullProcessImageNameW(hProcess: HANDLE, dwFlags: DWORD, lpExeName: *mut u16, lpdwSize: *mut DWORD) -> BOOL;
        fn CloseHandle(hObject: HANDLE) -> BOOL;
    }

    pub fn get_foreground_process() -> Option<(String, String)> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid: DWORD = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                return None;
            }
            let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if proc.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut size: DWORD = buf.len() as DWORD;
            let ok = QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(proc);
            if ok != 0 && size > 0 {
                let full = String::from_utf16_lossy(&buf[..size as usize]);
                let exe = std::path::Path::new(&full)
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string())
                    .unwrap_or_else(|| full.clone());
                Some((exe, full))
            } else {
                None
            }
        }
    }
}

/// Pasta usada para trocar dados com outros programas (o número da porta UDP, por exemplo).
pub fn shared_dir() -> PathBuf {
    #[cfg(windows)]
    let dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("C:\\ProgramData"))
        .join("SenseDeck");
    #[cfg(target_os = "linux")]
    let dir = dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("sensedeck");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn open_game_bar(inject: &mut Injector) {
    #[cfg(windows)]
    inject.combo_win_g();
    #[cfg(target_os = "linux")]
    let _ = inject;
}

/// Liga ou desliga o início junto com o sistema.
pub fn set_autostart(enable: bool, minimized: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let args = if minimized { " --RunSilent=True" } else { "" };
    #[cfg(windows)]
    {
        use winreg::RegKey;
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
        let run = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run", KEY_SET_VALUE)
            .map_err(|e| e.to_string())?;
        if enable {
            run.set_value("SenseDeck", &format!("\"{}\"{args}", exe.display())).map_err(|e| e.to_string())?;
        } else {
            let _ = run.delete_value("SenseDeck");
        }
    }
    #[cfg(target_os = "linux")]
    {
        let dir = dirs::config_dir().ok_or("sem pasta de configuração")?.join("autostart");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = dir.join("sensedeck.desktop");
        if enable {
            let body = format!(
                "[Desktop Entry]\nType=Application\nName=SenseDeck\nExec=\"{}\"{args}\nX-GNOME-Autostart-enabled=true\n",
                exe.display()
            );
            std::fs::write(file, body).map_err(|e| e.to_string())?;
        } else {
            let _ = std::fs::remove_file(file);
        }
    }
    Ok(())
}

/// Esconde (ou mostra) o controle físico, para os jogos só verem o virtual.
/// Windows: usa o HidHide instalado. Linux: pega o dispositivo de forma exclusiva.
#[derive(Default)]
pub struct ControllerHider {
    #[cfg(target_os = "linux")]
    grabbed: Option<evdev::Device>,
}

impl ControllerHider {
    pub fn apply(&mut self, hide: bool, device_path: &str) -> Result<(), String> {
        #[cfg(windows)]
        {
            let cli = "C:\\Program Files\\Nefarius Software Solutions\\HidHide\\x64\\HidHideCLI.exe";
            if !std::path::Path::new(cli).exists() {
                return if hide { Err("O HidHide não está instalado neste computador.".into()) } else { Ok(()) };
            }
            let run = |args: &[&str]| std::process::Command::new(cli).args(args).output();
            if hide {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = run(&["--app-reg", &exe.display().to_string()]);
                }
                if let Some(id) = hid_instance_id(device_path) {
                    let _ = run(&["--dev-hide", &id]);
                }
                let _ = run(&["--cloak-on"]);
            } else {
                let _ = run(&["--cloak-off"]);
            }
            Ok(())
        }
        #[cfg(target_os = "linux")]
        {
            let _ = device_path;
            if !hide {
                self.grabbed = None;
                return Ok(());
            }
            if self.grabbed.is_some() {
                return Ok(());
            }
            for (_, mut dev) in evdev::enumerate() {
                let name = dev.name().unwrap_or("").to_string();
                let is_pad = name.contains("DualSense") && !name.contains("Motion") && !name.contains("Touchpad");
                if is_pad {
                    dev.grab().map_err(|e| format!("Sem permissão para esconder o controle: {e}"))?;
                    self.grabbed = Some(dev);
                    return Ok(());
                }
            }
            Err("Controle não encontrado entre os dispositivos de entrada.".into())
        }
    }
}

#[cfg(windows)]
fn hid_instance_id(path: &str) -> Option<String> {
    // \\?\HID#VID_054C&PID_0CE6#7&abc&0&0000#{guid} -> HID\VID_054C&PID_0CE6\7&abc&0&0000
    let body = path.strip_prefix("\\\\?\\")?;
    let body = body.rsplit_once("#{").map(|(a, _)| a).unwrap_or(body);
    Some(body.replace('#', "\\").to_uppercase())
}

// ---- Controle virtual --------------------------------------------------------------------------

#[cfg(windows)]
mod virtual_pad {
    use super::*;
    use std::sync::{Arc, Mutex};
    use vigem_client::{Client, DS4Report, DualShock4Wired, TargetId, XButtons, XGamepad, Xbox360Wired};

    pub struct VirtualPad {
        x360: Option<Xbox360Wired<Client>>,
        ds4: Option<DualShock4Wired<Client>>,
        rumble: Arc<Mutex<(u8, u8)>>,
    }

    impl VirtualPad {
        pub fn new(kind: Emulation) -> Result<Self, String> {
            let hint = |e: vigem_client::Error| format!("Driver ViGEmBus indisponível: {e}");
            let client = Client::connect().map_err(hint)?;
            let rumble = Arc::new(Mutex::new((0u8, 0u8)));
            match kind {
                Emulation::Xbox360 => {
                    let mut pad = Xbox360Wired::new(client, TargetId::XBOX360_WIRED);
                    pad.plugin().map_err(hint)?;
                    pad.wait_ready().map_err(hint)?;
                    if let Ok(request) = pad.request_notification() {
                        let shared = rumble.clone();
                        let _ = request.spawn_thread(move |_, n| {
                            if let Ok(mut r) = shared.lock() {
                                *r = (n.large_motor, n.small_motor);
                            }
                        });
                    }
                    Ok(Self { x360: Some(pad), ds4: None, rumble })
                }
                Emulation::DualShock4 => {
                    let mut pad = DualShock4Wired::new(client, TargetId::DUALSHOCK4_WIRED);
                    pad.plugin().map_err(hint)?;
                    pad.wait_ready().map_err(hint)?;
                    Ok(Self { x360: None, ds4: Some(pad), rumble })
                }
                Emulation::Off => Err("Emulação desligada".into()),
            }
        }

        pub fn update(&mut self, i: &InputState) {
            if let Some(pad) = &mut self.x360 {
                let mut raw = 0u16;
                let mut set = |on: bool, bit: u16| {
                    if on {
                        raw |= bit;
                    }
                };
                set(i.up, XButtons::UP);
                set(i.down, XButtons::DOWN);
                set(i.left, XButtons::LEFT);
                set(i.right, XButtons::RIGHT);
                set(i.options, XButtons::START);
                set(i.create, XButtons::BACK);
                set(i.l3, XButtons::LTHUMB);
                set(i.r3, XButtons::RTHUMB);
                set(i.l1, XButtons::LB);
                set(i.r1, XButtons::RB);
                set(i.ps, XButtons::GUIDE);
                set(i.cross, XButtons::A);
                set(i.circle, XButtons::B);
                set(i.square, XButtons::X);
                set(i.triangle, XButtons::Y);
                let stick = |v: u8| ((v as i32) * 256 - 32768) as i16;
                let inverted = |v: u8| !stick(v);
                let _ = pad.update(&XGamepad {
                    buttons: XButtons(raw),
                    left_trigger: i.l2,
                    right_trigger: i.r2,
                    thumb_lx: stick(i.lx),
                    thumb_ly: inverted(i.ly),
                    thumb_rx: stick(i.rx),
                    thumb_ry: inverted(i.ry),
                });
            }
            if let Some(pad) = &mut self.ds4 {
                let hat = match (i.up, i.right, i.down, i.left) {
                    (true, false, false, false) => 0,
                    (true, true, false, false) => 1,
                    (false, true, false, false) => 2,
                    (false, true, true, false) => 3,
                    (false, false, true, false) => 4,
                    (false, false, true, true) => 5,
                    (false, false, false, true) => 6,
                    (true, false, false, true) => 7,
                    _ => 8u16,
                };
                let flags = [
                    (i.square, 0x10),
                    (i.cross, 0x20),
                    (i.circle, 0x40),
                    (i.triangle, 0x80),
                    (i.l1, 0x100),
                    (i.r1, 0x200),
                    (i.l2 > 0, 0x400),
                    (i.r2 > 0, 0x800),
                    (i.create, 0x1000),
                    (i.options, 0x2000),
                    (i.l3, 0x4000),
                    (i.r3, 0x8000),
                ];
                let buttons = flags.iter().filter(|f| f.0).fold(hat, |acc, f| acc | f.1);
                let _ = pad.update(&DS4Report {
                    thumb_lx: i.lx,
                    thumb_ly: i.ly,
                    thumb_rx: i.rx,
                    thumb_ry: i.ry,
                    buttons,
                    special: u8::from(i.ps) | u8::from(i.touchpad) << 1,
                    trigger_l: i.l2,
                    trigger_r: i.r2,
                });
            }
        }

        /// Última vibração pedida pelo jogo (motor forte, motor fraco).
        pub fn rumble(&mut self) -> (u8, u8) {
            self.rumble.lock().map(|r| *r).unwrap_or((0, 0))
        }
    }
}

#[cfg(target_os = "linux")]
mod virtual_pad {
    use super::*;
    use evdev::uinput::VirtualDevice;
    use evdev::{
        AbsInfo, AbsoluteAxisCode, AttributeSet, BusType, EventSummary, EventType, FFEffectCode, FFEffectKind,
        InputEvent, InputId, KeyCode, UInputCode, UinputAbsSetup,
    };
    use std::collections::HashMap;
    use std::os::fd::AsRawFd;

    pub struct VirtualPad {
        dev: VirtualDevice,
        ds4: bool,
        effects: HashMap<i16, (u16, u16)>,
        rumble: (u8, u8),
    }

    const STICKS: [AbsoluteAxisCode; 4] = [
        AbsoluteAxisCode::ABS_X,
        AbsoluteAxisCode::ABS_Y,
        AbsoluteAxisCode::ABS_RX,
        AbsoluteAxisCode::ABS_RY,
    ];

    impl VirtualPad {
        pub fn new(kind: Emulation) -> Result<Self, String> {
            let hint = |e: std::io::Error| {
                format!("Sem acesso ao /dev/uinput ({e}). Instale a regra indicada em Configurações.")
            };
            let ds4 = kind == Emulation::DualShock4;
            let (vendor, product, name) = if ds4 {
                (0x054c, 0x09cc, "SenseDeck Virtual DS4")
            } else {
                (0x045e, 0x028e, "SenseDeck Virtual X360")
            };
            let mut keys = AttributeSet::<KeyCode>::new();
            for k in [
                KeyCode::BTN_SOUTH,
                KeyCode::BTN_EAST,
                KeyCode::BTN_NORTH,
                KeyCode::BTN_WEST,
                KeyCode::BTN_TL,
                KeyCode::BTN_TR,
                KeyCode::BTN_SELECT,
                KeyCode::BTN_START,
                KeyCode::BTN_MODE,
                KeyCode::BTN_THUMBL,
                KeyCode::BTN_THUMBR,
            ] {
                keys.insert(k);
            }
            let mut ff = AttributeSet::<FFEffectCode>::new();
            ff.insert(FFEffectCode::FF_RUMBLE);

            let (stick_min, stick_max, stick_flat) = if ds4 { (0, 255, 0) } else { (-32768, 32767, 128) };
            let axis = |code, min, max, flat| UinputAbsSetup::new(code, AbsInfo::new(0, min, max, 0, flat, 0));

            let mut builder = VirtualDevice::builder()
                .map_err(hint)?
                .name(name)
                .input_id(InputId::new(BusType::BUS_USB, vendor, product, 0x0110))
                .with_keys(&keys)
                .map_err(hint)?
                .with_ff(&ff)
                .map_err(hint)?
                .with_ff_effects_max(16);
            for code in STICKS {
                builder = builder.with_absolute_axis(&axis(code, stick_min, stick_max, stick_flat)).map_err(hint)?;
            }
            for code in [AbsoluteAxisCode::ABS_Z, AbsoluteAxisCode::ABS_RZ] {
                builder = builder.with_absolute_axis(&axis(code, 0, 255, 0)).map_err(hint)?;
            }
            for code in [AbsoluteAxisCode::ABS_HAT0X, AbsoluteAxisCode::ABS_HAT0Y] {
                builder = builder.with_absolute_axis(&axis(code, -1, 1, 0)).map_err(hint)?;
            }
            let dev = builder.build().map_err(hint)?;
            // As leituras de vibração não podem travar o laço principal.
            unsafe {
                let fd = dev.as_raw_fd();
                let flags = libc::fcntl(fd, libc::F_GETFL);
                libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
            }
            Ok(Self { dev, ds4, effects: HashMap::new(), rumble: (0, 0) })
        }

        pub fn update(&mut self, i: &InputState) {
            let key = |code: KeyCode, on: bool| InputEvent::new(EventType::KEY.0, code.0, i32::from(on));
            let abs = |code: AbsoluteAxisCode, v: i32| InputEvent::new(EventType::ABSOLUTE.0, code.0, v);
            let stick = |v: u8| if self.ds4 { v as i32 } else { (v as i32) * 256 - 32768 };
            let events = [
                key(KeyCode::BTN_SOUTH, i.cross),
                key(KeyCode::BTN_EAST, i.circle),
                key(KeyCode::BTN_NORTH, i.triangle),
                key(KeyCode::BTN_WEST, i.square),
                key(KeyCode::BTN_TL, i.l1),
                key(KeyCode::BTN_TR, i.r1),
                key(KeyCode::BTN_SELECT, i.create),
                key(KeyCode::BTN_START, i.options),
                key(KeyCode::BTN_MODE, i.ps),
                key(KeyCode::BTN_THUMBL, i.l3),
                key(KeyCode::BTN_THUMBR, i.r3),
                abs(STICKS[0], stick(i.lx)),
                abs(STICKS[1], stick(i.ly)),
                abs(STICKS[2], stick(i.rx)),
                abs(STICKS[3], stick(i.ry)),
                abs(AbsoluteAxisCode::ABS_Z, i.l2 as i32),
                abs(AbsoluteAxisCode::ABS_RZ, i.r2 as i32),
                abs(AbsoluteAxisCode::ABS_HAT0X, i32::from(i.right) - i32::from(i.left)),
                abs(AbsoluteAxisCode::ABS_HAT0Y, i32::from(i.down) - i32::from(i.up)),
            ];
            let _ = self.dev.emit(&events);
        }

        pub fn rumble(&mut self) -> (u8, u8) {
            let pending: Vec<InputEvent> = match self.dev.fetch_events() {
                Ok(iter) => iter.collect(),
                Err(_) => Vec::new(),
            };
            for event in pending {
                match event.destructure() {
                    EventSummary::UInput(ev, UInputCode::UI_FF_UPLOAD, _) => {
                        if let Ok(mut upload) = self.dev.process_ff_upload(ev) {
                            if let FFEffectKind::Rumble { strong_magnitude, weak_magnitude } = upload.effect().kind {
                                self.effects.insert(upload.effect_id(), (strong_magnitude, weak_magnitude));
                            }
                            upload.set_retval(0);
                        }
                    }
                    EventSummary::UInput(ev, UInputCode::UI_FF_ERASE, _) => {
                        if let Ok(mut erase) = self.dev.process_ff_erase(ev) {
                            self.effects.remove(&(erase.effect_id() as i16));
                            erase.set_retval(0);
                        }
                    }
                    EventSummary::ForceFeedback(_, code, value) => {
                        let (strong, weak) = if value > 0 {
                            self.effects.get(&(code.0 as i16)).copied().unwrap_or((0, 0))
                        } else {
                            (0, 0)
                        };
                        self.rumble = ((strong >> 8) as u8, (weak >> 8) as u8);
                    }
                    _ => {}
                }
            }
            self.rumble
        }
    }
}

pub use virtual_pad::VirtualPad;

// ---- Teclado e mouse simulados -------------------------------------------------------------------

#[cfg(windows)]
pub struct Injector {
    enigo: Option<enigo::Enigo>,
}

#[cfg(windows)]
impl Injector {
    pub fn new() -> Self {
        Self { enigo: enigo::Enigo::new(&enigo::Settings::default()).ok() }
    }

    pub fn key_tap(&mut self, name: &str) {
        use enigo::{Direction, Key, Keyboard};
        if let (Some(e), Some((vk, _))) = (&mut self.enigo, key_codes(name)) {
            let _ = e.key(Key::Other(vk as u32), Direction::Click);
        }
    }

    pub fn move_relative(&mut self, dx: i32, dy: i32) {
        use enigo::{Coordinate, Mouse};
        if let Some(e) = &mut self.enigo {
            let _ = e.move_mouse(dx, dy, Coordinate::Rel);
        }
    }

    pub fn scroll(&mut self, amount: i32) {
        use enigo::{Axis, Mouse};
        if let Some(e) = &mut self.enigo {
            let _ = e.scroll(amount, Axis::Vertical);
        }
    }

    pub fn scroll_horizontal(&mut self, amount: i32) {
        use enigo::{Axis, Mouse};
        if let Some(e) = &mut self.enigo {
            let _ = e.scroll(amount, Axis::Horizontal);
        }
    }

    pub fn mouse(&mut self, button: MouseButton, down: bool) {
        use enigo::{Button, Direction, Mouse};
        let b = if button == MouseButton::Left { Button::Left } else { Button::Right };
        if let Some(e) = &mut self.enigo {
            let _ = e.button(b, if down { Direction::Press } else { Direction::Release });
        }
    }

    pub fn combo_win_g(&mut self) {
        use enigo::{Direction, Key, Keyboard};
        if let Some(e) = &mut self.enigo {
            let _ = e.key(Key::Meta, Direction::Press);
            let _ = e.key(Key::Other(0x47), Direction::Click);
            let _ = e.key(Key::Meta, Direction::Release);
        }
    }
}

#[cfg(target_os = "linux")]
pub struct Injector {
    dev: Option<evdev::uinput::VirtualDevice>,
}

#[cfg(target_os = "linux")]
impl Injector {
    pub fn new() -> Self {
        use evdev::uinput::VirtualDevice;
        use evdev::{AttributeSet, KeyCode, RelativeAxisCode};
        let build = || -> std::io::Result<VirtualDevice> {
            let mut keys = AttributeSet::<KeyCode>::new();
            for k in KEYS.iter().filter(|k| k.2 != 0) {
                keys.insert(KeyCode::new(k.2));
            }
            keys.insert(KeyCode::BTN_LEFT);
            keys.insert(KeyCode::BTN_RIGHT);
            let mut rel = AttributeSet::<RelativeAxisCode>::new();
            rel.insert(RelativeAxisCode::REL_X);
            rel.insert(RelativeAxisCode::REL_Y);
            rel.insert(RelativeAxisCode::REL_WHEEL);
            rel.insert(RelativeAxisCode::REL_HWHEEL);
            VirtualDevice::builder()?
                .name("SenseDeck Keyboard Mouse")
                .with_keys(&keys)?
                .with_relative_axes(&rel)?
                .build()
        };
        Self { dev: build().ok() }
    }

    fn emit(&mut self, events: &[evdev::InputEvent]) {
        if let Some(dev) = &mut self.dev {
            let _ = dev.emit(events);
        }
    }

    pub fn key_tap(&mut self, name: &str) {
        use evdev::{EventType, InputEvent};
        if let Some((_, code)) = key_codes(name) {
            self.emit(&[InputEvent::new(EventType::KEY.0, code, 1)]);
            self.emit(&[InputEvent::new(EventType::KEY.0, code, 0)]);
        }
    }

    pub fn move_relative(&mut self, dx: i32, dy: i32) {
        use evdev::{EventType, InputEvent, RelativeAxisCode};
        self.emit(&[
            InputEvent::new(EventType::RELATIVE.0, RelativeAxisCode::REL_X.0, dx),
            InputEvent::new(EventType::RELATIVE.0, RelativeAxisCode::REL_Y.0, dy),
        ]);
    }

    pub fn scroll(&mut self, amount: i32) {
        use evdev::{EventType, InputEvent, RelativeAxisCode};
        self.emit(&[InputEvent::new(EventType::RELATIVE.0, RelativeAxisCode::REL_WHEEL.0, -amount)]);
    }

    pub fn scroll_horizontal(&mut self, amount: i32) {
        use evdev::{EventType, InputEvent, RelativeAxisCode};
        self.emit(&[InputEvent::new(EventType::RELATIVE.0, RelativeAxisCode::REL_HWHEEL.0, amount)]);
    }

    pub fn mouse(&mut self, button: MouseButton, down: bool) {
        use evdev::{EventType, InputEvent, KeyCode};
        let code = if button == MouseButton::Left { KeyCode::BTN_LEFT } else { KeyCode::BTN_RIGHT };
        self.emit(&[InputEvent::new(EventType::KEY.0, code.0, i32::from(down))]);
    }
}

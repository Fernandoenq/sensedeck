#![cfg_attr(not(test), windows_subsystem = "windows")]

mod device;
mod platform;
mod protocol;
mod remote;
mod settings;
mod tray;
mod ui;

use eframe::egui;

const SCREENSHOT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(90);

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let screenshot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(std::path::PathBuf::from);
    if let Some(file) = args.iter().position(|a| a == "--selftest").and_then(|i| args.get(i + 1)) {
        device::selftest(std::path::Path::new(file));
        return Ok(());
    }
    if let Some(file) = args.iter().position(|a| a == "--selftest-live").and_then(|i| args.get(i + 1)) {
        device::selftest_live(std::path::Path::new(file));
        return Ok(());
    }
    let request = remote::parse_cli(&args);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("SenseDeck")
        .with_inner_size([1280.0, 768.0])
        .with_min_inner_size([960.0, 600.0])
        .with_decorations(false)
        .with_icon(ui::app_icon());

    if screenshot.is_some() {
        // Sem quadros (tela bloqueada, sem monitor) a captura nunca chegaria: sai em vez de ficar aberto.
        std::thread::spawn(|| {
            std::thread::sleep(SCREENSHOT_TIMEOUT);
            eprintln!("--screenshot: nenhuma imagem em {} s", SCREENSHOT_TIMEOUT.as_secs());
            std::process::exit(3);
        });
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "SenseDeck",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, screenshot, request)))),
    )
}

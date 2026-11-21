//! Ícone na bandeja: Windows usa a área de notificação, Linux usa o padrão StatusNotifier.

use eframe::egui;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

#[derive(Default)]
pub struct TrayFlags {
    pub show: AtomicBool,
    pub exit: AtomicBool,
}

fn icon_pixels() -> (Vec<u8>, u32) {
    let image = crate::ui::app_icon();
    let size = image.width;
    (image.rgba.clone(), size)
}

#[cfg(windows)]
pub struct Tray {
    _icon: tray_icon::TrayIcon,
}

#[cfg(windows)]
pub fn create(flags: Arc<TrayFlags>, ctx: egui::Context) -> Option<Tray> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{Icon, TrayIconBuilder};

    let (rgba, size) = icon_pixels();
    let menu = Menu::new();
    let show = MenuItem::new("Abrir", true, None);
    let exit = MenuItem::new("Sair", true, None);
    menu.append(&show).ok()?;
    menu.append(&exit).ok()?;
    let (show_id, exit_id) = (show.id().clone(), exit.id().clone());
    let icon = TrayIconBuilder::new()
        .with_tooltip("SenseDeck")
        .with_menu(Box::new(menu))
        .with_icon(Icon::from_rgba(rgba, size, size).ok()?)
        .build()
        .ok()?;
    thread::spawn(move || {
        let events = MenuEvent::receiver();
        while let Ok(event) = events.recv() {
            if event.id == show_id {
                flags.show.store(true, Ordering::Relaxed);
            } else if event.id == exit_id {
                flags.exit.store(true, Ordering::Relaxed);
            }
            ctx.request_repaint();
        }
    });
    Some(Tray { _icon: icon })
}

#[cfg(target_os = "linux")]
pub struct Tray {
    _handle: ksni::blocking::Handle<LinuxTray>,
}

#[cfg(target_os = "linux")]
pub struct LinuxTray {
    flags: Arc<TrayFlags>,
    ctx: egui::Context,
    pixels: Vec<u8>,
    size: i32,
}

#[cfg(target_os = "linux")]
impl ksni::Tray for LinuxTray {
    fn id(&self) -> String {
        "sensedeck".into()
    }
    fn title(&self) -> String {
        "SenseDeck".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let argb = self.pixels.chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
        vec![ksni::Icon { width: self.size, height: self.size, data: argb }]
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::StandardItem;
        vec![
            StandardItem {
                label: "Abrir".into(),
                activate: Box::new(|t: &mut Self| {
                    t.flags.show.store(true, Ordering::Relaxed);
                    t.ctx.request_repaint();
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Sair".into(),
                activate: Box::new(|t: &mut Self| {
                    t.flags.exit.store(true, Ordering::Relaxed);
                    t.ctx.request_repaint();
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

#[cfg(target_os = "linux")]
pub fn create(flags: Arc<TrayFlags>, ctx: egui::Context) -> Option<Tray> {
    use ksni::blocking::TrayMethods;
    let (pixels, size) = icon_pixels();
    let handle = LinuxTray { flags, ctx, pixels, size: size as i32 }.spawn().ok()?;
    Some(Tray { _handle: handle })
}

/// Enquanto a janela está escondida, garante que os pedidos do ícone sejam atendidos.
pub fn keep_alive(ctx: egui::Context) {
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_millis(250));
            ctx.request_repaint();
        }
    });
}

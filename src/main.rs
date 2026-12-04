// Suppress the console window on Windows release builds.
#![windows_subsystem = "windows"]

mod config;
mod hook;
mod input;
mod process;
mod ui;

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use config::load_config;
use hook::{start_mouse_hook, UserEvent};
use ui::{RadialView, SettingsView};

use gpui_kit::*;
use image::GenericImageView;
use muda::{Menu, MenuItem};
use tray_icon::{TrayIcon, TrayIconBuilder};

// ── Tray icon ─────────────────────────────────────────────────────────────────

fn load_tray_icon() -> Option<tray_icon::Icon> {
    let png_bytes = include_bytes!("../assets/app_icon.png");
    if let Ok(img) = image::load_from_memory(png_bytes) {
        let (w, h) = img.dimensions();
        let rgba    = img.into_rgba8().into_raw();
        tray_icon::Icon::from_rgba(rgba, w, h).ok()
    } else {
        None
    }
}

// ── Entry point ───────────────────────────────────────────────────────────────

fn main() {
    let (tx, rx) = channel::<UserEvent>();
    let rx = Arc::new(Mutex::new(rx));

    // ── System tray setup ─────────────────────────────────────────────────────
    let tray_menu    = Menu::new();
    let item_settings = MenuItem::new("Halo Settings",    true, None);
    let item_toggle   = MenuItem::new("Toggle Radial",    true, None);
    let item_exit     = MenuItem::new("Exit",             true, None);
    let _ = tray_menu.append_items(&[&item_settings, &item_toggle, &item_exit]);

    let settings_id = item_settings.id().clone();
    let toggle_id   = item_toggle.id().clone();
    let exit_id     = item_exit.id().clone();

    let mut builder = TrayIconBuilder::new()
        .with_menu(Box::new(tray_menu))
        .with_tooltip("Halo – Radial Shortcut Menu");
    if let Some(icon) = load_tray_icon() {
        builder = builder.with_icon(icon);
    }
    let _tray: Option<TrayIcon> = builder.build().ok();

    // ── Tray event thread ─────────────────────────────────────────────────────
    let tx_tray = tx.clone();
    thread::spawn(move || {
        let menu_rx = muda::MenuEvent::receiver();
        loop {
            if let Ok(event) = menu_rx.recv() {
                if event.id == settings_id {
                    let _ = tx_tray.send(UserEvent::OpenSettings);
                } else if event.id == toggle_id {
                    let _ = tx_tray.send(UserEvent::ShowRadial {
                        x:            600,
                        y:            400,
                        process_name: String::new(),
                    });
                } else if event.id == exit_id {
                    let _ = tx_tray.send(UserEvent::Quit);
                    break;
                }
            }
        }
    });

    // ── Global low-level mouse hook ───────────────────────────────────────────
    start_mouse_hook(tx.clone());

    let config = load_config();

    // ── GPUI Kit application ──────────────────────────────────────────────────
    gpui_kit::application().run(move |cx: &mut AppContext| {
    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);

        // Shared handles so the event-polling task can open/close windows.
        let settings_win: Arc<Mutex<Option<WindowHandle<SettingsView>>>> =
            Arc::new(Mutex::new(None));
        let radial_win: Arc<Mutex<Option<WindowHandle<RadialView>>>> =
            Arc::new(Mutex::new(None));

        let config     = Arc::new(Mutex::new(config));
        let tx_actions = tx.clone();

        // Clone Arcs for the spawn closure.
        let sw  = settings_win.clone();
        let rw  = radial_win.clone();
        let cfg = config.clone();
        let rx2 = rx.clone();

        // ── Event-polling background task ─────────────────────────────────────
        cx.spawn(move |mut async_cx: AsyncAppContext| async move {
            loop {
                // Drain the channel.
                let events: Vec<UserEvent> = {
                    let guard = rx2.lock().unwrap();
                    let mut v = Vec::new();
                    while let Ok(e) = guard.try_recv() {
                        v.push(e);
                    }
                    v
                };

                for event in events {
                    match event {
                        UserEvent::ShowRadial { x, y, process_name } => {
                            let profile = {
                                let c = cfg.lock().unwrap();
                                c.get_profile_for_executable(&process_name).clone()
                            };
                            let (theme, base_radius) = {
                                let c = cfg.lock().unwrap();
                                (c.theme.clone(), c.base_radius)
                            };
                            let tx2  = tx_actions.clone();
                            let rw2  = rw.clone();

                            async_cx.update(move |cx| {
                                // Close any existing radial window first.
                                if let Some(handle) = rw2.lock().unwrap().take() {
                                    handle.update(cx, |_, cx| cx.remove_window()).ok();
                                }

                                let win_sz  = 560.0_f32;
                                let win_x   = (x as f32 - win_sz / 2.0).max(0.0);
                                let win_y   = (y as f32 - win_sz / 2.0).max(0.0);

                                let options = WindowOptions {
                                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                                        origin: point(px(win_x), px(win_y)),
                                        size:   size(px(win_sz), px(win_sz)),
                                    })),
                                    window_background: WindowBackgroundAppearance::Transparent,
                                    titlebar:    None,
                                    is_resizable: false,
                                    is_movable:   false,
                                    focus:        true,
                                    show:         true,
                                    ..Default::default()
                                };

                                let result = cx.open_window(options, move |_, cx| {
                                    cx.new(|_| RadialView::new(
                                        profile,
                                        theme,
                                        base_radius as f32,
                                        tx2,
                                    ))
                                });

                                if let Ok(handle) = result {
                                    *rw2.lock().unwrap() = Some(handle);
                                }
                            })
                            .ok();
                        }

                        UserEvent::OpenSettings => {
                            let snap = {
                                let c = cfg.lock().unwrap();
                                c.clone()
                            };
                            let sw2 = sw.clone();

                            async_cx.update(move |cx| {
                                // If settings window already open, skip.
                                {
                                    let guard = sw2.lock().unwrap();
                                    if let Some(h) = guard.as_ref() {
                                        if h.update(cx, |_, _| {}).is_ok() {
                                            return; // window still alive — just focus it
                                        }
                                    }
                                }

                                let options = WindowOptions {
                                    window_bounds: Some(WindowBounds::Windowed(
                                        Bounds::centered(
                                            None,
                                            size(px(960.0), px(640.0)),
                                            cx,
                                        ),
                                    )),
                                    titlebar: Some(TitlebarOptions {
                                        title:              Some("Halo Settings".into()),
                                        appears_transparent: false,
                                        ..Default::default()
                                    }),
                                    is_resizable: true,
                                    focus:        true,
                                    show:         true,
                                    ..Default::default()
                                };

                                let slot = Arc::new(Mutex::new(()));
                                let result = cx.open_window(options, move |_, cx| {
                                    cx.new(|_| SettingsView::new(snap, slot))
                                });

                                if let Ok(handle) = result {
                                    *sw2.lock().unwrap() = Some(handle);
                                }
                            })
                            .ok();
                        }

                        UserEvent::CloseRadial => {
                            let rw2 = rw.clone();
                            async_cx.update(move |cx| {
                                if let Some(handle) = rw2.lock().unwrap().take() {
                                    handle.update(cx, |_, cx| cx.remove_window()).ok();
                                }
                            })
                            .ok();
                        }

                        UserEvent::Quit => {
                            async_cx.update(|cx| cx.quit()).ok();
                            break;
                        }
                    }
                }

                // Yield for ~8 ms so the GPUI event loop can run between polls.
                async_cx
                    .background_executor()
                    .timer(Duration::from_millis(8))
                    .await;
            }
        })
        .detach();
    });
}

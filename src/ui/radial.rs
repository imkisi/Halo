use std::f32::consts::{PI, TAU};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use gpui_kit::*;

use crate::config::{ActionItem, AppProfile};
use crate::hook::UserEvent;
use crate::input::send_hotkey;

// ── Colour helpers ────────────────────────────────────────────────────────────

fn rgba_col(r: u8, g: u8, b: u8, a: u8) -> Hsla {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a as f32 / 255.0,
    }
    .into()
}

fn rgb_col(r: u8, g: u8, b: u8) -> Hsla {
    rgba_col(r, g, b, 255)
}

// ── Action glyph lookup ───────────────────────────────────────────────────────

fn action_glyph(icon: &str, value: &str) -> &'static str {
    if value == "open_settings" {
        return "⚙";
    }
    match icon {
        "play.svg" | "play" => "▶",
        "note.svg" | "note" => "✎",
        "taskview.svg" | "taskview" => "⬜",
        "lock.svg" | "lock" => "🔒",
        "screenshot.svg" | "screenshot" => "✂",
        "emoji.svg" | "emoji" => "☺",
        "folder.svg" | "folder" => "📁",
        "desktop.svg" | "desktop" => "🖥",
        "clipboard.svg" | "clipboard" => "📋",
        "paste.svg" | "paste" => "📄",
        "mute.svg" | "mute" | "silent.svg" | "silent" => "🔇",
        "previous.svg" | "previous" => "⏮",
        "next.svg" | "next" => "⏭",
        "volumeup.svg" | "volumeup" => "🔊",
        "volumedown.svg" | "volumedown" => "🔉",
        _ => "●",
    }
}

// ── RadialView ────────────────────────────────────────────────────────────────

pub struct RadialView {
    profile:      AppProfile,
    theme:        String,
    base_radius:  f32,
    hovered_slot: Option<usize>,
    action_tx:    Sender<UserEvent>,
}

impl RadialView {
    pub fn new(
        profile:     AppProfile,
        theme:       String,
        base_radius: f32,
        action_tx:   Sender<UserEvent>,
    ) -> Self {
        Self {
            profile,
            theme,
            base_radius,
            hovered_slot: None,
            action_tx,
        }
    }

    fn execute_action(
        &mut self,
        idx:    usize,
        window: &mut Window,
        _cx:    &mut Context<Self>,
    ) {
        if let Some(act) = self.profile.actions.get(idx).cloned() {
            match act.r#type.as_str() {
                "internal" if act.value == "open_settings" => {
                    let _ = self.action_tx.send(UserEvent::OpenSettings);
                }
                "hotkey" => {
                    let val = act.value.clone();
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(60));
                        send_hotkey(&val);
                    });
                }
                _ => {}
            }
        }
        window.remove_window();
    }
}

impl Render for RadialView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_dark = self.theme != "light";

        // ── Palette ──────────────────────────────────────────────────────────
        let accent_cyan = rgb_col(0, 195, 255);
        let accent_blue = rgb_col(16, 120, 255);

        let (bg_slot, border_slot, fg_slot, center_bg, center_border, center_fg) = if is_dark {
            (
                rgba_col(26, 28, 34, 235),
                rgba_col(255, 255, 255, 50),
                rgb_col(240, 242, 245),
                rgba_col(20, 22, 26, 240),
                rgba_col(255, 255, 255, 60),
                rgb_col(220, 225, 230),
            )
        } else {
            (
                rgba_col(255, 255, 255, 245),
                rgba_col(0, 0, 0, 40),
                rgb_col(30, 32, 38),
                rgba_col(245, 247, 250, 250),
                rgba_col(0, 0, 0, 50),
                rgb_col(50, 55, 65),
            )
        };

        let guide_color = if is_dark {
            rgba_col(255, 255, 255, 25)
        } else {
            rgba_col(0, 0, 0, 20)
        };

        // ── Layout constants ─────────────────────────────────────────────────
        let win_size   = 560.0_f32;
        let cx_pos     = win_size / 2.0;
        let cy_pos     = win_size / 2.0;
        let radius     = self.base_radius;
        let slot_r     = 26.0_f32;
        let center_r   = 32.0_f32;
        let total      = self.profile.actions.len().max(1);
        let hovered    = self.hovered_slot;

        // ── Root container ────────────────────────────────────────────────────
        div()
            .id("radial-root")
            .relative()
            .w(px(win_size))
            .h(px(win_size))
            // Backdrop click = dismiss
            .on_click(cx.listener(|this, _e, window, cx| {
                window.remove_window();
            }))
            // ── Guide ring (orbit circle) ─────────────────────────────────────
            .child(
                div()
                    .absolute()
                    .left(px(cx_pos - radius))
                    .top(px(cy_pos - radius))
                    .w(px(radius * 2.0))
                    .h(px(radius * 2.0))
                    .rounded_full()
                    .border_1()
                    .border_color(guide_color),
            )
            // ── Center hub ────────────────────────────────────────────────────
            .child({
                let short_name = if self.profile.name.len() > 8 {
                    format!("{}..", &self.profile.name[..7])
                } else {
                    self.profile.name.clone()
                };
                div()
                    .id("center-hub")
                    .absolute()
                    .left(px(cx_pos - center_r))
                    .top(px(cy_pos - center_r))
                    .w(px(center_r * 2.0))
                    .h(px(center_r * 2.0))
                    .rounded_full()
                    .bg(center_bg)
                    .border_1()
                    .border_color(center_border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(center_fg)
                    .child(short_name)
                    .on_click(cx.listener(|_this, _e, window, cx| {
                        cx.stop_propagation();
                        window.remove_window();
                    }))
                    .on_hover(cx.listener(|_this, _hov, _win, cx| {
                        cx.notify();
                    }))
            })
            // ── Action slots ─────────────────────────────────────────────────
            .children({
                let mut slots: Vec<AnyElement> = Vec::new();

                for idx in 0..total {
                    let act: ActionItem = match self.profile.actions.get(idx) {
                        Some(a) => a.clone(),
                        None    => continue,
                    };

                    let angle   = idx as f32 * TAU / total as f32 - PI / 2.0;
                    let sx      = cx_pos + radius * angle.cos();
                    let sy      = cy_pos + radius * angle.sin();
                    let is_hov  = hovered == Some(idx);

                    let cur_r      = if is_hov { slot_r + 4.0 } else { slot_r };
                    let slot_bg    = if is_hov { accent_cyan } else { bg_slot };
                    let border_col = if is_hov { accent_cyan } else { border_slot };
                    let icon_col   = if is_hov { rgb_col(10, 10, 10) } else { fg_slot };
                    let glyph      = action_glyph(&act.icon, &act.value);

                    // Glow halo behind the slot when hovered
                    if is_hov {
                        let glow_r = cur_r + 6.0;
                        slots.push(
                            div()
                                .absolute()
                                .left(px(sx - glow_r))
                                .top(px(sy - glow_r))
                                .w(px(glow_r * 2.0))
                                .h(px(glow_r * 2.0))
                                .rounded_full()
                                .bg(rgba_col(0, 195, 255, 50))
                                .into_any_element(),
                        );
                    }

                    // Slot circle
                    slots.push(
                        div()
                            .id(ElementId::Integer(idx as u64))
                            .absolute()
                            .left(px(sx - cur_r))
                            .top(px(sy - cur_r))
                            .w(px(cur_r * 2.0))
                            .h(px(cur_r * 2.0))
                            .rounded_full()
                            .bg(slot_bg)
                            .border_1()
                            .border_color(border_col)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .text_color(icon_col)
                            .child(glyph)
                            .on_hover(cx.listener(move |this, hov: &bool, _win, cx| {
                                this.hovered_slot = if *hov { Some(idx) } else { None };
                                cx.notify();
                            }))
                            .on_click(cx.listener(move |this, _e, window, cx| {
                                cx.stop_propagation();
                                this.execute_action(idx, window, cx);
                            }))
                            .into_any_element(),
                    );

                    // Label pill radially outward
                    if !act.label.is_empty() {
                        let pill_dist = radius + slot_r + 20.0;
                        let px_pos   = cx_pos + pill_dist * angle.cos();
                        let py_pos   = cy_pos + pill_dist * angle.sin();

                        let pill_bg = if is_dark {
                            rgba_col(18, 20, 24, 230)
                        } else {
                            rgba_col(240, 242, 245, 230)
                        };
                        let pill_fg = if is_dark {
                            rgb_col(220, 225, 232)
                        } else {
                            rgb_col(40, 42, 50)
                        };

                        let pill_border = if is_hov { accent_blue } else { rgba_col(0, 0, 0, 0) };

                        slots.push(
                            div()
                                .id(ElementId::Integer((1000 + idx) as u64))
                                .absolute()
                                .left(px(px_pos - 44.0))
                                .top(px(py_pos - 12.0))
                                .w(px(88.0))
                                .h(px(24.0))
                                .rounded(px(8.0))
                                .bg(pill_bg)
                                .border_1()
                                .border_color(pill_border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .text_color(pill_fg)
                                .child(act.label.clone())
                                .into_any_element(),
                        );
                    }
                }

                slots
            })
    }
}

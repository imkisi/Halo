use std::f32::consts::{PI, TAU};
use std::sync::{Arc, Mutex};

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::config::{save_config, ActionItem, AppConfig, AppProfile};
use crate::process::{get_running_apps, RunningApp};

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

fn action_glyph(icon: &str) -> &'static str {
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

// ── SettingsView ──────────────────────────────────────────────────────────────

pub struct SettingsView {
    config:                AppConfig,
    selected_app_id:       String,
    selected_slot_index:   Option<usize>,
    selected_action_label: String,

    // Accordion expand state
    system_expanded:  bool,
    media_expanded:   bool,
    nav_expanded:     bool,
    tools_expanded:   bool,
    custom_expanded:  bool,

    // Add-app modal
    show_add_app_modal:     bool,
    running_apps:           Vec<RunningApp>,
    search_query:           String,
    selected_running_app:   Option<RunningApp>,

    // Shortcut modal
    show_shortcut_modal: bool,
    recorded_keys:       String,

    // Window handle to self-close (unused directly; we call window.remove_window())
    #[allow(dead_code)]
    window_handle_slot: Arc<Mutex<()>>,
}

impl SettingsView {
    pub fn new(config: AppConfig, _handle_slot: Arc<Mutex<()>>) -> Self {
        let selected_app_id = config.active_app_id.clone();
        Self {
            config,
            selected_app_id,
            selected_slot_index: Some(0),
            selected_action_label: String::new(),
            system_expanded: false,
            media_expanded:  true,
            nav_expanded:    false,
            tools_expanded:  false,
            custom_expanded: true,
            show_add_app_modal:    false,
            running_apps:          Vec::new(),
            search_query:          String::new(),
            selected_running_app:  None,
            show_shortcut_modal:   false,
            recorded_keys:         "Cmd+Shift+=".to_string(),
            window_handle_slot:    Arc::new(Mutex::new(())),
        }
    }

    // Returns the currently selected app profile (or first profile as fallback).
    fn current_profile(&self) -> AppProfile {
        self.config
            .get_profile_by_id(&self.selected_app_id)
            .cloned()
            .unwrap_or_else(|| self.config.apps[0].clone())
    }

    fn assign_action_to_slot(
        &mut self,
        label: String,
        icon:  String,
        value: String,
    ) {
        if let Some(slot_idx) = self.selected_slot_index {
            if let Some(profile) = self
                .config
                .get_profile_by_id_mut(&self.selected_app_id)
            {
                if slot_idx < profile.actions.len() {
                    profile.actions[slot_idx] = ActionItem {
                        label,
                        icon,
                        r#type: "hotkey".to_string(),
                        value,
                        category: "SYSTEM".to_string(),
                    };
                    let _ = save_config(&self.config);
                }
            }
        }
    }
}

// ── Render impl ───────────────────────────────────────────────────────────────

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_dark = self.config.theme == "dark";

        // ── Palette ──────────────────────────────────────────────────────────
        let bg_sidebar     = if is_dark { rgb_col(18, 18, 20) } else { rgb_col(250, 250, 250) };
        let bg_canvas      = if is_dark { rgb_col(24, 24, 28) } else { rgb_col(248, 249, 252) };
        let border_col     = if is_dark { rgba_col(255, 255, 255, 18) } else { rgba_col(0, 0, 0, 10) };
        let text_primary   = if is_dark { rgb_col(245, 245, 245) } else { rgb_col(20, 20, 22) };
        let text_secondary = if is_dark { rgb_col(140, 140, 150) } else { rgb_col(110, 110, 120) };
        let accent_blue    = rgb_col(16, 96, 255);
        let accent_light   = if is_dark { rgba_col(16, 96, 255, 30) } else { rgba_col(16, 96, 255, 18) };

        let profile  = self.current_profile();
        let base_rad = self.config.base_radius as f32;
        let slot_r   = 24.0_f32;
        let total    = profile.actions.len().max(1);

        // ── Root ─────────────────────────────────────────────────────────────
        div()
            .id("settings-root")
            .flex()
            .w_full()
            .h_full()
            // ── Left sidebar ─────────────────────────────────────────────────
            .child(
                div()
                    .id("sidebar")
                    .w(px(220.0))
                    .h_full()
                    .bg(bg_sidebar)
                    .border_r_1()
                    .border_color(border_col)
                    .flex_col()
                    .p(px(14.0))
                    // Traffic light dots
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .mb(px(18.0))
                            .child(
                                div()
                                    .id("close-dot")
                                    .w(px(12.0))
                                    .h(px(12.0))
                                    .rounded_full()
                                    .bg(rgb_col(255, 95, 86))
                                    .on_click(cx.listener(|_this, _e, window, _cx| {
                                        window.remove_window();
                                    })),
                            )
                            .child(
                                div()
                                    .w(px(12.0))
                                    .h(px(12.0))
                                    .rounded_full()
                                    .bg(rgb_col(255, 189, 46)),
                            )
                            .child(
                                div()
                                    .w(px(12.0))
                                    .h(px(12.0))
                                    .rounded_full()
                                    .bg(rgb_col(200, 200, 200)),
                            ),
                    )
                    // Accordion groups
                    .child(self.render_sidebar_groups(
                        cx,
                        text_primary,
                        text_secondary,
                        accent_blue,
                        accent_light,
                    )),
            )
            // ── Right canvas ──────────────────────────────────────────────────
            .child(
                div()
                    .id("canvas")
                    .flex_1()
                    .h_full()
                    .bg(bg_canvas)
                    .relative()
                    .flex_col()
                    // App profile tabs
                    .child(self.render_app_tabs(
                        cx,
                        accent_blue,
                        accent_light,
                        border_col,
                        text_secondary,
                        is_dark,
                    ))
                    // Ring preview (flex-grow center)
                    .child(
                        div()
                            .id("ring-area")
                            .flex_1()
                            .relative()
                            .children(self.render_ring_preview(
                                cx,
                                &profile,
                                total,
                                slot_r,
                                base_rad,
                                accent_blue,
                                accent_light,
                                border_col,
                                text_primary,
                                text_secondary,
                                is_dark,
                            )),
                    )
                    // Bottom bar
                    .child(self.render_bottom_bar(
                        cx,
                        accent_blue,
                        text_secondary,
                        is_dark,
                    ))
                    // Modal overlay (top layer)
                    .when(self.show_add_app_modal, |d| {
                        d.child(self.render_add_app_modal(
                            cx,
                            accent_blue,
                            text_primary,
                            text_secondary,
                            is_dark,
                        ))
                    })
                    .when(self.show_shortcut_modal, |d| {
                        d.child(self.render_shortcut_modal(
                            cx,
                            accent_blue,
                            text_primary,
                            is_dark,
                        ))
                    }),
            )
    }
}

// ── Sub-render helpers ────────────────────────────────────────────────────────

impl SettingsView {
    fn render_sidebar_groups(
        &self,
        cx:             &mut Context<Self>,
        text_primary:   Hsla,
        text_secondary: Hsla,
        accent_blue:    Hsla,
        accent_light:   Hsla,
    ) -> impl IntoElement {
        let system_items: &[(&str, &str, &str)] = &[
            ("New Note",       "note.svg",     "win+n"),
            ("Lock Screen",    "lock.svg",     "win+l"),
            ("Show Desktop",   "desktop.svg",  "win+d"),
            ("Task Manager",   "taskview.svg", "ctrl+shift+esc"),
        ];
        let media_items: &[(&str, &str, &str)] = &[
            ("Previous",    "previous.svg",   "prevtrack"),
            ("Play Pause",  "play.svg",       "playpause"),
            ("Next",        "next.svg",       "nexttrack"),
            ("Mute",        "mute.svg",       "volumemute"),
            ("Volume Up",   "volumeup.svg",   "volumeup"),
            ("Volume Down", "volumedown.svg", "volumedown"),
        ];
        let nav_items: &[(&str, &str, &str)] = &[
            ("Screenshot", "screenshot.svg", "win+shift+s"),
            ("Task View",  "taskview.svg",   "win+tab"),
        ];
        let tools_items: &[(&str, &str, &str)] = &[
            ("File Explorer",    "folder.svg",    "win+e"),
            ("Emoji Panel",      "emoji.svg",     "win+."),
            ("Clipboard Hist.",  "clipboard.svg", "win+v"),
            ("Paste Plain",      "paste.svg",     "ctrl+shift+v"),
        ];

        div()
            .flex_col()
            .gap(px(2.0))
            .overflow_y_scroll()
            // System
            .child(self.render_accordion_header(cx, "⛭", "System",
                self.system_expanded, "system-hdr", text_primary))
            .when(self.system_expanded, |d| {
                d.child(self.render_action_items(
                    cx, system_items, accent_blue, accent_light, text_primary,
                ))
            })
            .child(div().h(px(6.0)))
            // Media
            .child(self.render_accordion_header(cx, "♫", "Media",
                self.media_expanded, "media-hdr", text_primary))
            .when(self.media_expanded, |d| {
                d.child(self.render_action_items(
                    cx, media_items, accent_blue, accent_light, text_primary,
                ))
            })
            .child(div().h(px(6.0)))
            // Navigation
            .child(self.render_accordion_header(cx, "⌖", "Navigation",
                self.nav_expanded, "nav-hdr", text_primary))
            .when(self.nav_expanded, |d| {
                d.child(self.render_action_items(
                    cx, nav_items, accent_blue, accent_light, text_primary,
                ))
            })
            .child(div().h(px(6.0)))
            // Tools
            .child(self.render_accordion_header(cx, "▦", "Tools",
                self.tools_expanded, "tools-hdr", text_primary))
            .when(self.tools_expanded, |d| {
                d.child(self.render_action_items(
                    cx, tools_items, accent_blue, accent_light, text_primary,
                ))
            })
            .child(div().h(px(6.0)))
            // Custom Shortcut
            .child(self.render_accordion_header(cx, "⌨", "Custom Shortcut",
                self.custom_expanded, "custom-hdr", text_primary))
            .when(self.custom_expanded, |d| {
                d.child(
                    div()
                        .id("custom-row")
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .pl(px(16.0))
                        .py(px(4.0))
                        .text_xs()
                        .text_color(text_secondary)
                        .child(format!("⌨  {}", self.recorded_keys))
                        .on_click(cx.listener(|this, _e, _win, cx| {
                            this.show_shortcut_modal = true;
                            cx.notify();
                        })),
                )
            })
    }

    fn render_accordion_header(
        &self,
        cx:        &mut Context<Self>,
        glyph:     &'static str,
        title:     &'static str,
        expanded:  bool,
        id:        &'static str,
        text_col:  Hsla,
    ) -> impl IntoElement {
        let arrow = if expanded { "▾" } else { "▸" };
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(6.0))
            .px(px(4.0))
            .py(px(5.0))
            .rounded(px(6.0))
            .text_sm()
            .text_color(text_col)
            .hover(|s| s.bg(rgba_col(128, 128, 128, 20)))
            .child(glyph)
            .child(format!("  {}   {}", title, arrow))
            .on_click(cx.listener(move |this, _e, _win, cx| {
                match id {
                    "system-hdr" => this.system_expanded = !this.system_expanded,
                    "media-hdr"  => this.media_expanded  = !this.media_expanded,
                    "nav-hdr"    => this.nav_expanded    = !this.nav_expanded,
                    "tools-hdr"  => this.tools_expanded  = !this.tools_expanded,
                    "custom-hdr" => this.custom_expanded = !this.custom_expanded,
                    _ => {}
                }
                cx.notify();
            }))
    }

    fn render_action_items(
        &self,
        cx:          &mut Context<Self>,
        items:       &[(&'static str, &'static str, &'static str)],
        accent_blue: Hsla,
        accent_light: Hsla,
        text_col:    Hsla,
    ) -> impl IntoElement {
        let mut col = div().flex_col().gap(px(2.0)).pl(px(12.0));
        for &(label, icon, value) in items {
            let is_sel = self.selected_action_label == label;
            let glyph  = action_glyph(icon);
            col = col.child(
                div()
                    .id(ElementId::Name(label.into()))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(13.0))
                    .when(is_sel, |d| d.bg(accent_light).border_1().border_color(accent_blue))
                    .text_xs()
                    .text_color(if is_sel { accent_blue } else { text_col })
                    .hover(|s| s.bg(rgba_col(128, 128, 128, 15)))
                    .child(format!("{} {}", glyph, label))
                    .on_click(cx.listener(move |this, _e, _win, cx| {
                        this.selected_action_label = label.to_string();
                        this.assign_action_to_slot(
                            label.to_string(),
                            icon.to_string(),
                            value.to_string(),
                        );
                        cx.notify();
                    })),
            );
        }
        col
    }

    fn render_app_tabs(
        &self,
        cx:           &mut Context<Self>,
        accent_blue:  Hsla,
        accent_light: Hsla,
        border_col:   Hsla,
        _text_sec:    Hsla,
        is_dark:      bool,
    ) -> impl IntoElement {
        let mut row = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(24.0))
            .pt(px(16.0))
            .pb(px(8.0));

        for app in &self.config.apps {
            let is_active = app.id == self.selected_app_id;
            let app_id    = app.id.clone();

            let tile_bg = if app.id == "default" {
                if is_dark { rgba_col(26, 32, 45, 255) } else { rgb_col(255, 255, 255) }
            } else if app.id.contains("photoshop") || app.name.to_lowercase().contains("photoshop") {
                rgb_col(0, 30, 54)
            } else if app.id.contains("after") || app.name.to_lowercase().contains("after") {
                rgb_col(27, 0, 51)
            } else {
                rgba_col(35, 40, 50, 255)
            };

            let label = if app.id == "default" {
                "🐱".to_string()
            } else if app.id.contains("photoshop") || app.name.to_lowercase().contains("photoshop") {
                "Ps".to_string()
            } else if app.id.contains("after") || app.name.to_lowercase().contains("after") {
                "Ae".to_string()
            } else {
                app.name.chars().take(2).collect::<String>().to_uppercase()
            };

            row = row.child(
                div()
                    .id(ElementId::Name(format!("app-tab-{}", app_id).into()))
                    .w(px(44.0))
                    .h(px(44.0))
                    .rounded(px(10.0))
                    .bg(tile_bg)
                    .when(is_active, |d| d.border_2().border_color(accent_blue))
                    .when(!is_active, |d| d.border_1().border_color(rgba_col(0, 0, 0, 0)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(rgb_col(230, 230, 230))
                    .child(label)
                    .on_click(cx.listener(move |this, _e, _win, cx| {
                        this.selected_app_id = app_id.clone();
                        cx.notify();
                    })),
            );
        }

        // Plus (+) button
        row.child(
            div()
                .id("add-app-btn")
                .w(px(44.0))
                .h(px(44.0))
                .rounded(px(10.0))
                .bg(accent_light)
                .flex()
                .items_center()
                .justify_center()
                .text_lg()
                .text_color(accent_blue)
                .child("+")
                .on_click(cx.listener(|this, _e, _win, cx| {
                    this.running_apps           = get_running_apps();
                    this.show_add_app_modal     = true;
                    this.search_query.clear();
                    this.selected_running_app   = None;
                    cx.notify();
                })),
        )
    }

    fn render_ring_preview(
        &self,
        cx:           &mut Context<Self>,
        profile:      &AppProfile,
        total:        usize,
        slot_r:       f32,
        base_rad:     f32,
        accent_blue:  Hsla,
        accent_light: Hsla,
        border_col:   Hsla,
        text_primary: Hsla,
        text_sec:     Hsla,
        is_dark:      bool,
    ) -> Vec<AnyElement> {
        let mut elems: Vec<AnyElement> = Vec::new();

        // Position relative to the ring area center.
        // We use the ring area as 740 × 480 (canvas - 220px sidebar).
        // We place everything absolute relative to the top-left of this area.
        let canvas_w  = 740.0_f32;
        let canvas_h  = 400.0_f32;
        let cx_pos    = canvas_w / 2.0;
        let cy_pos    = canvas_h / 2.0 - 10.0;

        // Guide ring
        elems.push(
            div()
                .absolute()
                .left(px(cx_pos - base_rad))
                .top(px(cy_pos - base_rad))
                .w(px(base_rad * 2.0))
                .h(px(base_rad * 2.0))
                .rounded_full()
                .border_1()
                .border_color(border_col)
                .into_any_element(),
        );

        // Center node
        elems.push(
            div()
                .absolute()
                .left(px(cx_pos - 15.0))
                .top(px(cy_pos - 15.0))
                .w(px(30.0))
                .h(px(30.0))
                .rounded_full()
                .bg(if is_dark { rgba_col(35, 35, 40, 255) } else { rgba_col(238, 238, 240, 255) })
                .border_1()
                .border_color(border_col)
                .flex()
                .items_center()
                .justify_center()
                .text_xs()
                .text_color(text_sec)
                .child("×")
                .into_any_element(),
        );

        // Slots
        for (idx, act) in profile.actions.iter().enumerate() {
            let angle  = idx as f32 * TAU / total as f32 - PI / 2.0;
            let sx     = cx_pos + base_rad * angle.cos();
            let sy     = cy_pos + base_rad * angle.sin();
            let is_sel = self.selected_slot_index == Some(idx);

            let slot_bg = if is_sel {
                accent_light
            } else if is_dark {
                rgba_col(26, 26, 28, 255)
            } else {
                rgb_col(255, 255, 255)
            };

            let border = if is_sel { accent_blue } else { border_col };

            let is_settings_slot = act.value == "open_settings";
            let glyph = if is_settings_slot { "🐱" } else { action_glyph(&act.icon) };

            elems.push(
                div()
                    .id(ElementId::Integer((2000 + idx) as u64))
                    .absolute()
                    .left(px(sx - slot_r))
                    .top(px(sy - slot_r))
                    .w(px(slot_r * 2.0))
                    .h(px(slot_r * 2.0))
                    .rounded_full()
                    .bg(slot_bg)
                    .border_1()
                    .border_color(border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .text_color(if is_sel { accent_blue } else { text_primary })
                    .child(glyph)
                    .hover(|s| s.border_color(rgba_col(16, 96, 255, 100)))
                    .on_click(cx.listener(move |this, _e, _win, cx| {
                        this.selected_slot_index = Some(idx);
                        cx.notify();
                    }))
                    .into_any_element(),
            );

            // Floating label pill
            if !act.label.is_empty() && !is_settings_slot {
                let pill_dist = base_rad + slot_r + 16.0;
                let px_pos    = cx_pos + pill_dist * angle.cos();
                let py_pos    = cy_pos + pill_dist * angle.sin();

                elems.push(
                    div()
                        .id(ElementId::Integer((3000 + idx) as u64))
                        .absolute()
                        .left(px(px_pos - 36.0))
                        .top(px(py_pos - 10.0))
                        .w(px(72.0))
                        .h(px(20.0))
                        .rounded(px(6.0))
                        .bg(if is_dark { rgba_col(30, 30, 34, 255) } else { rgba_col(240, 242, 245, 255) })
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(text_sec)
                        .child(act.label.clone())
                        .into_any_element(),
                );
            }

            // Halo Settings blue pill
            if is_settings_slot {
                elems.push(
                    div()
                        .id(ElementId::Integer((4000 + idx) as u64))
                        .absolute()
                        .left(px(sx - 46.0))
                        .top(px(sy + slot_r + 6.0))
                        .w(px(92.0))
                        .h(px(24.0))
                        .rounded_full()
                        .bg(accent_blue)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(rgb_col(255, 255, 255))
                        .child("Halo Settings")
                        .into_any_element(),
                );
            }
        }

        elems
    }

    fn render_bottom_bar(
        &self,
        cx:          &mut Context<Self>,
        accent_blue: Hsla,
        text_sec:    Hsla,
        is_dark:     bool,
    ) -> impl IntoElement {
        let theme_bg   = if is_dark { rgba_col(30, 30, 34, 255) } else { rgba_col(242, 244, 247, 255) };
        let inactive   = text_sec;
        let radius_val = self.config.base_radius;

        div()
            .flex()
            .items_center()
            .justify_between()
            .px(px(24.0))
            .py(px(16.0))
            .border_t_1()
            .border_color(rgba_col(128, 128, 128, 20))
            // Theme switcher
            .child(
                div()
                    .flex()
                    .rounded_full()
                    .bg(theme_bg)
                    .p(px(2.0))
                    .child(
                        div()
                            .id("light-btn")
                            .px(px(14.0))
                            .py(px(5.0))
                            .rounded_full()
                            .when(!is_dark, |d| d.bg(accent_blue))
                            .text_xs()
                            .text_color(if !is_dark { rgb_col(255, 255, 255) } else { inactive })
                            .child("Light")
                            .on_click(cx.listener(|this, _e, _win, cx| {
                                this.config.theme = "light".to_string();
                                let _ = save_config(&this.config);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("dark-btn")
                            .px(px(14.0))
                            .py(px(5.0))
                            .rounded_full()
                            .when(is_dark, |d| d.bg(accent_blue))
                            .text_xs()
                            .text_color(if is_dark { rgb_col(255, 255, 255) } else { inactive })
                            .child("Dark")
                            .on_click(cx.listener(|this, _e, _win, cx| {
                                this.config.theme = "dark".to_string();
                                let _ = save_config(&this.config);
                                cx.notify();
                            })),
                    ),
            )
            // Radius control
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .text_xs()
                    .text_color(text_sec)
                    .child("Radius")
                    .child(
                        div()
                            .id("radius-dec")
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded_full()
                            .bg(rgba_col(128, 128, 128, 25))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .child("−")
                            .hover(|s| s.bg(rgba_col(128, 128, 128, 45)))
                            .on_click(cx.listener(|this, _e, _win, cx| {
                                if this.config.base_radius > 60 {
                                    this.config.base_radius -= 5;
                                    let _ = save_config(&this.config);
                                    cx.notify();
                                }
                            })),
                    )
                    .child(format!("{}", radius_val))
                    .child(
                        div()
                            .id("radius-inc")
                            .w(px(26.0))
                            .h(px(26.0))
                            .rounded_full()
                            .bg(rgba_col(128, 128, 128, 25))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_sm()
                            .child("+")
                            .hover(|s| s.bg(rgba_col(128, 128, 128, 45)))
                            .on_click(cx.listener(|this, _e, _win, cx| {
                                if this.config.base_radius < 200 {
                                    this.config.base_radius += 5;
                                    let _ = save_config(&this.config);
                                    cx.notify();
                                }
                            })),
                    ),
            )
    }

    fn render_add_app_modal(
        &self,
        cx:          &mut Context<Self>,
        accent_blue: Hsla,
        text_primary: Hsla,
        text_sec:    Hsla,
        is_dark:     bool,
    ) -> impl IntoElement {
        let modal_bg   = if is_dark { rgb_col(28, 28, 32) } else { rgb_col(255, 255, 255) };
        let overlay_bg = rgba_col(0, 0, 0, 100);

        div()
            .id("add-app-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(overlay_bg)
            .child(
                div()
                    .id("add-app-modal")
                    .w(px(380.0))
                    .bg(modal_bg)
                    .rounded(px(14.0))
                    .p(px(24.0))
                    .flex_col()
                    .gap(px(12.0))
                    .shadow_lg()
                    // Title
                    .child(
                        div()
                            .text_base()
                            .text_color(text_primary)
                            .child("Per-App Shortcuts"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(text_sec)
                            .child("Pick a running application to assign custom shortcuts."),
                    )
                    // Running apps list
                    .child(
                        div()
                            .h(px(180.0))
                            .overflow_y_scroll()
                            .flex_col()
                            .gap(px(2.0))
                            .children(self.running_apps.iter().enumerate().map(|(i, app)| {
                                let is_sel = self
                                    .selected_running_app
                                    .as_ref()
                                    .map_or(false, |a| a.executable == app.executable);
                                let exe = app.executable.clone();
                                let name = app.name.clone();
                                div()
                                    .id(ElementId::Integer((5000 + i) as u64))
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .when(is_sel, |d| d.bg(rgba_col(16, 96, 255, 25)))
                                    .hover(|s| s.bg(rgba_col(128, 128, 128, 20)))
                                    .text_xs()
                                    .text_color(if is_sel { accent_blue } else { text_primary })
                                    .child(format!("{} ({})", name, exe))
                                    .on_click(cx.listener(move |this, _e, _win, cx| {
                                        this.selected_running_app = Some(RunningApp {
                                            name: name.clone(),
                                            executable: exe.clone(),
                                            title: name.clone(),
                                        });
                                        cx.notify();
                                    }))
                                    .into_any_element()
                            })),
                    )
                    // Buttons
                    .child(
                        div()
                            .flex()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("add-confirm")
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(accent_blue)
                                    .text_xs()
                                    .text_color(rgb_col(255, 255, 255))
                                    .child("Add")
                                    .hover(|s| s.bg(rgba_col(16, 96, 255, 200)))
                                    .on_click(cx.listener(|this, _e, _win, cx| {
                                        if let Some(sel) = this.selected_running_app.clone() {
                                            let id = sel.executable.replace(".exe", "").to_lowercase();
                                            if !this.config.apps.iter().any(|a| a.id == id) {
                                                let default_actions = this.config.apps[0].actions.clone();
                                                this.config.apps.push(AppProfile {
                                                    id: id.clone(),
                                                    name: sel.name.clone(),
                                                    executable: sel.executable.clone(),
                                                    icon: id.clone(),
                                                    actions: default_actions,
                                                });
                                                this.selected_app_id = id;
                                                let _ = save_config(&this.config);
                                            }
                                        }
                                        this.show_add_app_modal = false;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("add-cancel")
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(rgba_col(128, 128, 128, 30))
                                    .text_xs()
                                    .text_color(text_primary)
                                    .child("Cancel")
                                    .hover(|s| s.bg(rgba_col(128, 128, 128, 55)))
                                    .on_click(cx.listener(|this, _e, _win, cx| {
                                        this.show_add_app_modal = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }

    fn render_shortcut_modal(
        &self,
        cx:           &mut Context<Self>,
        accent_blue:  Hsla,
        text_primary: Hsla,
        is_dark:      bool,
    ) -> impl IntoElement {
        let modal_bg   = if is_dark { rgb_col(28, 28, 32) } else { rgb_col(255, 255, 255) };
        let overlay_bg = rgba_col(0, 0, 0, 100);

        div()
            .id("shortcut-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(overlay_bg)
            .child(
                div()
                    .id("shortcut-modal")
                    .w(px(300.0))
                    .bg(modal_bg)
                    .rounded(px(14.0))
                    .p(px(24.0))
                    .flex_col()
                    .gap(px(12.0))
                    .shadow_lg()
                    .child(
                        div()
                            .text_base()
                            .text_color(text_primary)
                            .child("Custom Shortcut"),
                    )
                    .child(
                        div()
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .bg(rgba_col(128, 128, 128, 20))
                            .text_sm()
                            .text_color(text_primary)
                            .child(self.recorded_keys.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("shortcut-save")
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(accent_blue)
                                    .text_xs()
                                    .text_color(rgb_col(255, 255, 255))
                                    .child("Save")
                                    .hover(|s| s.bg(rgba_col(16, 96, 255, 200)))
                                    .on_click(cx.listener(|this, _e, _win, cx| {
                                        if let Some(slot_idx) = this.selected_slot_index {
                                            if let Some(profile) = this
                                                .config
                                                .get_profile_by_id_mut(&this.selected_app_id.clone())
                                            {
                                                if slot_idx < profile.actions.len() {
                                                    profile.actions[slot_idx] = ActionItem {
                                                        label: this.recorded_keys.clone(),
                                                        icon: "play.svg".to_string(),
                                                        r#type: "hotkey".to_string(),
                                                        value: this
                                                            .recorded_keys
                                                            .to_lowercase()
                                                            .replace(' ', ""),
                                                        category: "CUSTOM".to_string(),
                                                    };
                                                    let _ = save_config(&this.config);
                                                }
                                            }
                                        }
                                        this.show_shortcut_modal = false;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("shortcut-cancel")
                                    .px(px(16.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(rgba_col(128, 128, 128, 30))
                                    .text_xs()
                                    .text_color(text_primary)
                                    .child("Cancel")
                                    .hover(|s| s.bg(rgba_col(128, 128, 128, 55)))
                                    .on_click(cx.listener(|this, _e, _win, cx| {
                                        this.show_shortcut_modal = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }
}

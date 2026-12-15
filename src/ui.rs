//! Drawing: custom chrome, rail, dial, source/sink form, telemetry, diagnostics.

use std::collections::VecDeque;

use egui::{
    Align, Align2, Color32, CursorIcon, Layout, Response, RichText, Sense, Shape, Stroke, Ui, Vec2,
    ViewportCommand,
};

use crate::app::App;
use crate::core::access;
use crate::core::config::SourceMode;
use crate::core::sharing::ShareState;
use crate::core::traffic;
use crate::theme::{self, *};

pub fn draw(app: &mut App, ctx: &egui::Context) {
    handle_resize(ctx);

    egui::TopBottomPanel::top("titlebar")
        .exact_height(TITLE_H)
        .frame(egui::Frame::none().fill(BG))
        .show(ctx, |ui| titlebar(app, ui));

    egui::SidePanel::left("rail")
        .exact_width(RAIL_W)
        .resizable(false)
        .frame(egui::Frame::none().fill(RAIL))
        .show(ctx, |ui| rail(app, ui));

    egui::TopBottomPanel::bottom("logstrip")
        .exact_height(if app.log_open { 200.0 } else { 40.0 })
        .resizable(false)
        .frame(egui::Frame::none().fill(BG))
        .show(ctx, |ui| log_strip(app, ui));

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG))
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| main_area(app, ui));
        });

    if app.update_dialog {
        update_window(app, ctx);
    }
    if app.devices_open {
        devices_window(app, ctx);
    }
    if app.diagnostics_open {
        diagnostics_window(app, ctx);
    }
    if app.traffic_open {
        traffic_window(app, ctx);
    }
}

// ------------------------------------------------------------------ chrome

fn window_button(ui: &mut Ui, glyph: &str, hover: Color32) -> Response {
    let size = Vec2::new(46.0, TITLE_H);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    if response.hovered() {
        painter.rect_filled(rect, 0.0_f32, hover);
    }
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        theme::font(11.0),
        SECOND,
    );
    response
}

fn titlebar(app: &mut App, ui: &mut Ui) {
    let rect = ui.max_rect();
    let drag = ui.interact(rect, ui.id().with("titlebar"), Sense::click_and_drag());
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if drag.double_clicked() {
        toggle_max(ui.ctx());
    }

    ui.painter().text(
        rect.left_center() + Vec2::new(16.0, 0.0),
        Align2::LEFT_CENTER,
        "AELIVRYA",
        theme::mono(9.0),
        DIM,
    );

    let mut layout = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        if window_button(ui, "\u{2715}", Color32::from_rgb(0x4A, 0x1D, 0x22)).clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        if window_button(ui, "\u{25a1}", HAIR_BRIGHT).clicked() {
            toggle_max(ui.ctx());
        }
        if window_button(ui, "\u{2013}", HAIR_BRIGHT).clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true));
        }
    });
    layout.response.rect = rect;
    let _ = app;
}

fn toggle_max(ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
}

fn handle_resize(ctx: &egui::Context) {
    let screen = ctx.screen_rect();
    let edge = 6.0;
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };

    let right = pos.x > screen.right() - edge;
    let bottom = pos.y > screen.bottom() - edge;

    if right && bottom {
        ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
    } else if right {
        ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
    } else if bottom {
        ctx.set_cursor_icon(CursorIcon::ResizeVertical);
    }

    if (right || bottom) && ctx.input(|i| i.pointer.primary_down()) {
        let delta = ctx.input(|i| i.pointer.delta());
        let next = Vec2::new(
            if right {
                (screen.width() + delta.x).max(960.0)
            } else {
                screen.width()
            },
            if bottom {
                (screen.height() + delta.y).max(690.0)
            } else {
                screen.height()
            },
        );
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(next));
    }
}

// -------------------------------------------------------------------- rail

fn rail(app: &mut App, ui: &mut Ui) {
    ui.add_space(22.0);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
        paint_mark(ui.painter(), rect);
    });
    ui.add_space(26.0);

    for mode in [SourceMode::Vpn, SourceMode::Proxy] {
        let active = app.source_mode() == mode;
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(RAIL_W - 24.0, 32.0), Sense::click());
        let painter = ui.painter();
        if active {
            painter.rect_filled(rect, 7.0_f32, Color32::from_rgb(0x12, 0x16, 0x1B));
            painter.rect_stroke(rect, 7.0_f32, Stroke::new(1.0_f32, HAIR_BRIGHT));
            let bar = egui::Rect::from_min_size(
                egui::pos2(rect.left() - 12.0, rect.center().y - 8.0),
                Vec2::new(2.0, 16.0),
            );
            painter.rect_filled(bar, 1.0_f32, ACCENT);
        } else if response.hovered() {
            painter.rect_filled(rect, 7.0_f32, Color32::from_rgb(0x0D, 0x10, 0x14));
        }
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            mode.label(),
            theme::mono(10.0),
            if active { ACCENT } else { MUTED },
        );
        if response.clicked() {
            app.cfg.source_mode = mode.as_str().to_string();
            let _ = app.cfg.save();
        }
        ui.add_space(6.0);
    }

    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        ui.add_space(18.0);
        ui.label(RichText::new("@amirmff").font(theme::mono(9.0)).color(DIM));
        ui.label(
            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                .font(theme::mono(9.0))
                .color(DIM),
        );
    });
}

fn paint_mark(painter: &egui::Painter, rect: egui::Rect) {
    painter.rect_filled(rect, 10.0_f32, ACCENT.gamma_multiply(0.9));
    let c = rect.center();
    let span = rect.width() * 0.34;
    let mut arch = Vec::new();
    for step in 0..=24 {
        let angle = std::f32::consts::PI + std::f32::consts::PI * (step as f32 / 24.0);
        arch.push(c + Vec2::new(angle.cos() * span, angle.sin() * span));
    }
    painter.add(Shape::line(arch, Stroke::new(span * 0.22, BG)));
    painter.line_segment(
        [c + Vec2::new(-span, 0.0), c + Vec2::new(-span, span * 0.55)],
        Stroke::new(span * 0.22, BG),
    );
    painter.line_segment(
        [c + Vec2::new(span, 0.0), c + Vec2::new(span, span * 0.55)],
        Stroke::new(span * 0.22, BG),
    );
    painter.circle_filled(c + Vec2::new(0.0, span * 0.05), span * 0.16, BG);
}

// -------------------------------------------------------------------- main

fn main_area(app: &mut App, ui: &mut Ui) {
    ui.add_space(22.0);
    ui.horizontal(|ui| {
        ui.add_space(PAD);
        ui.vertical(|ui| {
            ui.label(RichText::new("Aelivrya").font(theme::font(24.0)).color(TEXT));
            ui.label(
                RichText::new("VPN Share \u{00b7} your tunnel, everywhere")
                    .font(theme::font(11.0))
                    .color(MUTED),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(PAD);
            if let Some(info) = app.alert.clone() {
                if ui
                    .button(RichText::new("Dismiss").font(theme::font(10.0)).color(BAD))
                    .clicked()
                {
                    app.alert = None;
                }
                ui.label(RichText::new(info).font(theme::font(11.0)).color(BAD));
            }
        });
    });
    ui.add_space(8.0);
    hairline(ui);

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(PAD);
        hero(app, ui);
    });

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(PAD);
        form(app, ui);
    });
}

fn hairline(ui: &mut Ui) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0_f32, HAIR);
}

fn state_color(state: &ShareState) -> Color32 {
    match state {
        ShareState::Stopped => MUTED,
        ShareState::Starting | ShareState::Stopping => WARN,
        ShareState::Running { .. } => OK,
        ShareState::Error(_) => BAD,
    }
}

fn hero(app: &mut App, ui: &mut Ui) {
    let state = app.state();
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(270.0), Sense::hover());
    let time = ui.ctx().input(|input| input.time) as f32;
    dial(ui, rect, &state, time);
    ui.add_space(24.0);

    ui.vertical(|ui| {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.5, state_color(&state));
            ui.add_space(10.0);
            ui.label(
                RichText::new(state.word())
                    .font(theme::font(38.0))
                    .color(TEXT),
            );
        });

        let caption = match &state {
            ShareState::Stopped => "Not sharing. Pick a source and a hotspot adapter.",
            ShareState::Starting => "Negotiating the hotspot\u{2026}",
            ShareState::Running { .. } => "Every client on this hotspot is routed through the tunnel.",
            ShareState::Stopping => "Tearing down the hotspot\u{2026}",
            ShareState::Error(message) => message,
        };
        ui.label(RichText::new(caption).font(theme::font(12.0)).color(SECOND));
        ui.add_space(16.0);

        let info = app.sharing.running_info();
        let source = match app.source_mode() {
            SourceMode::Vpn => app
                .source_adapter()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "\u{2014}".into()),
            SourceMode::Proxy => format!(
                "{}:{}",
                if app.cfg.proxy_host.is_empty() {
                    "127.0.0.1"
                } else {
                    &app.cfg.proxy_host
                },
                app.cfg.proxy_port
            ),
        };
        telemetry(ui, "SOURCE", source);

        let hotspot = if info.hotspot_adapter.is_empty() {
            app.hotspot_adapter()
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "Auto".into())
        } else if info.matches_request {
            info.hotspot_adapter.clone()
        } else {
            format!("{} (requested {})", info.hotspot_adapter, info.requested_adapter)
        };
        telemetry(ui, "HOTSPOT", hotspot);
        telemetry(
            ui,
            "DEVICES",
            format!(
                "{} connected \u{00b7} {} blocked",
                app.clients.len(),
                app.blocked_ips.len()
            ),
        );
        if app.sharing.is_running() {
            let t = app.meter.traffic();
            telemetry(
                ui,
                "DOWN",
                format!(
                    "{}  \u{00b7}  {}",
                    traffic::rate(t.rate_in),
                    traffic::bytes(t.total_in)
                ),
            );
            telemetry(
                ui,
                "UP",
                format!(
                    "{}  \u{00b7}  {}",
                    traffic::rate(t.rate_out),
                    traffic::bytes(t.total_out)
                ),
            );
        }
        if app.source_mode() == SourceMode::Proxy {
            telemetry(ui, "RELAY", app.relay_port().to_string());
        }

        ui.add_space(16.0);
        let running = matches!(state, ShareState::Running { .. });
        let busy = app.sharing.is_busy();
        let label = if running { "Stop sharing" } else { "Start sharing" };
        let button = egui::Button::new(
            RichText::new(label)
                .font(theme::font(13.0))
                .color(if running { BAD } else { BG }),
        )
        .min_size(Vec2::new(214.0, 42.0))
        .fill(if running {
            Color32::from_rgb(0x1B, 0x10, 0x13)
        } else {
            Color32::from_rgb(0xED, 0xEF, 0xF2)
        });

        if ui.add_enabled(!busy, button).clicked() {
            if running {
                app.stop();
            } else {
                app.start();
            }
        }
    });
}

fn telemetry(ui: &mut Ui, label: &str, value: String) {
    let width = 470.0;
    ui.horizontal(|ui| {
        ui.set_width(width);
        ui.label(RichText::new(label).font(theme::mono(9.0)).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).font(theme::mono(11.0)).color(TEXT));
        });
    });
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0.0_f32, HAIR);
    ui.add_space(6.0);
}

fn dial(ui: &mut Ui, rect: egui::Rect, state: &ShareState, time: f32) {
    let painter = ui.painter();
    let c = rect.center();
    let r = 126.0;

    let mut mesh = egui::Mesh::default();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: c,
        uv: egui::epaint::WHITE_UV,
        color: Color32::from_rgba_unmultiplied(0xA7, 0x8B, 0xFA, 30),
    });
    let steps = 72u32;
    for step in 0..=steps {
        let angle = step as f32 / steps as f32 * std::f32::consts::TAU;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: c + Vec2::new(angle.cos(), angle.sin()) * r * 1.02,
            uv: egui::epaint::WHITE_UV,
            color: Color32::TRANSPARENT,
        });
    }
    for step in 1..=steps {
        mesh.add_triangle(0, step, step + 1);
    }
    painter.add(egui::Shape::mesh(mesh));

    // Bezel: a dark outer ring plus a soft specular arc along the top, which reads as depth.
    painter.circle_stroke(c, r + 3.0, Stroke::new(2.0_f32, Color32::from_rgb(0x0E, 0x12, 0x17)));
    painter.circle_stroke(c, r + 1.0, Stroke::new(1.0_f32, Color32::from_rgb(0x16, 0x1B, 0x22)));
    let mut specular = Vec::new();
    for step in 0..=24 {
        let angle = std::f32::consts::PI * (1.05 + 0.9 * step as f32 / 24.0);
        specular.push(c + Vec2::new(angle.cos(), angle.sin()) * (r + 1.0));
    }
    painter.add(Shape::line(
        specular,
        Stroke::new(1.0_f32, Color32::from_rgb(0x2B, 0x33, 0x3E)),
    ));
    painter.circle_stroke(c, r, Stroke::new(1.0_f32, HAIR));

    for i in 0..72 {
        let angle = (i as f32 * 5.0 - 90.0).to_radians();
        let major = i % 6 == 0;
        let inner = r - if major { 18.0 } else { 12.0 };
        let outer = r - 6.0;
        let dir = Vec2::new(angle.cos(), angle.sin());
        painter.line_segment(
            [c + dir * inner, c + dir * outer],
            Stroke::new(1.0_f32, if major { HAIR_BRIGHT } else { HAIR }),
        );
    }

    let tint = state_color(state);
    match state {
        ShareState::Running { .. } => {
            // Gentle breathing ring while live.
            let pulse = 0.5 + 0.5 * (time * 1.6).sin();
            painter.circle_stroke(c, r, Stroke::new(1.5_f32 + pulse * 1.5, tint));
        }
        ShareState::Error(_) => {
            painter.circle_stroke(c, r, Stroke::new(2.0_f32, tint));
        }
        ShareState::Starting | ShareState::Stopping => {
            // A sweeping arc so the transitional state is visibly moving.
            let start = (time * 260.0) % 360.0;
            let mut points = Vec::new();
            for step in 0..=40 {
                let angle = (start + 90.0 * step as f32 / 40.0).to_radians();
                points.push(c + Vec2::new(angle.cos(), angle.sin()) * r);
            }
            painter.add(Shape::line(points, Stroke::new(2.5_f32, tint)));
        }
        ShareState::Stopped => {}
    }

    let span = 24.0;
    let mut arch = Vec::new();
    for step in 0..=28 {
        let angle = std::f32::consts::PI + std::f32::consts::PI * (step as f32 / 28.0);
        arch.push(c + Vec2::new(angle.cos() * span, angle.sin() * span * 0.95) - Vec2::new(0.0, 28.0));
    }
    painter.add(Shape::line(arch, Stroke::new(3.0_f32, tint)));
    for side in [-1.0f32, 1.0] {
        let x = c.x + side * span;
        painter.line_segment(
            [egui::pos2(x, c.y - 28.0), egui::pos2(x, c.y - 5.0)],
            Stroke::new(3.0_f32, tint),
        );
    }
    painter.circle_filled(c + Vec2::new(0.0, -7.0), 4.5, tint);

    painter.text(
        c + Vec2::new(0.0, 56.0),
        Align2::CENTER_CENTER,
        state.sub().to_uppercase(),
        theme::mono(10.0),
        if matches!(state, ShareState::Stopped) {
            MUTED
        } else {
            tint
        },
    );
}

// -------------------------------------------------------------------- form

fn field_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::mono(9.0)).color(MUTED));
}

fn form(app: &mut App, ui: &mut Ui) {
    let adapters: Vec<(String, String)> = app
        .adapters
        .iter()
        .map(|a| (a.guid.clone(), a.display()))
        .collect();
    let wifi: Vec<(String, String)> = app
        .wifi_adapters()
        .into_iter()
        .map(|a| {
            (
                a.guid.clone(),
                format!("{} [{}]", a.name, if a.up { "Up" } else { "Down" }),
            )
        })
        .collect();

    ui.columns(3, |columns| {
        // ---- SOURCE -------------------------------------------------------
        field_label(&mut columns[0], "SOURCE \u{00b7} WHERE TRAFFIC LEAVES");
        match app.source_mode() {
            SourceMode::Vpn => {
                combo(
                    &mut columns[0],
                    "source-vpn",
                    &mut app.cfg.source_adapter_guid,
                    &adapters,
                    "Select a VPN adapter",
                );
                columns[0].add_space(4.0);
                columns[0].label(
                    RichText::new("The adapter's own connection profile is shared - if it is down, start the VPN first.")
                        .font(theme::font(9.0))
                        .color(DIM),
                );
            }
            SourceMode::Proxy => {
                columns[0].horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.cfg.proxy_host)
                            .desired_width(150.0)
                            .font(theme::mono(11.0)),
                    );
                    ui.label(RichText::new(":").font(theme::mono(11.0)).color(MUTED));
                    let mut port = app.cfg.proxy_port.to_string();
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut port)
                                .desired_width(60.0)
                                .font(theme::mono(11.0)),
                        )
                        .changed()
                    {
                        app.cfg.proxy_port = port.parse().unwrap_or(app.cfg.proxy_port);
                    }
                });
                columns[0].add_space(4.0);
                columns[0].label(
                    RichText::new("Clients set this PC as their HTTP proxy; traffic exits through your local proxy client.")
                        .font(theme::font(9.0))
                        .color(DIM),
                );
            }
        }

        // ---- SINK ---------------------------------------------------------
        field_label(&mut columns[1], "HOTSPOT \u{00b7} THE RADIO THAT BROADCASTS");
        let mut hotspot_options = vec![(String::new(), "Auto (let Windows choose)".to_string())];
        hotspot_options.extend(wifi.iter().cloned());
        combo(
            &mut columns[1],
            "sink",
            &mut app.cfg.hotspot_adapter_guid,
            &hotspot_options,
            "Auto",
        );
        columns[1].add_space(10.0);
        field_label(&mut columns[1], "NETWORK NAME");
        columns[1].add(
            egui::TextEdit::singleline(&mut app.cfg.hotspot_ssid)
                .desired_width(f32::INFINITY)
                .font(theme::font(12.0)),
        );

        // ---- credentials ---------------------------------------------------
        field_label(&mut columns[2], "PASSWORD");
        columns[2].add(
            egui::TextEdit::singleline(&mut app.cfg.hotspot_password)
                .password(true)
                .desired_width(f32::INFINITY)
                .font(theme::font(12.0)),
        );
        columns[2].add_space(10.0);
        field_label(&mut columns[2], "BAND");
        combo_static(
            &mut columns[2],
            "band",
            &mut app.cfg.hotspot_band,
            &[
                ("2.4".to_string(), "2.4 GHz (recommended)".to_string()),
                ("5".to_string(), "5 GHz".to_string()),
                ("auto".to_string(), "Auto".to_string()),
            ],
        );
    });
}

fn combo(ui: &mut Ui, id: &str, value: &mut String, options: &[(String, String)], empty: &str) {
    let selected = options
        .iter()
        .find(|(key, _)| key == value)
        .map(|(_, label)| label.clone())
        .unwrap_or_else(|| empty.to_string());

    egui::ComboBox::from_id_salt(id)
        .selected_text(selected)
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (key, label) in options {
                ui.selectable_value(value, key.clone(), label.clone());
            }
        });
}

fn combo_static(ui: &mut Ui, id: &str, value: &mut String, options: &[(String, String)]) {
    let selected = options
        .iter()
        .find(|(key, _)| key == value)
        .map(|(_, label)| label.clone())
        .unwrap_or_else(|| value.clone());

    egui::ComboBox::from_id_salt(id)
        .selected_text(selected)
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (key, label) in options {
                ui.selectable_value(value, key.clone(), label.clone());
            }
        });
}

// --------------------------------------------------------------------- log

fn log_strip(app: &mut App, ui: &mut Ui) {
    hairline(ui);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(PAD);
        let arrow = if app.log_open { "\u{25be}" } else { "\u{25b8}" };
        if ui
            .button(RichText::new(arrow).font(theme::mono(10.0)).color(MUTED))
            .clicked()
        {
            app.log_open = !app.log_open;
        }
        let last = app.log.last().unwrap_or_else(|| "no output yet".into());
        let mut preview: String = last.chars().take(72).collect();
        if last.chars().count() > 72 {
            preview.push_str("...");
        }
        ui.label(
            RichText::new(format!("LOG   {preview}"))
                .font(theme::mono(10.0))
                .color(MUTED),
        );

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(PAD);
            if let Some(release) = app.update.clone() {
                let chip = egui::Button::new(
                    RichText::new(format!("UPDATE {}", release.version))
                        .font(theme::mono(9.0))
                        .color(BG),
                )
                .fill(ACCENT);
                if ui.add(chip).clicked() {
                    app.update_dialog = true;
                }
            }
            if ui
                .button(RichText::new("Traffic").font(theme::font(10.0)))
                .clicked()
            {
                app.traffic_open = true;
            }
            if ui
                .button(RichText::new("Diagnostics").font(theme::font(10.0)))
                .clicked()
            {
                app.diagnostics_open = true;
            }
            if ui.button(RichText::new("Devices").font(theme::font(10.0))).clicked() {
                app.devices_open = true;
            }
            if ui.button(RichText::new("Save").font(theme::font(10.0))).clicked() {
                app.save();
            }
            if !app.elevated {
                ui.label(RichText::new("not elevated").font(theme::mono(9.0)).color(BAD));
            }
        });
    });

    if app.log_open {
        egui::ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for line in app.log.snapshot() {
                    let tint = second_for(&line);
                    ui.label(RichText::new(line).font(theme::mono(10.0)).color(tint));
                }
            });
    }
}

fn second_for(line: &str) -> Color32 {
    if line.contains("ERROR") {
        BAD
    } else if line.contains("WARN") {
        WARN
    } else {
        Color32::from_rgb(0x8E, 0x97, 0xA3)
    }
}

// ----------------------------------------------------------------- windows

fn devices_window(app: &mut App, ctx: &egui::Context) {
    let mut open = app.devices_open;
    egui::Window::new(RichText::new("Devices").color(TEXT).font(theme::font(18.0)))
        .open(&mut open)
        .resizable(true)
        .default_size([560.0, 420.0])
        .frame(
            egui::Frame::none()
                .fill(BG)
                .stroke(Stroke::new(1.0_f32, HAIR))
                .inner_margin(12.0),
        )
        .show(ctx, |ui| devices_body(app, ui));
    app.devices_open = open;
}

fn devices_body(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        field_label(ui, "LIMIT");
        let limit = ui.add(
            egui::TextEdit::singleline(&mut app.limit_text)
                .desired_width(36.0)
                .font(theme::mono(10.0)),
        );
        if limit.changed() {
            app.cfg.max_devices = app.limit_text.trim().parse().unwrap_or(0);
            let _ = app.cfg.save();
        }
        ui.add_space(8.0);
        let mut whitelist = app.cfg.whitelist_only;
        if ui
            .checkbox(
                &mut whitelist,
                RichText::new("Allow only listed MACs").font(theme::font(10.0)),
            )
            .changed()
        {
            app.cfg.whitelist_only = whitelist;
            let _ = app.cfg.save();
            app.enforce();
        }
        ui.add_space(8.0);
        if ui.button(RichText::new("Apply").font(theme::font(10.0))).clicked() {
            app.enforce();
        }
        if ui
            .button(RichText::new("Clear blocks").font(theme::font(10.0)))
            .clicked()
        {
            app.clear_blocks();
        }
    });

    ui.add_space(6.0);
    ui.label(
        RichText::new(format!(
            "{} connected \u{00b7} {} blocked \u{00b7} hotspot 192.168.137.0/24",
            app.clients.len(),
            app.blocked_ips.len()
        ))
        .font(theme::mono(9.0))
        .color(MUTED),
    );
    ui.add_space(4.0);

    egui::CollapsingHeader::new(
        RichText::new("MAC lists \u{00b7} allowed and banned addresses")
            .font(theme::mono(9.0))
            .color(MUTED),
    )
    .id_salt("mac-lists")
    .show(ui, |ui| {
        field_label(ui, "ALLOWED");
        let mut allowed = app.cfg.whitelist_macs.clone();
        if ui
            .add(
                egui::TextEdit::multiline(&mut allowed)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .font(theme::mono(10.0))
                    .hint_text("AA:BB:CC:DD:EE:FF, \u{2026}"),
            )
            .changed()
        {
            app.cfg.whitelist_macs = allowed;
            let _ = app.cfg.save();
            app.enforce();
        }
        field_label(ui, "BANNED");
        let mut banned = app.cfg.banned_macs.clone();
        if ui
            .add(
                egui::TextEdit::multiline(&mut banned)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .font(theme::mono(10.0))
                    .hint_text("AA:BB:CC:DD:EE:FF, \u{2026}"),
            )
            .changed()
        {
            app.cfg.banned_macs = banned;
            let _ = app.cfg.save();
            app.enforce();
        }
    });

    ui.add_space(6.0);

    if app.clients.is_empty() {
        ui.label(
            RichText::new("No devices on the hotspot yet.")
                .font(theme::font(11.0))
                .color(MUTED),
        );
        return;
    }

    let mut action: Option<(String, DeviceAction)> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for client in &app.clients {
                let mac = access::normalise_mac(&client.mac);
                let banned = access::parse_list(&app.cfg.banned_macs).contains(&mac);
                let kicked = app.kicked.contains(&mac);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("\u{25cf}").font(theme::font(8.0)).color(if banned || kicked {
                        BAD
                    } else {
                        OK
                    }));
                    ui.label(
                        RichText::new(format!("{}   {}", client.ip, client.mac))
                            .font(theme::mono(10.0))
                            .color(TEXT),
                    );
                    if kicked {
                        ui.label(RichText::new("kicked").font(theme::mono(9.0)).color(WARN));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if banned || kicked {
                            if ui.small_button("Allow").clicked() {
                                action = Some((client.mac.clone(), DeviceAction::Allow));
                            }
                        } else {
                            if ui.small_button("Ban").clicked() {
                                action = Some((client.mac.clone(), DeviceAction::Ban));
                            }
                            if ui.small_button("Kick").clicked() {
                                action = Some((client.mac.clone(), DeviceAction::Kick));
                            }
                        }
                    });
                });
            }
        });

    if let Some((mac, what)) = action {
        match what {
            DeviceAction::Kick => app.kick(&mac),
            DeviceAction::Ban => app.ban(&mac),
            DeviceAction::Allow => app.allow(&mac),
        }
    }
}

#[derive(Clone, Copy)]
enum DeviceAction {
    Kick,
    Ban,
    Allow,
}

fn diagnostics_window(app: &mut App, ctx: &egui::Context) {
    let mut open = app.diagnostics_open;
    egui::Window::new(
        RichText::new("Diagnostics")
            .color(TEXT)
            .font(theme::font(18.0)),
    )
    .open(&mut open)
    .resizable(true)
    .default_size([640.0, 460.0])
    .frame(
        egui::Frame::none()
            .fill(BG)
            .stroke(Stroke::new(1.0_f32, HAIR))
            .inner_margin(12.0),
    )
    .show(ctx, |ui| {
        ui.label(
            RichText::new(format!(
                "elevated: {}   adapters: {}   state: {}",
                app.elevated,
                app.adapters.len(),
                app.state().word()
            ))
            .font(theme::mono(9.0))
            .color(MUTED),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(format!("source: {:?}   sink: {}", app.source_mode(), {
                app.hotspot_adapter().map(|a| a.name.clone()).unwrap_or_else(|| "Auto".into())
            }))
            .font(theme::mono(9.0))
            .color(MUTED),
        );
        ui.add_space(8.0);
        hairline(ui);
        ui.add_space(6.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for adapter in &app.adapters {
                    ui.label(
                        RichText::new(format!(
                            "{:<9} {:<28} {:<15} {}",
                            adapter.kind.label(),
                            adapter.name,
                            adapter.ipv4.clone().unwrap_or_else(|| "-".into()),
                            if adapter.up { "up" } else { "down" }
                        ))
                        .font(theme::mono(9.0))
                        .color(if adapter.up { SECOND } else { DIM }),
                    );
                }
                ui.add_space(8.0);
                for line in app.log.snapshot().iter().rev().take(120).rev() {
                    let tint = second_for(line);
                    ui.label(RichText::new(line).font(theme::mono(9.0)).color(tint));
                }
            });
    });
    app.diagnostics_open = open;
}

fn update_window(app: &mut App, ctx: &egui::Context) {
    let Some(release) = app.update.clone() else {
        app.update_dialog = false;
        return;
    };

    let mut open = app.update_dialog;
    egui::Window::new(
        RichText::new(format!("Aelivrya {}", release.version))
            .color(TEXT)
            .font(theme::font(18.0)),
    )
    .open(&mut open)
    .resizable(true)
    .default_size([520.0, 380.0])
    .frame(
        egui::Frame::none()
            .fill(BG)
            .stroke(Stroke::new(1.0_f32, HAIR))
            .inner_margin(16.0),
    )
    .show(ctx, |ui| {
        ui.label(
            RichText::new(format!("you are running {}", env!("CARGO_PKG_VERSION")))
                .font(theme::mono(9.0))
                .color(MUTED),
        );
        ui.add_space(10.0);

        egui::ScrollArea::vertical()
            .max_height(220.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    RichText::new(if release.notes.is_empty() {
                        "No release notes.".to_string()
                    } else {
                        release.notes.clone()
                    })
                    .font(theme::mono(10.0))
                    .color(SECOND),
                );
            });

        ui.add_space(10.0);
        if let Some(status) = &app.update_status {
            ui.label(RichText::new(status).font(theme::mono(9.0)).color(MUTED));
            ui.add_space(6.0);
        }

        ui.horizontal(|ui| {
            let busy = app.update_busy;
            let button = egui::Button::new(
                RichText::new("Download and restart")
                    .font(theme::font(12.0))
                    .color(BG),
            )
            .min_size(Vec2::new(190.0, 34.0))
            .fill(Color32::from_rgb(0xED, 0xEF, 0xF2));

            if ui.add_enabled(!busy, button).clicked() {
                app.begin_update();
            }
            if ui.button(RichText::new("Later").font(theme::font(11.0))).clicked() {
                app.update_dialog = false;
            }
        });

        ui.add_space(4.0);
        ui.label(
            RichText::new("github.com/amirmff/Aelivrya-native")
                .font(theme::mono(9.0))
                .color(DIM),
        );
    });
    app.update_dialog = open;
}

fn traffic_window(app: &mut App, ctx: &egui::Context) {
    let mut open = app.traffic_open;
    egui::Window::new(RichText::new("Traffic").color(TEXT).font(theme::font(18.0)))
        .open(&mut open)
        .resizable(true)
        .default_size([540.0, 430.0])
        .frame(
            egui::Frame::none()
                .fill(BG)
                .stroke(Stroke::new(1.0_f32, HAIR))
                .inner_margin(14.0),
        )
        .show(ctx, |ui| {
            let t = app.meter.traffic().clone();
            if !t.sampled {
                ui.label(
                    RichText::new("Start sharing to measure traffic.")
                        .font(theme::font(11.0))
                        .color(MUTED),
                );
                return;
            }

            ui.horizontal(|ui| {
                traffic_stat(ui, "DOWN", traffic::rate(t.rate_in), traffic::bytes(t.total_in), OK);
                ui.add_space(28.0);
                traffic_stat(ui, "UP", traffic::rate(t.rate_out), traffic::bytes(t.total_out), ACCENT);
            });

            ui.add_space(12.0);
            sparkline(ui, &t.history_in, OK, "download");
            ui.add_space(10.0);
            sparkline(ui, &t.history_out, ACCENT, "upload");

            ui.add_space(10.0);
            ui.label(
                RichText::new(
                    "Totals are for the hotspot interface. Windows exposes no per-client byte \
                     counters, so per-device figures are not available.",
                )
                .font(theme::font(9.0))
                .color(DIM),
            );
        });
    app.traffic_open = open;
}

fn traffic_stat(ui: &mut Ui, label: &str, rate: String, total: String, color: Color32) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).font(theme::mono(9.0)).color(MUTED));
        ui.label(RichText::new(rate).font(theme::font(24.0)).color(color));
        ui.label(RichText::new(total).font(theme::mono(10.0)).color(SECOND));
    });
}

fn sparkline(ui: &mut Ui, data: &VecDeque<f32>, color: Color32, caption: &str) {
    ui.label(RichText::new(caption).font(theme::mono(9.0)).color(DIM));
    let height = 64.0;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0_f32, Color32::from_rgb(0x0C, 0x0F, 0x13));

    for step in 1..4 {
        let y = rect.top() + rect.height() * step as f32 / 4.0;
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0_f32, HAIR),
        );
    }

    if data.len() < 2 {
        return;
    }

    let peak = data.iter().cloned().fold(0.0f32, f32::max).max(1.0);
    let step = rect.width() / (data.len() - 1).max(1) as f32;
    let mut points = Vec::with_capacity(data.len());
    for (index, value) in data.iter().enumerate() {
        let x = rect.left() + index as f32 * step;
        let y = rect.bottom() - 4.0 - (value / peak) * (rect.height() - 8.0);
        points.push(egui::pos2(x, y));
    }

    let mut area = points.clone();
    area.push(egui::pos2(rect.right(), rect.bottom()));
    area.push(egui::pos2(rect.left(), rect.bottom()));
    painter.add(Shape::convex_polygon(
        area,
        color.gamma_multiply(0.18),
        Stroke::NONE,
    ));
    painter.add(Shape::line(points, Stroke::new(1.5_f32, color)));
}

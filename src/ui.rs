//! Drawing: custom chrome, rail, dial, form, log and the devices window.

use egui::{
    Align, Align2, Color32, CursorIcon, Layout, Response, RichText, Sense, Shape, Stroke, Ui, Vec2,
    ViewportCommand,
};

use crate::app::{App, Mode};
use crate::core::access;
use crate::core::sharing::ShareState;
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
        let mut open = app.devices_open;
        egui::Window::new(RichText::new("Devices").color(TEXT).font(theme::font(18.0)))
            .open(&mut open)
            .resizable(true)
            .default_size([560.0, 420.0])
            .frame(egui::Frame::none().fill(BG).stroke(Stroke::new(1.0_f32, HAIR)))
            .show(ctx, |ui| devices(app, ui));
        app.devices_open = open;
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

/// South/east edges only for now: growing a window needs no origin move, shrinking from the
/// north/west edge does, and that needs `OuterPosition` support in the next pass.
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
            if right { (screen.width() + delta.x).max(960.0) } else { screen.width() },
            if bottom { (screen.height() + delta.y).max(690.0) } else { screen.height() },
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

    for mode in [Mode::Vpn, Mode::Proxy] {
        let active = app.mode == mode;
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(RAIL_W - 24.0, 32.0), Sense::click());
        let painter = ui.painter();
        if active {
            painter.rect_filled(rect, 7.0_f32, Color32::from_rgb(0x12, 0x16, 0x1B));
            painter.rect_stroke(rect, 7.0_f32, Stroke::new(1.0_f32, HAIR_BRIGHT));
            // accent marker on the rail's outer edge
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
            app.mode = mode;
            app.cfg.sharing_mode = mode.to_config().into();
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

/// The mark, painted rather than rasterised: egui antialiases it at any DPI.
fn paint_mark(painter: &egui::Painter, rect: egui::Rect) {
    let radius = 10.0;
    painter.rect_filled(rect, radius, ACCENT.gamma_multiply(0.9));
    let c = rect.center();
    let span = rect.width() * 0.34;
    let top = c.y - span * 0.15;
    painter.circle_stroke(c + Vec2::new(0.0, span * 0.25), span * 0.42, Stroke::new(0.0_f32, BG));
    let mut arch = Vec::new();
    for step in 0..=24 {
        let angle = std::f32::consts::PI + std::f32::consts::PI * (step as f32 / 24.0);
        arch.push(c + Vec2::new(angle.cos() * span, angle.sin() * span) + Vec2::new(0.0, 0.0));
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
    let _ = top;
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

    ui.add_space(14.0);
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

fn hero(app: &mut App, ui: &mut Ui) {
    let state = app.state();
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(280.0), Sense::hover());
    dial(ui, rect, &state);
    ui.add_space(24.0);

    ui.vertical(|ui| {
        ui.add_space(14.0);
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
            ShareState::Stopped => "Not sharing. Pick an interface, then start.",
            ShareState::Starting => "Negotiating the hotspot and relay\u{2026}",
            ShareState::Running { .. } => "Every client on this hotspot is routed through the tunnel.",
            ShareState::Stopping => "Tearing down the hotspot\u{2026}",
            ShareState::Error(message) => message,
        };
        ui.label(RichText::new(caption).font(theme::font(12.0)).color(SECOND));
        ui.add_space(18.0);

        telemetry(app, ui, "INTERFACE", interface_label(app));
        telemetry(app, ui, "CLIENTS", app.clients.len().to_string());
        if app.mode == Mode::Proxy {
            telemetry(app, ui, "RELAY PORT", app.relay_port().to_string());
        }

        ui.add_space(20.0);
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

        ui.add_space(8.0);
        ui.label(
            RichText::new("Requires your VPN client to be connected first.")
                .font(theme::font(10.0))
                .color(MUTED),
        );
    });
}

fn interface_label(app: &App) -> String {
    if app.mode == Mode::Proxy {
        if app.cfg.source_adapter.is_empty() {
            "\u{2014}".into()
        } else {
            app.cfg.source_adapter.clone()
        }
    } else if app.cfg.vpn_adapter.is_empty() {
        "\u{2014}".into()
    } else {
        app.cfg.vpn_adapter.clone()
    }
}

fn telemetry(app: &App, ui: &mut Ui, label: &str, value: String) {
    let _ = app;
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

fn state_color(state: &ShareState) -> Color32 {
    match state {
        ShareState::Stopped => MUTED,
        ShareState::Starting | ShareState::Stopping => WARN,
        ShareState::Running { .. } => OK,
        ShareState::Error(_) => BAD,
    }
}

fn dial(ui: &mut Ui, rect: egui::Rect, state: &ShareState) {
    let painter = ui.painter();
    let c = rect.center();
    let r = 130.0;

    // Smooth radial glow: a triangle fan with per-vertex alpha. Stacked circles band badly.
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
        ShareState::Running { .. } | ShareState::Error(_) => {
            painter.circle_stroke(c, r, Stroke::new(2.0_f32, tint));
        }
        ShareState::Starting | ShareState::Stopping => {
            let start = 0.0;
            let mut points = Vec::new();
            for step in 0..=32 {
                let angle = (start + 72.0 * step as f32 / 32.0).to_radians();
                points.push(c + Vec2::new(angle.cos(), angle.sin()) * r);
            }
            painter.add(Shape::line(points, Stroke::new(2.0_f32, tint)));
        }
        ShareState::Stopped => {}
    }

    // tunnel glyph
    let span = 26.0;
    let mut arch = Vec::new();
    for step in 0..=28 {
        let angle = std::f32::consts::PI + std::f32::consts::PI * (step as f32 / 28.0);
        arch.push(c + Vec2::new(angle.cos() * span, angle.sin() * span * 0.95) - Vec2::new(0.0, 30.0));
    }
    painter.add(Shape::line(arch, Stroke::new(3.0_f32, tint)));
    for side in [-1.0f32, 1.0] {
        let x = c.x + side * span;
        painter.line_segment(
            [egui::pos2(x, c.y - 30.0), egui::pos2(x, c.y - 6.0)],
            Stroke::new(3.0_f32, tint),
        );
    }
    painter.circle_filled(c + Vec2::new(0.0, -8.0), 5.0, tint);

    painter.text(
        c + Vec2::new(0.0, 58.0),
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

fn form(app: &mut App, ui: &mut Ui) {
    let adapters: Vec<(String, String)> = app
        .adapters
        .iter()
        .map(|a| (a.name.clone(), a.display()))
        .collect();

    ui.columns(3, |columns| {
        field_label(&mut columns[0], "UPLINK \u{00b7} WHERE THE VPN CONNECTS");
        combo(&mut columns[0], "uplink", &mut app.cfg.source_adapter, &adapters);
        columns[0].add_space(12.0);
        field_label(&mut columns[0], "VPN ADAPTER \u{00b7} SHARED WITH CLIENTS");
        combo(&mut columns[0], "vpn", &mut app.cfg.vpn_adapter, &adapters);

        field_label(&mut columns[1], "NETWORK NAME");
        columns[1].add(
            egui::TextEdit::singleline(&mut app.cfg.hotspot_ssid)
                .desired_width(f32::INFINITY)
                .font(theme::font(12.0)),
        );
        columns[1].add_space(12.0);
        field_label(&mut columns[1], "PASSWORD");
        columns[1].add(
            egui::TextEdit::singleline(&mut app.cfg.hotspot_password)
                .password(true)
                .desired_width(f32::INFINITY)
                .font(theme::font(12.0)),
        );

        field_label(&mut columns[2], "BAND");
        egui::ComboBox::from_id_salt("band")
            .selected_text(match app.cfg.hotspot_band.as_str() {
                "5" => "5 GHz",
                "auto" => "Auto",
                _ => "2.4 GHz (recommended)",
            })
            .show_ui(&mut columns[2], |ui| {
                for (value, label) in [("2.4", "2.4 GHz (recommended)"), ("5", "5 GHz"), ("auto", "Auto")] {
                    ui.selectable_value(&mut app.cfg.hotspot_band, value.to_string(), label);
                }
            });
        columns[2].add_space(12.0);
        field_label(&mut columns[2], "HOTSPOT ADAPTER");
        let mut hotspot = app.cfg.hotspot_adapter.clone();
        let mut options = vec![(String::new(), "(Auto-detect)".to_string())];
        options.extend(adapters.iter().cloned());
        egui::ComboBox::from_id_salt("hotspot")
            .selected_text(if hotspot.is_empty() {
                "(Auto-detect)".to_string()
            } else {
                hotspot.clone()
            })
            .show_ui(&mut columns[2], |ui| {
                for (name, label) in &options {
                    ui.selectable_value(&mut hotspot, name.clone(), label.clone());
                }
            });
        app.cfg.hotspot_adapter = hotspot;
    });


}

fn field_label(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::mono(9.0)).color(MUTED));
}

fn combo(ui: &mut Ui, id: &str, value: &mut String, options: &[(String, String)]) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(if value.is_empty() {
            "(none)".to_string()
        } else {
            value.clone()
        })
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (name, label) in options {
                ui.selectable_value(value, name.clone(), label.clone());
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
        ui.label(
            RichText::new(format!("LOG   {last}"))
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

// ----------------------------------------------------------------- devices

fn devices(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("LIMIT").font(theme::mono(9.0)).color(MUTED));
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
            .checkbox(&mut whitelist, RichText::new("Allow only listed MACs").font(theme::font(10.0)))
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
        if ui.button(RichText::new("Clear blocks").font(theme::font(10.0))).clicked() {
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
    ui.add_space(6.0);

    if app.clients.is_empty() {
        ui.label(
            RichText::new("No devices on the hotspot yet.")
                .font(theme::font(11.0))
                .color(MUTED),
        );
        return;
    }

    let mut action: Option<(String, bool)> = None;
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        for client in &app.clients {
            let banned = access::parse_list(&app.cfg.banned_macs)
                .iter()
                .any(|m| m == &access::normalise_mac(&client.mac));
            ui.horizontal(|ui| {
                ui.label(RichText::new("\u{25cf}").font(theme::font(8.0)).color(OK));
                ui.label(
                    RichText::new(format!("{}   {}", client.ip, client.mac))
                        .font(theme::mono(10.0))
                        .color(TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if banned {
                        if ui.small_button("Allow").clicked() {
                            action = Some((client.mac.clone(), false));
                        }
                    } else if ui.small_button("Ban").clicked() {
                        action = Some((client.mac.clone(), true));
                    }
                });
            });
        }
    });

    if let Some((mac, ban)) = action {
        if ban {
            app.ban(&mac);
        } else {
            app.allow(&mac);
        }
    }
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
    .frame(egui::Frame::none().fill(BG).stroke(Stroke::new(1.0_f32, HAIR)).inner_margin(16.0))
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
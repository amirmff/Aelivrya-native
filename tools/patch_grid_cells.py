import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\ui.rs"
text = io.open(path, encoding="utf-8").read()


def sub(old, new):
    global text
    if old not in text:
        raise SystemExit("anchor missing: " + old[:70])
    text = text.replace(old, new, 1)


# --- fixed-height control cells so every row lines up exactly -----------------
sub(
    "const ROW_GAP: f32 = 26.0;",
    "const ROW_GAP: f32 = 26.0;\n/// Every control occupies this height, so captions align across columns.\nconst CONTROL_H: f32 = 34.0;",
)

sub(
    """fn select(
    ui: &mut Ui,
    id: &str,
    width: f32,
    value: &mut String,
    options: &[(String, String)],
    empty: &str,
) {""",
    """fn control_cell(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, CONTROL_H),
        Layout::top_down(Align::Min),
        |ui| {
            ui.set_width(width);
            add(ui);
        },
    );
}

fn select(
    ui: &mut Ui,
    id: &str,
    width: f32,
    value: &mut String,
    options: &[(String, String)],
    empty: &str,
) {""",
)

# wrap each control
sub(
    """                SourceMode::Vpn => {
                    select(
                        ui,
                        "source-vpn",
                        column,
                        &mut app.cfg.source_adapter_guid,
                        &adapters,
                        "Select a VPN adapter",
                    );
                    ui.add_space(ROW_GAP);""",
    """                SourceMode::Vpn => {
                    control_cell(ui, column, |ui| {
                        select(
                            ui,
                            "source-vpn",
                            column,
                            &mut app.cfg.source_adapter_guid,
                            &adapters,
                            "Select a VPN adapter",
                        );
                    });
                    ui.add_space(ROW_GAP);""",
)

sub(
    """                    ui.horizontal(|ui| {
                        let half = (column - 12.0) / 2.0;
                        ui.add(
                            egui::TextEdit::singleline(&mut app.cfg.proxy_host)
                                .desired_width(half)
                                .font(theme::mono(11.0)),
                        );
                        let mut port = app.cfg.proxy_port.to_string();
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut port)
                                    .desired_width(column - half - 10.0)
                                    .font(theme::mono(11.0)),
                            )
                            .changed()
                        {
                            app.cfg.proxy_port = port.parse().unwrap_or(app.cfg.proxy_port);
                        }
                    });""",
    """                    control_cell(ui, column, |ui| {
                        ui.horizontal(|ui| {
                            let half = (column - 12.0) / 2.0;
                            ui.add(
                                egui::TextEdit::singleline(&mut app.cfg.proxy_host)
                                    .desired_width(half)
                                    .font(theme::mono(11.0)),
                            );
                            let mut port = app.cfg.proxy_port.to_string();
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut port)
                                        .desired_width(column - half - 10.0)
                                        .font(theme::mono(11.0)),
                                )
                                .changed()
                            {
                                app.cfg.proxy_port =
                                    port.parse().unwrap_or(app.cfg.proxy_port);
                            }
                        });
                    });""",
)

sub(
    """            select(
                ui,
                "sink",
                column,
                &mut app.cfg.hotspot_adapter_guid,
                &options,
                "Auto",
            );
            ui.add_space(ROW_GAP);
            caption(ui, "NETWORK NAME");
            ui.add(
                egui::TextEdit::singleline(&mut app.cfg.hotspot_ssid)
                    .desired_width(column)
                    .font(theme::font(12.0)),
            );""",
    """            control_cell(ui, column, |ui| {
                select(
                    ui,
                    "sink",
                    column,
                    &mut app.cfg.hotspot_adapter_guid,
                    &options,
                    "Auto",
                );
            });
            ui.add_space(ROW_GAP);
            caption(ui, "NETWORK NAME");
            control_cell(ui, column, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.cfg.hotspot_ssid)
                        .desired_width(column)
                        .font(theme::font(12.0)),
                );
            });""",
)

sub(
    """            caption(ui, "PASSWORD");
            ui.add(
                egui::TextEdit::singleline(&mut app.cfg.hotspot_password)
                    .password(true)
                    .desired_width(column)
                    .font(theme::font(12.0)),
            );
            ui.add_space(ROW_GAP);
            caption(ui, "BAND");
            select(
                ui,
                "band",
                column,
                &mut app.cfg.hotspot_band,
                &[
                    ("2.4".to_string(), "2.4 GHz (recommended)".to_string()),
                    ("5".to_string(), "5 GHz".to_string()),
                    ("auto".to_string(), "Auto".to_string()),
                ],
                "2.4 GHz",
            );""",
    """            caption(ui, "PASSWORD");
            control_cell(ui, column, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.cfg.hotspot_password)
                        .password(true)
                        .desired_width(column)
                        .font(theme::font(12.0)),
                );
            });
            ui.add_space(ROW_GAP);
            caption(ui, "BAND");
            control_cell(ui, column, |ui| {
                select(
                    ui,
                    "band",
                    column,
                    &mut app.cfg.hotspot_band,
                    &[
                        ("2.4".to_string(), "2.4 GHz (recommended)".to_string()),
                        ("5".to_string(), "5 GHz".to_string()),
                        ("auto".to_string(), "Auto".to_string()),
                    ],
                    "2.4 GHz",
                );
            });""",
)

# --- soft vertical backdrop for depth ----------------------------------------
sub(
    """fn main_area(app: &mut App, ui: &mut Ui) {
    ui.add_space(26.0);""",
    """fn main_area(app: &mut App, ui: &mut Ui) {
    backdrop(ui);
    ui.add_space(26.0);""",
)

sub(
    """fn state_color(state: &ShareState) -> Color32 {""",
    """/// A very low-contrast vertical gradient: the surface reads as lit rather than flat.
fn backdrop(ui: &mut Ui) {
    let rect = ui.max_rect();
    let top = Color32::from_rgb(0x0D, 0x10, 0x15);
    let bottom = BG;

    let mut mesh = egui::Mesh::default();
    for (pos, color) in [
        (rect.left_top(), top),
        (rect.right_top(), top),
        (rect.left_bottom(), bottom),
        (rect.right_bottom(), bottom),
    ] {
        mesh.vertices.push(egui::epaint::Vertex {
            pos,
            uv: egui::epaint::WHITE_UV,
            color,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(Shape::mesh(mesh));
}

fn state_color(state: &ShareState) -> Color32 {""",
)

io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("grid cells + backdrop applied")

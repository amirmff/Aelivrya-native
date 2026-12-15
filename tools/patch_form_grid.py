import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\ui.rs"
text = io.open(path, encoding="utf-8").read()


def sub(old, new):
    global text
    if old not in text:
        raise SystemExit("anchor missing: " + old[:70])
    text = text.replace(old, new, 1)


# Fixed row pitch so the second row's captions line up across all three columns, and hints move
# to the bottom of their column instead of pushing the next row down.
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
                    hint(
                        ui,
                        column,
                        "Shares this adapter's own connection profile. If it is down, start the VPN first.",
                    );
                }""",
    """                SourceMode::Vpn => {
                    select(
                        ui,
                        "source-vpn",
                        column,
                        &mut app.cfg.source_adapter_guid,
                        &adapters,
                        "Select a VPN adapter",
                    );
                    ui.add_space(ROW_GAP);
                    hint(
                        ui,
                        column,
                        "Shares this adapter's own connection profile. If it is down, start the VPN first.",
                    );
                }""",
)

sub(
    """                    hint(
                        ui,
                        column,
                        "Clients set this PC as their HTTP proxy; traffic exits through your local proxy.",
                    );""",
    """                    ui.add_space(ROW_GAP);
                    hint(
                        ui,
                        column,
                        "Clients set this PC as their HTTP proxy; traffic exits through your local proxy.",
                    );""",
)

sub(
    """            hint(
                ui,
                column,
                "A chosen adapter must be the one Windows tethers on, or start fails.",
            );

            ui.add_space(18.0);
            caption(ui, "NETWORK NAME");
            ui.add(
                egui::TextEdit::singleline(&mut app.cfg.hotspot_ssid)
                    .desired_width(column)
                    .font(theme::font(12.0)),
            );""",
    """            ui.add_space(ROW_GAP);
            caption(ui, "NETWORK NAME");
            ui.add(
                egui::TextEdit::singleline(&mut app.cfg.hotspot_ssid)
                    .desired_width(column)
                    .font(theme::font(12.0)),
            );
            hint(
                ui,
                column,
                "A chosen adapter must be the one Windows tethers on, or start fails.",
            );""",
)

sub(
    """            ui.add_space(18.0);
            caption(ui, "BAND");""",
    """            ui.add_space(ROW_GAP);
            caption(ui, "BAND");""",
)

sub(
    "const CAPTION_H: f32 = 13.0;",
    "const CAPTION_H: f32 = 13.0;\n/// Vertical pitch between form rows: caption + control + breathing room.\nconst ROW_GAP: f32 = 26.0;",
)

io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("form grid aligned")

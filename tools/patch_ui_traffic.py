import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\ui.rs"
text = io.open(path, encoding="utf-8").read()

if "use std::collections::VecDeque;" not in text:
    text = text.replace("use egui::{", "use std::collections::VecDeque;\n\nuse egui::{", 1)

TRAFFIC = r'''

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
'''

if "fn traffic_window" not in text:
    text = text.rstrip() + TRAFFIC

io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("ui.rs traffic window added")

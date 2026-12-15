import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\ui.rs"
text = io.open(path, encoding="utf-8").read()


def sub(old, new):
    global text
    if old not in text:
        raise SystemExit("anchor missing: " + old[:70])
    text = text.replace(old, new, 1)


# pass the frame clock into the dial
sub(
    "    let (rect, _) = ui.allocate_exact_size(Vec2::splat(270.0), Sense::hover());\n    dial(ui, rect, &state);",
    "    let (rect, _) = ui.allocate_exact_size(Vec2::splat(270.0), Sense::hover());\n    let time = ui.ctx().input(|input| input.time) as f32;\n    dial(ui, rect, &state, time);",
)

sub(
    "fn dial(ui: &mut Ui, rect: egui::Rect, state: &ShareState) {",
    "fn dial(ui: &mut Ui, rect: egui::Rect, state: &ShareState, time: f32) {",
)

# bezel + specular highlight, and animated arc / pulse
sub(
    """    painter.circle_stroke(c, r, Stroke::new(1.0_f32, HAIR));""",
    """    // Bezel: a dark outer ring plus a soft specular arc along the top, which reads as depth.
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
    painter.circle_stroke(c, r, Stroke::new(1.0_f32, HAIR));""",
)

sub(
    """        ShareState::Starting | ShareState::Stopping => {
            let mut points = Vec::new();
            for step in 0..=32 {
                let angle = (72.0 * step as f32 / 32.0).to_radians();
                points.push(c + Vec2::new(angle.cos(), angle.sin()) * r);
            }
            painter.add(Shape::line(points, Stroke::new(2.0_f32, tint)));
        }""",
    """        ShareState::Starting | ShareState::Stopping => {
            // A sweeping arc so the transitional state is visibly moving.
            let start = (time * 260.0) % 360.0;
            let mut points = Vec::new();
            for step in 0..=40 {
                let angle = (start + 90.0 * step as f32 / 40.0).to_radians();
                points.push(c + Vec2::new(angle.cos(), angle.sin()) * r);
            }
            painter.add(Shape::line(points, Stroke::new(2.5_f32, tint)));
        }""",
)

sub(
    """        ShareState::Running { .. } | ShareState::Error(_) => {
            painter.circle_stroke(c, r, Stroke::new(2.0_f32, tint));
        }""",
    """        ShareState::Running { .. } => {
            // Gentle breathing ring while live.
            let pulse = 0.5 + 0.5 * (time * 1.6).sin();
            painter.circle_stroke(c, r, Stroke::new(1.5_f32 + pulse * 1.5, tint));
        }
        ShareState::Error(_) => {
            painter.circle_stroke(c, r, Stroke::new(2.0_f32, tint));
        }""",
)

io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("ui.rs dial animation added")

# smoother repaint during transitions
app = r"C:\Users\Parnas\Documents\Aelivrya-native\src\app.rs"
src = io.open(app, encoding="utf-8").read()
if "from_millis(16)" not in src:
    src = src.replace(
        "        if !self.sharing.is_busy() {\n            ctx.request_repaint_after(Duration::from_millis(500));\n        } else {\n            ctx.request_repaint_after(Duration::from_millis(100));\n        }",
        "        // Keep the dial animation smooth while a transition is in flight.\n        match self.state() {\n            ShareState::Starting | ShareState::Stopping => {\n                ctx.request_repaint_after(Duration::from_millis(16))\n            }\n            _ if self.sharing.is_busy() => ctx.request_repaint_after(Duration::from_millis(100)),\n            _ => ctx.request_repaint_after(Duration::from_millis(500)),\n        }",
        1,
    )
    io.open(app, "w", encoding="utf-8", newline="\n").write(src)
    print("app.rs repaint scheduling updated")

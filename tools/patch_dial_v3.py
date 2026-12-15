import io

path = r"C:\Users\Parnas\Documents\Aelivrya-native\src\ui.rs"
text = io.open(path, encoding="utf-8").read()


def sub(old, new):
    global text
    if old not in text:
        raise SystemExit("anchor missing: " + old[:70])
    text = text.replace(old, new, 1)


# 1. ticks were drawn in HAIR on near-black - invisible. Brighter, longer, clearer hierarchy.
sub(
    """    for index in 0..60 {
        let angle = (index as f32 * 6.0 - 90.0).to_radians();
        let major = index % 5 == 0;
        let inner = r - if major { 13.0 } else { 7.0 };
        let outer = r - 3.0;
        let dir = Vec2::new(angle.cos(), angle.sin());
        painter.line_segment(
            [c + dir * inner, c + dir * outer],
            Stroke::new(1.0_f32, if major { HAIR_BRIGHT } else { HAIR }),
        );
    }""",
    """    for index in 0..60 {
        let angle = (index as f32 * 6.0 - 90.0).to_radians();
        let major = index % 5 == 0;
        let inner = r - if major { 16.0 } else { 9.0 };
        let outer = r - 3.0;
        let dir = Vec2::new(angle.cos(), angle.sin());
        painter.line_segment(
            [c + dir * inner, c + dir * outer],
            Stroke::new(
                if major { 1.6_f32 } else { 1.0_f32 },
                if major {
                    Color32::from_rgb(0x3A, 0x44, 0x51)
                } else {
                    Color32::from_rgb(0x22, 0x29, 0x32)
                },
            ),
        );
    }""",
)

# 2. the glyph read as a keyhole: wider arch, longer legs, heavier stroke
sub(
    """    // glyph: an arch with two legs, sitting optically centred
    let span = 22.0;
    let lift = 12.0;
    let mut arch = Vec::new();
    for step in 0..=28 {
        let angle = std::f32::consts::PI + std::f32::consts::PI * (step as f32 / 28.0);
        arch.push(
            c + Vec2::new(angle.cos() * span, angle.sin() * span) - Vec2::new(0.0, lift),
        );
    }
    painter.add(Shape::line(arch, Stroke::new(2.6_f32, tint)));
    for side in [-1.0f32, 1.0] {
        let x = c.x + side * span;
        painter.line_segment(
            [
                egui::pos2(x, c.y - lift),
                egui::pos2(x, c.y + span * 0.55),
            ],
            Stroke::new(2.6_f32, tint),
        );
    }""",
    """    // glyph: a tunnel mouth - wide arch, straight jambs, heavy stroke so it reads at a glance
    let span = 30.0;
    let lift = 16.0;
    let mut arch = Vec::new();
    for step in 0..=32 {
        let angle = std::f32::consts::PI + std::f32::consts::PI * (step as f32 / 32.0);
        arch.push(c + Vec2::new(angle.cos() * span, angle.sin() * span) - Vec2::new(0.0, lift));
    }
    painter.add(Shape::line(arch, Stroke::new(3.2_f32, tint)));
    for side in [-1.0f32, 1.0] {
        let x = c.x + side * span;
        painter.line_segment(
            [egui::pos2(x, c.y - lift), egui::pos2(x, c.y + span * 0.62)],
            Stroke::new(3.2_f32, tint),
        );
    }
    // a faint inner arch gives the mouth a little depth
    let mut inner = Vec::new();
    for step in 0..=26 {
        let angle = std::f32::consts::PI + std::f32::consts::PI * (step as f32 / 26.0);
        inner.push(
            c + Vec2::new(angle.cos() * (span - 9.0), angle.sin() * (span - 9.0))
                - Vec2::new(0.0, lift),
        );
    }
    painter.add(Shape::line(
        inner,
        Stroke::new(1.0_f32, tint.gamma_multiply(0.35)),
    ));""",
)

io.open(path, "w", encoding="utf-8", newline="\n").write(text)
print("ui.rs dial refined")

# 3. window fits its content exactly (no dead strip under the form)
main = r"C:\Users\Parnas\Documents\Aelivrya-native\src\main.rs"
src = io.open(main, encoding="utf-8").read()
src = src.replace(".with_inner_size([1060.0, 780.0])", ".with_inner_size([1060.0, 744.0])")
io.open(main, "w", encoding="utf-8", newline="\n").write(src)
print("window height 744")

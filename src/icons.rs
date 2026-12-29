// SpinVista workspace symbols on a 24-point grid.
use super::*;
pub(super) fn draw(p: &Painter, c: Pos2, size: f32, id: &str) {
    let pt = |x: f32, y: f32| c + vec2(x - 12., y - 12.) * (size / 24.);
    let ink = Stroke::new((size / 13.).max(1.3), Color32::from_rgb(41, 72, 113));
    let line = |v: &[(i32, i32)]| {
        p.add(Shape::line(
            v.iter().map(|&(x, y)| pt(x as f32, y as f32)).collect(),
            ink,
        ));
    };
    let blue = Color32::from_rgb(13, 102, 226);
    let teal = Color32::from_rgb(0, 139, 145);
    let light = Color32::from_rgb(141, 181, 229);
    let path = |points: &[(i32, i32)], color| {
        p.add(Shape::line(
            points
                .iter()
                .map(|&(x, y)| pt(x as f32, y as f32))
                .collect(),
            Stroke::new(ink.width, color),
        ));
    };
    let dot = |x, y, color| {
        p.circle_filled(pt(x, y), size * 0.078, color);
    };
    let wave = |f: &dyn Fn(f32) -> f32, color| {
        let points = (0..=48)
            .map(|i| {
                let x = 2. + 20. * i as f32 / 48.;
                pt(x, f(x))
            })
            .collect();
        p.add(Shape::line(points, Stroke::new(ink.width, color)));
    };
    let peak = |x: f32, center: f32, width: f32| 1. / (1. + ((x - center) / width).powi(2));
    let eye = || {
        line(&[
            (2, 12),
            (6, 8),
            (12, 6),
            (18, 8),
            (22, 12),
            (18, 16),
            (12, 18),
            (6, 16),
            (2, 12),
        ]);
        p.circle_filled(c, size / 8., blue);
    };
    match id {
        "Library" | "Inspector" | "Dock" | "Float" => {
            p.rect_stroke(
                Rect::from_min_max(pt(2., 4.), pt(22., 20.)),
                3.,
                ink,
                StrokeKind::Middle,
            );
            match id {
                "Inspector" => line(&[(15, 4), (15, 20)]),
                "Float" => {
                    line(&[(10, 15), (16, 9)]);
                    line(&[(10, 9), (16, 9), (16, 15)])
                }
                _ => line(&[(9, 4), (9, 20)]),
            }
        }
        "Undo" | "Redo" => {
            let m = |x| if id == "Undo" { x } else { 24 - x };
            line(&[(m(9), 4), (m(3), 10), (m(9), 16)]);
            line(&[
                (m(3), 10),
                (m(15), 10),
                (m(19), 12),
                (m(21), 16),
                (m(21), 20),
            ]);
        }
        "Zoom" | "Zoom out" => {
            p.circle_stroke(pt(10., 10.), 6.8, ink);
            line(&[(15, 15), (22, 22)]);
            line(&[(7, 10), (13, 10)]);
            if id == "Zoom" {
                line(&[(10, 7), (10, 13)]);
            }
        }
        "Pointer" => line(&[(4, 3), (20, 13), (13, 14), (10, 21), (4, 3)]),
        "Crosshair" => {
            p.circle_stroke(c, 7., ink);
            line(&[(12, 1), (12, 9)]);
            line(&[(12, 15), (12, 23)]);
            line(&[(1, 12), (9, 12)]);
            line(&[(15, 12), (23, 12)]);
        }
        "Pan" => line(&[
            (7, 13),
            (7, 6),
            (8, 5),
            (10, 6),
            (10, 11),
            (10, 3),
            (12, 2),
            (13, 3),
            (13, 11),
            (13, 4),
            (15, 3),
            (16, 4),
            (16, 11),
            (16, 7),
            (18, 6),
            (19, 7),
            (19, 16),
            (16, 21),
            (10, 21),
            (3, 13),
            (4, 11),
            (7, 13),
        ]),
        "Previous page" => line(&[(6, 15), (12, 9), (18, 15)]),
        "Next page" => line(&[(6, 9), (12, 15), (18, 9)]),
        "Increase" | "Decrease" => {
            let up = id == "Increase";
            wave(
                &|x| 20. - (if up { 16. } else { 9. }) * peak(x, 8., 1.5),
                ink.color,
            );
            let y = if up { 4 } else { 14 };
            let d = if up { 1 } else { -1 };
            path(&[(18, y), (18, y + 10 * d)], blue);
            path(&[(14, y + 4 * d), (18, y), (22, y + 4 * d)], blue);
        }
        "Reset" | "Reset gains" => {
            let arc = (0..=72)
                .map(|i| {
                    let a = 2.36 - 5.14 * i as f32 / 72.;
                    pt(12. + 8.4 * a.cos(), 12. + 8.4 * a.sin())
                })
                .collect();
            p.add(Shape::line(arc, Stroke::new(size / 10., blue)));
            p.add(Shape::convex_polygon(
                vec![pt(2.6, 13.), pt(1.2, 5.5), pt(8.7, 8.5)],
                blue,
                Stroke::NONE,
            ));
        }
        "Manage files" => {
            for y in [5, 12, 19] {
                line(&[(3, y), (5, y)]);
                line(&[(9, y), (21, y)]);
            }
        }
        "2D series" => {
            for x in [5, 12, 19] {
                for y in [5, 12, 19] {
                    p.circle_filled(
                        pt(x as f32, y as f32),
                        size / if x == y { 8. } else { 15. },
                        ink.color,
                    );
                }
            }
        }
        "Open files" => {
            line(&[(4, 21), (4, 3), (14, 3), (20, 9), (20, 21), (4, 21)]);
            line(&[(14, 3), (14, 9), (20, 9)]);
            path(&[(7, 16), (10, 16), (12, 11), (14, 16), (17, 16)], blue);
        }
        "Folder" => {
            line(&[(2, 19), (2, 5), (9, 5), (12, 8), (21, 8), (21, 12)]);
            path(&[(2, 19), (5, 12), (22, 12), (19, 19), (2, 19)], blue);
        }

        "Save project" => {
            line(&[(4, 3), (17, 3), (21, 7), (21, 21), (4, 21), (4, 3)]);
            line(&[(8, 3), (8, 10), (16, 10), (16, 3)]);
            line(&[(8, 20), (8, 14), (17, 14), (17, 20)])
        }
        "Time" => wave(
            &|x| 12. - 10. * (-(x - 2.) / 10.).exp() * ((x - 2.) * 0.94).sin(),
            blue,
        ),
        "FFT amplitude" => wave(
            &|x| 20. - 9. * peak(x, 7., 1.25) - 16. * peak(x, 16., 1.25),
            blue,
        ),
        "FFT real" => {
            path(&[(2, 12), (22, 12)], light);
            wave(
                &|x| 12. - 9. * peak(x, 8., 1.25) + 9. * peak(x, 16., 1.25),
                blue,
            );
        }
        "P0 / P1" => {
            line(&[(3, 4), (3, 20), (22, 20)]);
            path(&[(3, 20), (18, 5)], blue);
            path(&[(12, 5), (18, 5), (18, 11)], blue);
            path(&[(10, 13), (12, 15), (13, 19)], teal);
        }
        "Integral" => {
            for i in 0..=32 {
                let x = 6. + i as f32 * 0.375;
                p.line_segment(
                    [pt(x, 20.), pt(x, 20. - 16. * peak(x, 12., 2.))],
                    Stroke::new(size / 24., Color32::from_rgb(111, 207, 208)),
                );
            }
            wave(&|x| 20. - 16. * peak(x, 12., 2.), ink.color);
            path(&[(6, 14), (6, 21), (18, 21), (18, 14)], teal);
        }
        "SNR" => {
            line(&[
                (2, 17),
                (4, 15),
                (6, 19),
                (8, 16),
                (10, 17),
                (12, 4),
                (14, 17),
                (16, 15),
                (18, 19),
                (20, 16),
                (22, 17),
            ]);
            path(&[(17, 4), (21, 4), (21, 12), (17, 12)], blue);
        }
        "Track peaks" => {
            for (x, y) in [(7, 21), (12, 14), (17, 7)] {
                path(
                    &[(2, y), (x - 3, y), (x, y - 5), (x + 3, y), (22, y)],
                    ink.color,
                );
                dot(x as f32, (y - 5) as f32, teal);
            }
        }
        "Fit" => {
            wave(&|x| 20. - 16. * peak(x, 12., 3.), blue);
            for (x, y) in [(3., 18.), (7., 15.), (12., 4.), (16., 15.), (21., 18.)] {
                dot(x, y, ink.color);
            }
        }
        "Global fit" => {
            line(&[(18, 6), (21, 6), (21, 18), (18, 18)]);
            for (base, height, color) in [(11., 8., blue), (22., 7., teal)] {
                let points = (0..=48)
                    .map(|i| {
                        let x = 2. + 15. * i as f32 / 48.;
                        pt(x, base - height * peak(x, 9., 2.1))
                    })
                    .collect();
                p.add(Shape::line(points, Stroke::new(ink.width, color)));
                dot(9., base - height, color);
            }
        }
        "Windows" => {
            let envelope = |x: f32| 9.5 * (-(x - 2.) / 10.).exp();
            wave(&|x| 13. - envelope(x) * ((x - 2.) * 1.25).cos(), blue);
            wave(&|x| 12. - envelope(x), teal);
        }
        "Analysis plot" | "Plots" => {
            line(&[(3, 3), (3, 21), (22, 21)]);
            path(&[(6, 16), (11, 10), (16, 13), (21, 5)], blue);
            for (x, y) in [(6., 16.), (11., 10.), (16., 13.), (21., 5.)] {
                dot(x, y, blue);
            }
        }
        "2D map" => {
            for y in 0..4 {
                for x in 0..4 {
                    let col = [Color32::from_rgb(198, 219, 247), light, blue, ink.color]
                        [(x + 2 * y + y * y) % 4];
                    p.rect_filled(
                        Rect::from_center_size(
                            pt(4.5 + x as f32 * 5., 4.5 + y as f32 * 5.),
                            Vec2::splat(size / 6.),
                        ),
                        0.5,
                        col,
                    );
                }
            }
        }
        "Table" | "Export CSV" => {
            let x = if id == "Table" { 21 } else { 14 };
            line(&[(2, 4), (x, 4), (x, 20), (2, 20), (2, 4)]);
            line(&[(2, 10), (x, 10)]);
            line(&[(2, 15), (x, 15)]);
            line(&[(8, 4), (8, 20)]);
            if id == "Export CSV" {
                path(&[(19, 5), (19, 18)], blue);
                path(&[(16, 15), (19, 19), (22, 15)], blue);
            }
        }

        "Export PNG" => {
            line(&[(3, 4), (21, 4), (21, 20), (3, 20), (3, 4)]);
            line(&[(3, 18), (10, 10), (14, 15), (17, 12), (21, 17)])
        }
        "Overlay" => {
            wave(&|x| 20. - 16. * peak(x, 9., 2.), blue);
            wave(&|x| 20. - 12. * peak(x, 15., 2.), teal);
        }
        "Templates" => {
            line(&[(4, 3), (20, 3), (20, 22), (12, 16), (4, 22), (4, 3)]);
            path(&[(8, 8), (16, 8)], blue);
        }
        "Stack" | "Open as series" | "2D to 1D Stack" => {
            for (y, x, col) in [(10., 10., blue), (20., 13., teal)] {
                wave(&|v| y - 7. * peak(v, x, 1.6), col);
            }
        }

        "View" => {
            line(&[(5, 5), (19, 19)]);
            line(&[(5, 19), (19, 5)])
        }
        "Invert Order" => {
            line(&[(6, 21), (6, 3)]);
            line(&[(2, 7), (6, 3), (10, 7)]);
            path(&[(18, 3), (18, 21)], blue);
            path(&[(14, 17), (18, 21), (22, 17)], blue);
        }
        "Previous zoom" | "Next zoom" => {
            let m = |x| if id == "Next zoom" { 24 - x } else { x };
            line(&[(m(4), 12), (m(20), 12)]);
            line(&[(m(10), 6), (m(4), 12), (m(10), 18)]);
        }
        "Select all" => {
            line(&[(3, 9), (3, 3), (9, 3)]);
            line(&[(15, 3), (21, 3), (21, 9)]);
            line(&[(3, 15), (3, 21), (9, 21)]);
            line(&[(15, 21), (21, 21), (21, 15)]);
            path(&[(7, 12), (11, 16), (17, 8)], blue);
        }
        "Clear Selection" => {
            line(&[(3, 6), (3, 3), (8, 3)]);
            line(&[(16, 3), (21, 3), (21, 8)]);
            line(&[(3, 15), (3, 21), (9, 21)]);
            line(&[(15, 21), (21, 21), (21, 15)]);
            path(&[(8, 8), (16, 16)], blue);
            path(&[(8, 16), (16, 8)], blue);
        }
        "Show All" => eye(),
        "Show Active Only" => {
            path(&[(3, 4), (21, 4)], light);
            path(&[(3, 21), (21, 21)], light);
            wave(&|x| 16. - 9. * peak(x, 12., 2.), blue);
        }

        "Virtual keys" | "Arithmetic" => {
            line(&[(2, 7), (12, 7)]);
            line(&[(7, 2), (7, 12)]);
            line(&[(12, 17), (22, 17)])
        }
        "Auto Normalization" => {
            line(&[(2, 4), (22, 4)]);
            line(&[
                (2, 20),
                (6, 20),
                (8, 7),
                (11, 20),
                (14, 20),
                (17, 7),
                (20, 20),
                (22, 20),
            ])
        }
        "Stack Options" => {
            let mut rim = Vec::with_capacity(40);
            for tooth in 0..8 {
                for (offset, radius) in [
                    (-0.22, 7.6),
                    (-0.14, 10.),
                    (0.14, 10.),
                    (0.22, 7.6),
                    (std::f32::consts::FRAC_PI_8, 7.6),
                ] {
                    let a = tooth as f32 * std::f32::consts::FRAC_PI_4 + offset;
                    rim.push(pt(12. + radius * a.cos(), 12. + radius * a.sin()));
                }
            }
            p.add(Shape::closed_line(rim, ink));
            p.circle_stroke(c, size * 0.135, ink);
        }
        "Manual zoom" => {
            line(&[(5, 3), (5, 21)]);
            line(&[(19, 3), (19, 21)]);
            line(&[(5, 12), (19, 12)])
        }
        "Display" => {
            for (y, col) in [(5, blue), (12, teal), (19, ink.color)] {
                dot(4., y as f32, col);
                path(&[(9, y), (21, y)], col);
            }
        }
        "Adjust Stacked Items" => {
            wave(&|x| 20. - 14. * peak(x, 8., 1.8), ink.color);
            path(&[(19, 4), (19, 17)], blue);
            path(&[(16, 7), (19, 4), (22, 7)], blue);
            path(&[(16, 14), (19, 17), (22, 14)], blue);
        }
        "Processing" => {
            for (x, y) in [(5, 8), (12, 16), (19, 10)] {
                line(&[(x, 3), (x, 21)]);
                p.circle_filled(pt(x as f32, y as f32), size / 9., ink.color);
            }
        }
        "Full" => {
            for x in [3, 21] {
                for y in [3, 21] {
                    line(&[
                        (if x == 3 { 9 } else { 15 }, y),
                        (x, y),
                        (x, if y == 3 { 9 } else { 15 }),
                    ]);
                }
            }
        }

        _ => debug_assert!(false, "Unknown workspace icon {id}"),
    }
}

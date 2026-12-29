use super::*;

// Real part after applying the combined phase angle at this frequency.
#[inline]
pub(super) fn real(re: f64, im: f64, sin: f64, cos: f64) -> f64 {
    re * cos - im * sin
}

impl Document {
    pub(super) fn effective_phase(&self) -> f64 {
        if self.phase_bypassed {
            0.
        } else {
            self.phase
        }
    }
}

impl Viewer {
    pub(super) fn toggle_phase(&mut self) {
        if self.mode == Mode::Track {
            self.set_mode(Mode::View);
        }
        if self.doc.tab != "fft_real" || self.expanded {
            self.expanded = false;
            if self.doc.tab != "fft_real" {
                self.doc.tab = "fft_real".into();
                self.history.clear();
                self.forward.clear();
                self.zoom = 1.;
                self.pan = 0.;
                self.measure(false);
            }
            self.phase_panel = true;
        } else {
            self.phase_panel = !self.phase_panel;
        }
    }

    pub(super) fn phase_window(&mut self, ctx: &Context) {
        let mut open = true;
        let screen = ctx.available_rect();
        Window::new("Phase correction")
            .id(Id::new("phase_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(316.)
            .default_pos(pos2(screen.right() - 368., screen.top() + 4.))
            .frame(Frame::window(&ctx.style()).fill(Color32::WHITE))
            .show(ctx, |ui| {
                ui.add_enabled_ui(self.loaded, |ui| {
                    self.phase_controls(ui);
                });
            });
        self.phase_panel = open;
    }

    fn phase_controls(&mut self, ui: &mut Ui) -> Rect {
        ui.spacing_mut().item_spacing = vec2(6., 4.);
        ui.spacing_mut().button_padding = vec2(7., 3.);
        ui.spacing_mut().slider_width = 252.;
        let before = (
            self.doc.effective_phase(),
            self.doc.delay(),
            self.doc.lab.pivot,
        );
        let saved = self.doc.phase;
        let entry = ui
            .horizontal(|ui| {
                ui.label("P0   ·   FFT real");
                ui.colored_label(TEAL, self.target_label());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(
                        DragValue::new(&mut self.doc.phase)
                            .range(-180.0..=180.)
                            .speed(1.)
                            .fixed_decimals(0)
                            .suffix("°"),
                    )
                    .on_hover_text("Click to enter degrees or drag for fine adjustment")
                })
                .inner
            })
            .inner;
        let slider = ui
            .horizontal(|ui| {
                if ui.button("−").on_hover_text("Subtract 1°").clicked() {
                    self.doc.phase = (self.doc.phase - 1.).max(-180.);
                }
                let slider = ui.add(
                    Slider::new(&mut self.doc.phase, -180.0..=180.)
                        .smart_aim(false)
                        .step_by(1.)
                        .show_value(false)
                        .trailing_fill(true),
                );
                if ui.button("+").on_hover_text("Add 1°").clicked() {
                    self.doc.phase = (self.doc.phase + 1.).min(180.);
                }
                slider
            })
            .inner;
        let rect = slider.rect;
        let (labels, _) = ui.allocate_exact_size(vec2(ui.available_width(), 15.), Sense::hover());
        for n in -2..=2 {
            let x = rect.center().x + n as f32 * (rect.width() - 0.8 * rect.height()) / 4.;
            ui.painter().text(
                pos2(x, labels.top()),
                Align2::CENTER_TOP,
                format!("{}°", n * 90),
                FontId::proportional(11.),
                if n == 0 { TEAL } else { NAVY },
            );
        }
        ui.separator();
        let old_delay = self.doc.lab.delay;
        ui.horizontal(|ui| {
            ui.strong("P1");
            ui.selectable_value(&mut self.studio.slope_units, false, "Delay (ms)");
            ui.selectable_value(&mut self.studio.slope_units, true, "Slope (°/Hz)");
        });
        let unit = if self.studio.slope_units { 0.36 } else { 1. };
        let mut value = self.doc.lab.delay * unit;
        let p1 = ui.add(
            Slider::new(&mut value, (-500. * unit)..=(500. * unit))
                .clamping(SliderClamping::Never)
                .max_decimals(3),
        );
        if p1.changed() {
            self.doc.lab.delay = value / unit;
        }
        let pivot = ui
            .horizontal(|ui| {
                ui.label("Pivot");
                let r = ui.add(
                    DragValue::new(&mut self.doc.lab.pivot)
                        .speed(0.001)
                        .range(0.0..=1e8)
                        .max_decimals(6)
                        .suffix(" Hz"),
                );
                ui.toggle_value(&mut self.studio.pick, "Pick on plot");
                r
            })
            .inner;
        ui.separator();
        if saved != self.doc.phase || old_delay != self.doc.lab.delay {
            self.doc.phase_bypassed = false;
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.doc.phase_bypassed, "Compare with 0°")
                .on_hover_text("Bypass both P0 and P1. Uncheck to restore both settings.");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Reset").clicked() {
                    self.doc.phase = 0.;
                    self.doc.lab.delay = 0.;
                    self.doc.lab.pivot = 0.;
                    self.studio.pick = false;
                    self.doc.phase_bypassed = false;
                }
            });
        });
        let pad = ui.add_sized(
            [305., 34.],
            Label::new(
                RichText::new("Drag vertically    ·    Left P0    /    Right P1").color(TEAL),
            )
            .sense(Sense::drag()),
        );
        ui.painter()
            .rect_stroke(pad.rect, 3., Stroke::new(1.0_f32, TEAL), StrokeKind::Inside);
        if pad.dragged() {
            let delta = ui.input(|i| {
                -i.pointer.delta().y as f64 * if i.modifiers.command { 0.1 } else { 1. }
            });
            if pad.dragged_by(PointerButton::Secondary) {
                self.doc.lab.delay += delta;
            } else {
                self.doc.phase = (self.doc.phase + delta).clamp(-180., 180.);
            }
            self.doc.phase_bypassed = false;
        }
        ui.horizontal(|ui| {
            if ui.button("+180°").clicked() {
                self.doc.phase = if self.doc.phase > 0. {
                    self.doc.phase - 180.
                } else {
                    self.doc.phase + 180.
                };
                self.doc.phase_bypassed = false;
            }
            if ui.button("Pivot at largest peak").clicked() {
                if let Some(t) = self.traces.get(self.targeted()) {
                    let [lo, hi] = self.range();
                    if let Some(j) = (0..t.nf)
                        .filter(|&j| (lo..=hi).contains(&(t.origin + j as f64 * t.df)))
                        .max_by(|&a, &b| t.re[a].hypot(t.im[a]).total_cmp(&t.re[b].hypot(t.im[b])))
                    {
                        self.doc.lab.pivot = t.origin + j as f64 * t.df;
                    }
                }
            }
        });
        let changed = (
            self.doc.effective_phase(),
            self.doc.delay(),
            self.doc.lab.pivot,
        ) != before;
        let dragging =
            pad.dragged() || slider.dragged() || entry.dragged() || p1.dragged() || pivot.dragged();
        if changed {
            self.snapshot_result();
            self.write_phase();
            // Invalidate any result still in flight, without requesting another FFT.
            if self.busy && self.loaded {
                self.seq += 1;
                self.busy = false;
            }
            self.status = format!(
                "FFT real   ·   P0 {}°   ·   P1 {:.3} ms",
                self.doc.effective_phase(),
                self.doc.delay()
            );
            self.studio.dirty = true;
            self.studio.trend = Value::Null;
            self.rows.clear();
            self.preview = false;
            ui.ctx().request_repaint();
        }
        if changed && !dragging
            || pad.drag_stopped()
            || slider.drag_stopped()
            || entry.drag_stopped()
            || p1.drag_stopped()
            || pivot.drag_stopped()
        {
            match self.mode {
                Mode::Integral | Mode::Snr => self.measure(false),
                Mode::Fit => {
                    self.status = "Phase changed. Run the fit again for this angle.".into()
                }
                Mode::Track | Mode::View => {}
            }
        }
        rect
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_complex_rotation_and_bypass() {
        let mut d = Document::default();
        for (angle, expect) in [(0., 3.), (90., -4.), (-90., 4.), (180., -3.), (-180., -3.)] {
            d.phase = angle;
            let (sin, cos) = d.effective_phase().to_radians().sin_cos();
            assert!((real(3., 4., sin, cos) - expect).abs() < 1e-12);
            d.phase_bypassed = true;
            assert_eq!(d.effective_phase(), 0.);
            let mut restored: Document =
                serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
            assert_eq!(restored.effective_phase(), 0.);
            restored.phase_bypassed = false;
            assert_eq!(restored.effective_phase(), angle);
            d.phase_bypassed = false;
        }
    }

    #[test]
    fn drag_updates_real_spectrum_before_release_without_reprocessing() {
        let ctx = Context::default();
        let mut app = Viewer::new(&ctx, vec![]);
        app.loaded = true;
        app.traces.push(Trace {
            nf: 6,
            df: 1.,
            re: vec![0., 1., 0., 0., 0., 0.],
            im: vec![0., 0., 1., 0., 0., 0.],
            ..Default::default()
        });
        app.freq = Some([0., 5.]);
        let initial_seq = app.seq;
        let mut frame = |events: Vec<Event>| {
            let mut slider = Rect::NOTHING;
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(850., 500.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        slider = app.phase_controls(ui);
                        app.spectrum(ui);
                    });
                },
            );
            let points = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Path(p) if p.points.len() == 6 => Some(p.points.clone()),
                    _ => None,
                })
                .expect("spectrum polyline");
            (slider, app.doc.effective_phase(), points, app.seq)
        };
        let (r, _, original, _) = frame(vec![]);
        let start = r.center();
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(start), press(start, true)]);
        let mid = start + vec2(r.width() * 0.1, 0.);
        let (_, angle, partial, seq) = frame(vec![Event::PointerMoved(mid)]);
        assert!(angle > 0. && angle < 80.);
        assert_ne!(original, partial);
        assert_eq!(seq, initial_seq);
        let end = start + vec2((r.width() - 0.8 * r.height()) * 0.25, 0.);
        let (_, angle2, last, seq) = frame(vec![Event::PointerMoved(end)]);
        assert_eq!(angle2, 90.);
        assert_ne!(last, partial);
        assert_eq!(seq, initial_seq);
        let (_, angle3, released, _) = frame(vec![press(end, false)]);
        assert_eq!(angle2, angle3);
        assert_eq!(last, released);
        assert_eq!(app.freq, Some([0., 5.]));
        assert_eq!(app.traces[0].re[1], 1.);
    }

    #[test]
    fn opening_phase_from_magnitude_reveals_real_spectrum() {
        let mut v = Viewer::new(&Context::default(), vec![]);
        v.doc.tab = "fft_amp".into();
        v.expanded = true;
        v.doc.phase = -30.;
        v.toggle_phase();
        assert_eq!(v.doc.tab, "fft_real");
        assert!(v.phase_panel && !v.expanded);
        v.toggle_phase();
        assert!(!v.phase_panel);
        assert_eq!(v.doc.phase, -30.);
    }
}

use super::*;
const REGIONS: [&str; 5] = ["integral", "signal", "noise", "fit", "track"];
fn field(ui: &mut Ui, label: &str, v: &mut f64, speed: f64) {
    ui.label(label);
    ui.add(DragValue::new(v).speed(speed).max_decimals(7));
    ui.end_row();
}
fn optional(ui: &mut Ui, label: &str, v: &mut Option<f64>, initial: f64, speed: f64) -> bool {
    let mut enabled = v.is_some();
    let mut changed = ui.checkbox(&mut enabled, label).changed();
    if changed {
        *v = enabled.then_some(initial)
    }
    if let Some(value) = v {
        changed |= ui
            .add(DragValue::new(value).speed(speed).max_decimals(7))
            .changed();
    } else {
        ui.weak("Auto");
    }
    ui.end_row();
    changed
}
fn number(v: &Value) -> String {
    v.as_f64()
        .map(|n| format!("{n:.6}"))
        .unwrap_or_else(|| "—".into())
}
pub fn csv_text(s: &str) -> String {
    if s.trim_start().starts_with(['=', '+', '-', '@']) {
        format!("'{s}")
    } else {
        s.into()
    }
}
impl Viewer {
    pub fn process_dialog(&mut self, ctx: &Context) {
        let mut visible = true;
        let mut apply = false;
        Window::new("Processing")
            .default_width(615.)
            .open(&mut visible)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 5.;
                ui.spacing_mut().button_padding = vec2(7., 4.);
                if self.studio.processing_targets != self.target_ids() && !self.studio.draft_edited
                {
                    self.settings = false;
                    self.open_settings(self.studio.section);
                }
                if self.studio.processing_targets != self.target_ids() {
                    ui.label("The selection changed. The previous draft has not been applied.");
                    if ui.button("Load settings for the new selection").clicked() {
                        self.settings = false;
                        self.open_settings(self.studio.section);
                    }
                    return;
                }
                if self.stacked_page() {
                    ui.horizontal(|ui| {
                        ui.colored_label(TEAL, RichText::new(self.target_label()).strong());
                        if self.stack_view().picked.len() == 1 {
                            if let Some(t) =
                                self.traces.get(*self.stack_view().picked.first().unwrap())
                            {
                                ui.add(Label::new(&t.label).truncate());
                            }
                        }
                    });
                }
                let old = (
                    self.draft.clone(),
                    self.limits,
                    self.studio.math.clone(),
                    self.studio.filters.clone(),
                );
                ui.horizontal(|ui| {
                    for (n, title) in ["Signal", "Window & baseline", "Arithmetic"]
                        .iter()
                        .enumerate()
                    {
                        self.studio.dirty |= ui
                            .selectable_value(&mut self.studio.section, n, *title)
                            .changed();
                    }
                });
                ui.separator();
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(290.);
                        if self.studio.section == 1 {
                            self.filter_controls(ui);
                            return;
                        }
                        if self.studio.section == 2 {
                            self.math_controls(ui);
                            return;
                        }
                        let p = &mut self.draft;
                        ui.strong("Signal preparation");
                        ui.checkbox(&mut p.rescale_data, "Rescale raw data");
                        Grid::new("prep").num_columns(2).show(ui, |ui| {
                            field(ui, "Calibration factor", &mut p.cal_factor, 0.01);
                            field(ui, "Initial cut (s)", &mut p.ini_cut, 0.01);
                            ui.label("Moving average (ms)");
                            ui.add(DragValue::new(&mut p.window_size).range(0..=1_000_000));
                            ui.end_row();
                            ui.label("Zero fill");
                            ui.add(DragValue::new(&mut p.ZF).range(1..=256));
                            ui.end_row();
                        });
                        ui.separator();
                        ui.checkbox(&mut p.DC_removing, "Remove DC");
                        if p.DC_removing {
                            Grid::new("dc").show(ui, |ui| {
                                field(ui, "Average time (s)", &mut p.ave_time, 0.01)
                            });
                        }
                        ui.checkbox(&mut p.savgol_dc_block, "Savitzky–Golay DC block");
                        if p.savgol_dc_block {
                            Grid::new("sg").show(ui, |ui| {
                                field(
                                    ui,
                                    "Baseline window (s)",
                                    &mut p.savgol_window_seconds,
                                    0.001,
                                );
                                field(ui, "Edge average (s)", &mut p.savgol_edge_seconds, 0.001);
                            });
                        }
                        ui.separator();
                        ui.strong("Frequency range");
                        Grid::new("freq").show(ui, |ui| {
                            field(ui, "Minimum (Hz)", &mut self.limits[0], 0.1);
                            field(ui, "Maximum (Hz)", &mut self.limits[1], 0.1);
                        });
                    });
                    ui.add_space(8.);
                    ui.vertical(|ui| {
                        ui.set_width(295.);
                        ui.set_min_height(320.);
                        ui.horizontal(|ui| {
                            ui.strong("Live preview");
                            if self.studio.pending || self.studio.dirty {
                                ui.spinner();
                            }
                        });
                        let r = &self.studio.inspect;
                        if (self.studio.pending || self.studio.dirty) && r["label"].is_null() {
                            ui.weak("Updating preview…");
                        } else if let Some(e) = r["error"].as_str() {
                            ui.colored_label(Color32::DARK_RED, e);
                        } else if let Some(label) = r["label"].as_str() {
                            ui.add(Label::new(label).truncate()).on_hover_text(label);
                            lab::spark(ui, &r["time"], "FID · s", 100., false);
                            lab::spark(
                                ui,
                                &r["fft"],
                                if self.doc.tab == "fft_amp" {
                                    "Magnitude · Hz"
                                } else {
                                    "Real · Hz"
                                },
                                118.,
                                false,
                            );
                        } else {
                            ui.weak("Select a signal for the preview.");
                        }
                    });
                });
                if old
                    != (
                        self.draft.clone(),
                        self.limits,
                        self.studio.math.clone(),
                        self.studio.filters.clone(),
                    )
                {
                    self.studio.dirty = true;
                    self.studio.draft_edited = true;
                }
                let p = &self.draft;
                let valid = self.limits[1] > self.limits[0]
                    && self.limits[0] >= 0.
                    && p.ini_cut >= 0.
                    && p.ave_time >= 0.
                    && (!p.rescale_data || p.cal_factor != 0.)
                    && (!p.savgol_dc_block
                        || (p.savgol_window_seconds > 0. && p.savgol_edge_seconds > 0.));
                if !valid {
                    ui.colored_label(
                        Color32::DARK_RED,
                        "Check time, calibration and frequency limits.",
                    );
                }
                ui.separator();
                if valid {
                    self.inspect();
                }
                let ready = !self.studio.pending
                    && !self.studio.dirty
                    && self.studio.inspect["error"].is_null();
                let can_apply = self.doc.selected().count() == 0 || ready;
                ui.horizontal(|ui| {
                    apply = ui
                        .add_enabled(
                            valid && can_apply,
                            Button::new(
                                if self.studio.section == 2 && self.studio.math.kind != "Original" {
                                    "Create result spectra".into()
                                } else {
                                    format!("Apply to {}", self.target_label().to_lowercase())
                                },
                            ),
                        )
                        .clicked();
                    if ui.button("Defaults").clicked() {
                        self.studio.draft_edited = true;
                        self.draft = Params::default();
                        self.studio.filters = Default::default();
                        self.studio.math = Default::default();
                        self.studio.dirty = true;
                        self.limits = [0., 5.]
                    }
                });
            });
        if apply {
            self.snapshot_result();
            if self.studio.section == 2 && self.studio.math.kind != "Original" {
                self.arithmetic();
            } else {
                let signal = self.draft != self.doc.params || self.studio.section == 0;
                let filters =
                    self.studio.filters != self.doc.lab.filters || self.studio.section == 1;
                self.doc.lab.filters = self.studio.filters.clone();
                self.doc.params = self.draft.clone();
                self.doc.hz = self.limits;
                self.reset();
                self.apply_parts([signal, filters, signal, false, false]);
            }
        }
        self.settings = visible && !apply;
    }
    pub fn valid_region(&self, key: &str) -> bool {
        match self.mode {
            Mode::View => false,
            Mode::Integral => key == "integral" || (self.doc.baseline == "noise" && key == "noise"),
            Mode::Snr => key == "signal" || key == "noise",
            Mode::Fit => key == "fit",
            Mode::Track => key == "track",
        }
    }
    fn regions(&self) -> BTreeMap<&'static str, Range> {
        REGIONS
            .into_iter()
            .filter(|k| self.valid_region(k))
            .filter_map(|k| self.doc.get(k).map(|v| (k, v)))
            .collect()
    }
    pub fn measure(&mut self, fit: bool) {
        self.studio.trend = Value::Null;
        self.studio.edit_peak = None;
        self.rows.clear();
        if !self.loaded {
            return;
        }
        self.seq += 1;
        self.busy = false;
        if !fit {
            self.preview = false;
        }
        if self.mode == Mode::View || (self.mode == Mode::Fit && !fit) {
            self.status = if self.traces.len() == 1 {
                "1 spectrum loaded".into()
            } else {
                format!("{} traces loaded", self.traces.len())
            };
            return;
        }
        let regions = self.regions();
        if REGIONS
            .iter()
            .any(|k| self.valid_region(k) && !regions.contains_key(k))
        {
            self.status = "Choose the highlighted region tool and drag across the plot.".into();
            return;
        }
        let op = if self.mode == Mode::Track {
            "track"
        } else if fit {
            if self.preview {
                "preview"
            } else if self.studio.global {
                "global"
            } else {
                "fit"
            }
        } else {
            "measure"
        };
        let profiles = self.profiles();
        let subset = self.subset();
        let channels: Vec<_> = (0..self.traces.len())
            .map(|i| self.doc.channel(i))
            .collect();
        self.send(json!({"op":op,"channel_ids":channels,"subset":subset,"profiles":profiles,"tracking":self.doc.lab.tracking,"channels":self.doc.nkeys(),"global":self.doc.lab.global,"x":self.doc.x_values(),"delay":self.doc.delay(),"pivot":self.doc.lab.pivot,"phase":self.doc.effective_phase(),"tab":self.doc.tab,"scope":self.scope,
            "method":self.doc.method,"baseline":self.doc.baseline,"regions":regions,"guesses":self.doc.guesses}));
    }
    pub(super) fn results_panel(&mut self, ctx: &Context) {
        TopBottomPanel::bottom(if self.results_open {
            "workspace_results"
        } else {
            "results_collapsed"
        })
        .resizable(self.results_open)
        .default_height(if self.results_open { 142. } else { 38. })
        .height_range(if self.results_open {
            95.0..=(ctx.available_rect().height() * 0.43).max(95.)
        } else {
            38.0..=38.
        })
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .button(if self.results_open {
                        "Hide results"
                    } else {
                        "Show results"
                    })
                    .clicked()
                {
                    self.results_open = !self.results_open;
                }
                ui.strong(if self.mode == Mode::Fit && self.preview {
                    "Fit preview"
                } else {
                    "Results"
                });
                ui.weak(if self.rows.len() == 1 {
                    "1 spectrum".to_owned()
                } else {
                    format!("{} spectra", self.rows.len())
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("CSV").clicked() {
                        self.save_csv()
                    }
                });
            });
            if !self.results_open {
                return;
            }
            let fields: &[(&str, &str)] = match self.mode {
                Mode::Integral => &[("Area", "integral")],
                Mode::Snr => &[("SNR", "snr"), ("Peak", "peak"), ("Noise SD", "noise_sd")],
                Mode::Track => &[
                    ("Frequency (Hz)", "f0"),
                    ("Height", "height"),
                    ("Half-prominence width (mHz)", "FWHM_mHz"),
                ],
                _ => &[
                    ("Frequency (Hz)", "f0"),
                    ("FWHM (mHz)", "FWHM_mHz"),
                    ("I₀", "I_0"),
                    ("Phase (°)", "p0"),
                ],
            };
            let peaks = matches!(self.mode, Mode::Track | Mode::Fit);
            ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Grid::new(("measurements", self.mode as u8))
                        .striped(true)
                        .spacing(vec2(19., 3.))
                        .show(ui, |ui| {
                            ui.strong("Spectrum");
                            if peaks {
                                ui.strong("Peak");
                            }
                            for &(label, _) in fields {
                                ui.strong(label);
                            }
                            ui.end_row();
                            for row in &self.rows {
                                let i = row["index"].as_u64().unwrap_or_default() as usize;
                                let Some(t) = self.traces.get(i) else {
                                    continue;
                                };
                                let components = row["components"].as_array();
                                for j in 0..components.map_or(1, |c| c.len().max(1)) {
                                    let value = if peaks { &row["components"][j] } else { row };
                                    ui.add_sized(
                                        [145., 22.],
                                        Label::new(RichText::new(&t.label).color(color(i)))
                                            .truncate(),
                                    )
                                    .on_hover_text(&t.label);
                                    if peaks {
                                        ui.label(format!("P{}", j + 1));
                                    }
                                    for &(_, k) in fields {
                                        ui.monospace(if value[k].is_number() {
                                            number(&value[k])
                                        } else {
                                            "—".into()
                                        });
                                    }
                                    ui.end_row();
                                }
                            }
                        });
                });
        });
    }
    pub fn tools(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 4.;
        ui.spacing_mut().button_padding = vec2(6., 3.);
        ui.horizontal(|ui| {
            ui.heading(match self.mode {
                Mode::Snr => "Signal to noise",
                Mode::Fit => {
                    if self.studio.global {
                        "Joint fit"
                    } else {
                        "Lorentzian fit"
                    }
                }
                Mode::Track => "Peak tracking",
                _ => "Integral",
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("×").clicked() {
                    self.set_mode(Mode::View)
                }
            });
        });
        if self.mode == Mode::View {
            return;
        }
        let mut changed = false;
        let old_scope = self.scope;
        let scope_label = if self.stack_view().picked.is_empty() {
            if self.stack_view().hidden.is_empty() {
                "All spectra"
            } else {
                "All visible spectra"
            }
        } else {
            "Selected traces"
        };
        if self.mode != Mode::Track && !(self.mode == Mode::Fit && self.studio.global) {
            ComboBox::from_id_salt("scope")
                .width(ui.available_width() - 4.)
                .selected_text(
                    self.scope
                        .and_then(|i| self.traces.get(i))
                        .map(|t| t.label.as_str())
                        .unwrap_or(scope_label),
                )
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(&mut self.scope, None, scope_label)
                        .changed();
                    for (i, t) in self.traces.iter().enumerate() {
                        changed |= ui
                            .selectable_value(
                                &mut self.scope,
                                Some(i),
                                format!("{}  {}", i + 1, t.label),
                            )
                            .changed();
                    }
                });
        }
        if old_scope != self.scope {
            self.sync_focus();
            changed = false;
            self.measure(false);
        }
        let n = self.subset().len();
        ui.small(format!(
            "Analysis target · {} of {} spectra",
            if n == 0 { self.traces.len() } else { n },
            self.traces.len()
        ));
        if self.mode == Mode::Fit
            && self.scope.is_some()
            && ui.button("Use shared fit setup").clicked()
        {
            let shared = self
                .doc
                .selected()
                .filter_map(|e| self.doc.lib.items.get(&e.path))
                .find(|r| !r.override_fit)
                .cloned();
            if let Some(row) = shared {
                let k = self.doc.region("fit");
                self.doc.guesses = row.guesses.clone();
                if let Some(b) = row.regions.get(&k) {
                    self.doc.set("fit", *b);
                }
                self.store_regions();
                if let Some(s) = self.doc.record_mut(self.scope.unwrap()) {
                    s.override_fit = false;
                }
                self.measure(false);
            }
        }
        if self.mode == Mode::Integral {
            self.interval_controls(ui);
            ui.horizontal(|ui| {
                changed |= ui
                    .selectable_value(&mut self.doc.method, "signed".into(), "Signed area")
                    .changed();
                changed |= ui
                    .selectable_value(&mut self.doc.method, "absolute".into(), "Absolute area")
                    .changed();
            });
            ui.label("Baseline");
            ui.horizontal(|ui| {
                for (k, l) in [
                    ("none", "None"),
                    ("endpoints", "Endpoints"),
                    ("noise", "Noise mean"),
                ] {
                    changed |= ui
                        .selectable_value(&mut self.doc.baseline, k.into(), l)
                        .changed();
                }
            });
            if self.doc.baseline != "noise" && self.tool == "Noise" {
                self.tool = "Integral".into()
            }
        }
        if self.mode == Mode::Snr {
            ui.small("Select signal and non-overlapping noise with at least eight bins.");
        }
        ui.separator();
        ui.small("Select a tool and drag on the spectrum, or enter bounds in Hz.");
        for (key, tool) in [
            ("integral", "Integral"),
            ("signal", "Signal"),
            ("noise", "Noise"),
            ("fit", "Fit range"),
            ("track", "Track"),
        ] {
            if !self.valid_region(key) {
                continue;
            }
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tool, tool.into(), tool);
                let mut r = self.doc.get(key).unwrap_or(self.doc.hz);
                let a = ui.add(DragValue::new(&mut r[0]).speed(0.001).max_decimals(7));
                let b = ui.add(DragValue::new(&mut r[1]).speed(0.001).max_decimals(7));
                if (a.changed()
                    || b.changed()
                    || (self.doc.get(key).is_none() && ui.small_button("Set").clicked()))
                    && r[0] < r[1]
                {
                    self.doc.set(key, r);
                    changed = true
                }
            });
        }
        if ui.small_button("Clear regions").clicked() {
            for k in REGIONS {
                if self.valid_region(k) {
                    self.doc.regions.remove(&self.doc.region(k));
                }
            }
            if self.mode == Mode::Fit {
                self.doc.guesses.clear()
            }
            self.store_regions();
            self.set_mode(self.mode);
        }
        if changed {
            self.store_regions();
            self.measure(false)
        }
        if self.mode == Mode::Track {
            self.track_controls(ui);
        }
        if self.mode == Mode::Fit {
            ui.separator();
            self.fit_controls(ui);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tool, "Peaks".into(), "Add peaks");
                if ui.button("Clear peaks").clicked() {
                    self.doc.guesses.clear();
                    self.store_regions();
                    self.measure(false)
                }
            });
            let mut remove = None;
            let mut edit = false;
            for (i, g) in self.doc.guesses.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(format!("P{}", i + 1));
                        edit |= ui
                            .add(
                                DragValue::new(&mut g.f0)
                                    .speed(0.0001)
                                    .max_decimals(8)
                                    .suffix(" Hz"),
                            )
                            .changed();
                        if ui.small_button("Remove").clicked() {
                            remove = Some(i)
                        }
                    });
                    ui.collapsing("Initial guesses", |ui| {
                        Grid::new(("guess", i)).show(ui, |ui| {
                            edit |= optional(ui, "I0", &mut g.area, 1., 0.001);
                            edit |= optional(ui, "FWHM (mHz)", &mut g.width, 100., 0.1);
                            edit |= optional(ui, "Phase (°)", &mut g.p0, 0., 0.1);
                        });
                    });
                });
            }
            if let Some(i) = remove {
                self.doc.guesses.remove(i);
                edit = true
            }
            if edit {
                self.store_regions();
                self.measure(false)
            }
            ui.add_enabled_ui(!self.doc.guesses.is_empty() && !self.busy, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("Preview").clicked() {
                        self.preview = true;
                        self.store_regions();
                        self.measure(true)
                    }
                    if ui
                        .button(if self.studio.global {
                            "Run joint fit"
                        } else {
                            "Run fit"
                        })
                        .clicked()
                    {
                        self.preview = false;
                        self.store_regions();
                        self.measure(true)
                    }
                });
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong(if self.mode == Mode::Fit && self.preview {
                "Guess preview"
            } else {
                "Analysis plot"
            });
            if ui
                .button(if self.expanded { "Restore" } else { "Expand" })
                .clicked()
            {
                self.expanded = !self.expanded
            }
        });
        if self.mode == Mode::Integral {
            let previous = self.cumulative;
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.cumulative, false, "Series");
                ui.selectable_value(&mut self.cumulative, true, "Cumulative");
            });
            if previous != self.cumulative {
                self.clear_trend();
            }
        }
        self.metric_picker(ui);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.rows.is_empty() && !self.preview,
                    Button::new("New plot"),
                )
                .clicked()
            {
                self.save_graph(false);
            }
            if ui
                .add_enabled(
                    !self.rows.is_empty() && !self.doc.lib.plots.is_empty(),
                    Button::new("Add series"),
                )
                .on_hover_text("Append to the open or most recent matching plot")
                .clicked()
            {
                self.save_graph(true);
            }
            if ui
                .button(format!("Plots ({})", self.doc.lib.plots.len()))
                .clicked()
            {
                self.session.graph = Some(0);
            }
        });
        let mut axis_edit = false;
        ui.collapsing("Edit X axis", |ui| {
            ui.text_edit_singleline(&mut self.doc.axis);
            for (i, e) in self.doc.list.iter_mut().filter(|e| e.selected).enumerate() {
                ui.horizontal(|ui| {
                    axis_edit |= ui
                        .add(DragValue::new(&mut e.x).speed(0.01).max_decimals(8))
                        .changed();
                    ui.add(
                        Label::new(format!(
                            "{}  {}",
                            i + 1,
                            self.doc
                                .lib
                                .items
                                .get(&e.path)
                                .map(|r| r.label())
                                .unwrap_or_else(|| name(&e.path))
                        ))
                        .truncate(),
                    );
                });
            }
        });
        if axis_edit {
            self.clear_trend();
            if self.studio.global
                && self.mode == Mode::Fit
                && self.doc.lab.global.centers == "Linear"
            {
                self.measure(false);
            }
        }
        if !self.expanded {
            self.series(
                ui,
                if ui.ctx().screen_rect().height() < 800. {
                    180.
                } else {
                    215.
                },
            )
        }
        self.trend_controls(ui);
        if !self.rows.is_empty() && !(self.mode == Mode::Integral && self.cumulative) {
            ui.small("Click a point to highlight its spectrum.");
        }
        if ui
            .add_enabled(!self.rows.is_empty(), Button::new("Export CSV"))
            .clicked()
        {
            self.save_csv();
        }
        ui.separator();
        if self.rows.is_empty() {
            return;
        }
        CollapsingHeader::new("Detailed results and notes")
            .default_open(
                self.rows
                    .iter()
                    .any(|r| r["notes"].as_array().is_some_and(|a| !a.is_empty())),
            )
            .show(ui, |ui| {
                for row in &self.rows {
                    let i = row["index"].as_u64().unwrap_or(0) as usize;
                    if let Some(t) = self.traces.get(i) {
                        ui.colored_label(color(i), format!("{}   {}", i + 1, t.label));
                        if self.mode == Mode::Track {
                            for (j, c) in row["components"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .enumerate()
                            {
                                ui.small(if c.is_null() {
                                    format!("P{}    unresolved", j + 1)
                                } else {
                                    format!(
                                        "P{}    {} Hz   ·   height {}",
                                        j + 1,
                                        number(&c["f0"]),
                                        number(&c["height"])
                                    )
                                });
                            }
                        } else if self.mode == Mode::Fit {
                            for (j, c) in row["components"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .enumerate()
                            {
                                ui.small(format!(
                                    "P{}   {} Hz   ·   {} mHz\nI0 {}   ·   {}°",
                                    j + 1,
                                    number(&c["f0"]),
                                    number(&c["FWHM_mHz"]),
                                    number(&c["I_0"]),
                                    number(&c["p0"])
                                ));
                                if c["se_width"].is_number() {
                                    ui.small(format!(
                                        "Approx. SE   f {} Hz   ·   width {} mHz",
                                        number(&c["se_f0"]),
                                        number(&c["se_width"])
                                    ));
                                }
                            }
                            if !self.preview {
                                ui.small(format!("RMS  {}", number(&row["rms"])));
                            }
                        } else if self.mode == Mode::Integral {
                            ui.label(number(&row["integral"]));
                        } else {
                            ui.label(format!("SNR   {}", number(&row["snr"])));
                            ui.small(format!(
                                "Peak {}   ·   SD {}",
                                number(&row["peak"]),
                                number(&row["noise_sd"])
                            ));
                        }
                        for note in row["notes"].as_array().into_iter().flatten() {
                            ui.colored_label(Color32::DARK_RED, note.as_str().unwrap_or(""));
                        }
                    }
                }
            });
    }
    pub(super) fn save_csv(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("ZULF-analysis.csv")
            .add_filter("CSV", &["csv"])
            .save_file()
        {
            self.status = if path.extension().is_none_or(|s| s != "csv") {
                "Choose a .csv filename".into()
            } else {
                match self.export(&path) {
                    Ok(()) => format!("Saved {}", name(&path)),
                    Err(e) => e.to_string(),
                }
            };
        }
    }
    pub(super) fn export(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let mut writer = csv::Writer::from_path(path)?;
        writer.write_record([
            "spectrum",
            "axis",
            "x",
            "view",
            "signal_unit",
            "phase_deg",
            "regions_Hz",
            "integral_method",
            "baseline",
            "integral",
            "peak",
            "noise_sd",
            "snr",
            "fit_or_preview",
            "peak_number",
            "f0_Hz",
            "I_0",
            if self.mode == Mode::Track {
                "half_prominence_width_mHz"
            } else {
                "FWHM_mHz"
            },
            "phase_fit_deg",
            "rms",
            "notes",
            "processing",
            "P1_ms",
            "pivot_Hz",
            "window_and_baseline",
            "arithmetic",
            "height",
            "gap_mHz",
            "midpoint_Hz",
            "height_ratio",
            "approx_SE_f0_Hz",
            "approx_SE_width_mHz",
            "approx_SE_I0",
            "approx_SE_phase_deg",
            "analysis_settings",
            "series_model",
            "series_fit",
            "series_metric",
            "series_line",
            "series_min_x",
            "series_rms",
        ])?;
        let xs = self.doc.x_values();
        let profiles = self.profiles();
        let fmt = |v: &Value| {
            if v.is_null() {
                String::new()
            } else {
                v.to_string()
            }
        };
        for row in &self.rows {
            let i = row["index"].as_u64().unwrap() as usize;

            let rec = self.doc.record(i);
            let (phase, delay, pivot) = self.doc.rotation(i);
            let params = rec.map(|r| &r.params).unwrap_or(&self.doc.params);
            let comps = row["components"].as_array();
            for j in 0..comps.map_or(1, Vec::len) {
                let c = &row["components"][j];
                writer.write_record([
                    csv_text(&self.traces[i].label),
                    csv_text(&self.doc.axis),
                    xs[i].to_string(),
                    self.doc.tab.clone(),
                    if params.rescale_data {
                        "pT"
                    } else {
                        "raw"
                    }
                    .into(),
                    phase.to_string(),
                    profiles.get(i).map(|p|p["regions"].to_string()).unwrap_or_default(),
                    rec.map(|r|r.method.clone()).unwrap_or_else(||self.doc.method.clone()),
                    rec.map(|r|r.baseline.clone()).unwrap_or_else(||self.doc.baseline.clone()),
                    fmt(&row["integral"]),
                    fmt(&row["peak"]),
                    fmt(&row["noise_sd"]),
                    fmt(&row["snr"]),
                    if comps.is_none() {
                        ""
                    }else if self.mode==Mode::Track{"tracking"} else if self.preview {
                        "preview"
                    }else if self.studio.global{"global"} else {
                        "fit"
                    }
                    .into(),
                    if comps.is_some() {
                        (j + 1).to_string()
                    } else {
                        String::new()
                    },
                    fmt(&c["f0"]),
                    fmt(&c["I_0"]),
                    fmt(&c["FWHM_mHz"]),
                    fmt(&c["p0"]),
                    fmt(&row["rms"]),
                    fmt(&row["notes"]),
                    serde_json::to_string(params)?,
                    delay.to_string(),pivot.to_string(),serde_json::to_string(rec.map(|r|&r.extra).unwrap_or(&self.doc.lab.filters))?,serde_json::to_string(rec.map(|r|&r.math).unwrap_or(&self.doc.lab.math))?,
                    fmt(&c["height"]),fmt(&row["gap"]),fmt(&row["center"]),fmt(&row["ratio"]),fmt(&c["se_f0"]),fmt(&c["se_width"]),fmt(&c["se_I0"]),fmt(&c["se_phase"]),
                    json!({"tracking":self.doc.lab.tracking,"global":self.doc.lab.global,"band":rec.map(|r|r.band),"profile":profiles.get(i),"shift_Hz":rec.map(|r|r.shift),"factor":rec.map(|r|r.factor),"additional_areas":row["areas"]}).to_string(),
                    if self.studio.trend.is_null(){String::new()}else if self.studio.model=="Custom"{csv_text(&self.studio.expression)}else{self.studio.model.clone()},
                    fmt(&self.studio.trend["params"]), self.studio.metric.clone(),csv_text(&self.line_name(self.studio.line)),
                    fmt(&self.studio.trend["origin"]),fmt(&self.studio.trend["rms"]),
                ])?;
            }
        }
        writer.flush()?;
        Ok(())
    }
}

impl Viewer {
    pub fn interval_controls(&mut self, ui: &mut Ui) {
        let idx = self.targeted();
        let mut list = self
            .doc
            .record(idx)
            .and_then(|r| r.intervals.get(&self.doc.tab))
            .cloned()
            .unwrap_or_default();
        let mut changed = false;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    self.doc.get("integral").is_some(),
                    Button::new("Keep & add region"),
                )
                .clicked()
            {
                list.push(self.doc.get("integral").unwrap());
                self.doc.regions.remove(&self.doc.region("integral"));
                self.tool = "Integral".into();
                changed = true;
            }
            if !list.is_empty() && ui.small_button("Clear saved").clicked() {
                list.clear();
                changed = true;
            }
        });
        let mut del = None;
        for (j, b) in list.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("I{}", j + 1));
                let mut r = *b;
                for x in &mut r {
                    ui.add(DragValue::new(x).speed(0.001).max_decimals(6));
                }
                if r[0] < r[1] && r != *b {
                    changed = true;
                    *b = r;
                }
                if ui.small_button("×").clicked() {
                    del = Some(j);
                }
                if let Some(row) = self
                    .rows
                    .iter()
                    .find(|r| r["index"].as_u64() == Some(idx as u64))
                {
                    ui.small(number(&row["areas"][j]));
                }
            });
        }
        if let Some(j) = del {
            list.remove(j);
            changed = true;
        }
        if changed {
            let tab = self.doc.tab.clone();
            let subset = self.subset();
            for i in 0..self.traces.len() {
                if subset.is_empty() || subset.contains(&i) {
                    if let Some(r) = self.doc.record_mut(i) {
                        r.intervals.insert(tab.clone(), list.clone());
                    }
                }
            }
            self.store_regions();
            self.measure(false);
        }
    }
}

#[test]
fn results_drawer_keeps_unresolved_peaks_and_selection() {
    let ctx = Context::default();
    let mut app = Viewer::new(&ctx, vec![]);
    app.mode = Mode::Track;
    app.traces = vec![Trace {
        label: "Scan A".into(),
        ..Default::default()
    }];
    app.rows = vec![json!({"index":0,"components":[null,{"f0":2.5,"height":3.0}]})];
    let saved = app.rows.clone();
    for open in [true, false, true] {
        app.results_open = open;
        let output = ctx.run(RawInput::default(), |ctx| app.results_panel(ctx));
        let labels = output
            .shapes
            .iter()
            .filter_map(|s| {
                if let Shape::Text(t) = &s.shape {
                    Some(t.galley.text())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(labels.contains(&"P2"), open);
        assert_eq!(labels.contains(&"—"), open);
        assert_eq!(app.rows, saved);
        assert_eq!(app.mode, Mode::Track);
    }
}

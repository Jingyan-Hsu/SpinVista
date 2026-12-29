use super::*;
use lab::{choose, spark};
pub type Groups = BTreeMap<usize, Vec<(f64, f64, usize)>>;

pub fn derived(row: &mut Value) {
    for key in ["gap", "center", "ratio"] {
        row[key] = Value::Null;
    }
    let a = &row["components"][0];
    let b = &row["components"][1];
    if let (Some(x), Some(y), Some(h1), Some(h2)) = (
        a["f0"].as_f64(),
        b["f0"].as_f64(),
        a["height"].as_f64(),
        b["height"].as_f64(),
    ) {
        row["gap"] = json!((y - x).abs() * 1000.);
        row["center"] = json!((x + y) * 0.5);
        if h1 != 0. {
            row["ratio"] = json!(h2 / h1);
        }
    }
}
impl Viewer {
    pub fn plot_groups(&self) -> Groups {
        let keys = self.doc.nkeys();
        let xs = self.doc.x_values();
        let mut groups = Groups::new();
        let metric = self.studio.metric.as_str();
        for row in &self.rows {
            let i = row["index"].as_u64().unwrap_or_default() as usize;
            let Some(&x) = xs.get(i) else { continue };
            if self.mode == Mode::Integral && self.cumulative {
                for q in row["curve"].as_array().into_iter().flatten() {
                    if let (Some(x), Some(y)) = (q[0].as_f64(), q[1].as_f64()) {
                        groups.entry(i).or_default().push((x, y, i));
                    }
                }
            } else if let Some(y) = row[metric].as_f64() {
                groups
                    .entry(self.doc.channel(i))
                    .or_default()
                    .push((x, y, i));
            } else {
                for (j, peak) in row["components"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    if let Some(y) = peak[metric].as_f64() {
                        groups
                            .entry(j * keys + self.doc.channel(i))
                            .or_default()
                            .push((x, y, i));
                    }
                }
            }
        }
        if self.mode == Mode::Integral && !self.cumulative {
            for row in &self.rows {
                let Some(i) = row["index"].as_u64().map(|n| n as usize) else {
                    continue;
                };
                for (j, a) in row["areas"].as_array().into_iter().flatten().enumerate() {
                    if let (Some(&x), Some(y)) = (xs.get(i), a.as_f64()) {
                        groups
                            .entry((j + 1) * keys + self.doc.channel(i))
                            .or_default()
                            .push((x, y, i));
                    }
                }
            }
        }
        for pts in groups.values_mut() {
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        groups
    }
    pub fn metric_name(&self) -> String {
        let unit = if self.doc.params.rescale_data {
            "pT"
        } else {
            "raw"
        };
        if self.mode == Mode::Integral && self.cumulative {
            return format!("Cumulative integral ({unit})");
        }
        match self.studio.metric.as_str() {
            "I_0" => format!("I0 ({unit})"),
            "f0" => "Frequency (Hz)".into(),
            "center" => "P1/P2 midpoint (Hz)".into(),
            "FWHM_mHz" if self.mode == Mode::Track => "Half-prominence width (mHz)".into(),
            "FWHM_mHz" => "FWHM (mHz)".into(),
            "p0" => "Phase (°)".into(),
            "height" | "peak" => format!("Height ({unit}/Hz)"),
            "snr" => "SNR".into(),
            "noise_sd" => format!("Noise SD ({unit}/Hz)"),
            "gap" => "Separation (mHz)".into(),
            "ratio" => "Height P2 / P1".into(),
            "rms" => "RMS residual".into(),
            _ => format!("Integral ({unit})"),
        }
    }
    pub fn line_name(&self, k: usize) -> String {
        let key = self.doc.key_name(k);
        if self.mode == Mode::Integral && k >= self.doc.nkeys() {
            return format!("I{} · {key}", k / self.doc.nkeys());
        }
        if matches!(
            self.studio.metric.as_str(),
            "f0" | "FWHM_mHz" | "I_0" | "height" | "p0"
        ) {
            format!("P{} · {}", k / self.doc.nkeys() + 1, key)
        } else {
            key
        }
    }
    pub fn metric_picker(&mut self, ui: &mut Ui) {
        let names: &[(&str, &str)] = match self.mode {
            Mode::Track => &[
                ("f0", "Peak frequency"),
                ("gap", "Separation P1–P2"),
                ("center", "Midpoint P1–P2"),
                ("height", "Height"),
                ("ratio", "Height ratio P2/P1"),
                ("FWHM_mHz", "Half-prominence width"),
            ],
            Mode::Fit => &[
                ("I_0", "I0"),
                ("f0", "Peak frequency"),
                ("gap", "Separation P1–P2"),
                ("center", "Midpoint P1–P2"),
                ("height", "Component height"),
                ("ratio", "Height ratio P2/P1"),
                ("FWHM_mHz", "FWHM"),
                ("p0", "Phase"),
                ("rms", "Fit residual RMS"),
            ],
            Mode::Snr => &[
                ("snr", "SNR"),
                ("peak", "Peak height"),
                ("noise_sd", "Noise SD"),
            ],
            _ => return,
        };
        ComboBox::from_id_salt("metric")
            .selected_text(self.metric_name())
            .width(ui.available_width() - 5.)
            .show_ui(ui, |ui| {
                for &(id, title) in names {
                    if ui
                        .selectable_value(&mut self.studio.metric, id.into(), title)
                        .changed()
                    {
                        self.clear_trend();
                    }
                }
            });
    }
    pub fn clear_trend(&mut self) {
        self.studio.trend = Value::Null;
        if self.busy && !self.rows.is_empty() && self.loaded {
            self.seq += 1;
            self.busy = false;
        }
    }
    pub fn fit_trend(&mut self) {
        let groups = self.plot_groups();
        if let Some(pts) = groups.get(&self.studio.line) {
            self.studio.trend = Value::Null;
            self.send(json!({"op":"trend","points":pts.iter().map(|(x,y,_)|[*x,*y]).collect::<Vec<_>>(),
                "model":self.studio.model,"degree":self.studio.degree,"expression":self.studio.expression,"initial":self.studio.initial}));
        }
    }
    pub fn trend_controls(&mut self, ui: &mut Ui) {
        if self.rows.is_empty() || self.mode == Mode::Integral && self.cumulative {
            return;
        }
        let groups = self.plot_groups();
        if groups.is_empty() {
            ui.small("No complete values for this metric.");
            return;
        }
        if !groups.contains_key(&self.studio.line) {
            self.studio.line = *groups.keys().next().unwrap();
            self.clear_trend();
        }
        ui.horizontal_wrapped(|ui| {
            for &k in groups.keys() {
                if ui
                    .selectable_label(
                        k == self.studio.line,
                        RichText::new(self.line_name(k)).color(color(k)),
                    )
                    .clicked()
                {
                    self.studio.line = k;
                    self.clear_trend();
                }
            }
        });
        let mut change = false;
        ui.horizontal_wrapped(|ui| {
            change |= choose(
                ui,
                "series model",
                &mut self.studio.model,
                &[
                    "Linear",
                    "Polynomial",
                    "Decay",
                    "Buildup",
                    "Damped sine",
                    "Rabi",
                    "Custom",
                ],
            );
            if ui
                .add_enabled(
                    !self.busy && groups[&self.studio.line].len() > 1,
                    Button::new("Fit curve"),
                )
                .clicked()
            {
                self.fit_trend();
            }
        });
        match self.studio.model.as_str() {
            "Polynomial" => {
                ui.horizontal(|ui| {
                    ui.label("Degree");
                    change |= ui
                        .add(DragValue::new(&mut self.studio.degree).range(1..=6))
                        .changed();
                });
            }
            "Custom" => {
                ui.small("Use x, a–f, pi, + − * / **, exp, sin, cos, log, sqrt, abs.");
                change |= ui
                    .text_edit_singleline(&mut self.studio.expression)
                    .changed();
                ui.horizontal_wrapped(|ui| {
                    for (n, v) in "abcdef".chars().zip(&mut self.studio.initial) {
                        ui.label(n.to_string());
                        change |= ui.add(DragValue::new(v).speed(0.01)).changed();
                    }
                });
            }
            "Decay" => {
                ui.small("C + A exp(−t/τ)");
            }
            "Buildup" => {
                ui.small("C + A [1 − exp(−t/τ)]");
            }
            "Rabi" => {
                ui.small("C + A sin²(π f t + φ)");
            }
            "Damped sine" => {
                ui.small("C + A exp(−t/τ) sin(2π f t + φ)");
            }
            _ => {}
        }
        if change {
            self.clear_trend();
        }
        if !self.studio.trend.is_null() {
            let fit = &self.studio.trend;
            let params: Vec<_> = fit["params"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| {
                    let term = p[0].as_str().unwrap_or("");
                    let label = match (self.studio.model.as_str(), term) {
                        ("Linear", "x^0") => "Intercept",
                        ("Linear", "x^1") => "Slope",
                        _ => term,
                    };
                    format!("{}  {:.6}", label, p[1].as_f64().unwrap_or(0.))
                })
                .collect();
            ui.colored_label(TEAL, params.join("   ·   "));
            ui.small(format!(
                "RMS {:.5}   ·   {} points",
                fit["rms"].as_f64().unwrap_or(0.),
                groups[&self.studio.line].len()
            ));
            if matches!(
                self.studio.model.as_str(),
                "Decay" | "Buildup" | "Rabi" | "Damped sine"
            ) {
                ui.small(format!(
                    "t = X − {:.5}",
                    fit["origin"].as_f64().unwrap_or(0.)
                ));
            }
            ui.checkbox(&mut self.studio.plot_residual, "Show curve residuals");
            if self.studio.plot_residual {
                spark(ui, &fit["residual"], "Residual vs X", 78., true);
            }
        }
    }
    pub fn track_controls(&mut self, ui: &mut Ui) {
        let opts = &mut self.doc.lab.tracking;
        let mut changed = false;
        Grid::new("peaks").num_columns(2).show(ui, |ui| {
            ui.label("Tracks per channel");
            changed |= ui
                .add(DragValue::new(&mut opts.count).range(1..=12))
                .changed();
            ui.end_row();
            for (name, value, max) in [
                ("Prominence (%)", &mut opts.threshold, 100.),
                ("Min. gap (mHz)", &mut opts.spacing, 1e6),
                ("Max. step (mHz)", &mut opts.jump, 1e6),
            ] {
                ui.label(name);
                changed |= ui
                    .add(DragValue::new(value).speed(0.2).range(0.01..=max))
                    .changed();
                ui.end_row();
            }
        });
        if changed {
            self.expanded = false;
            self.rows.clear();
            self.clear_trend();
            self.studio.edit_peak = None;
            if self.busy && self.loaded {
                self.seq += 1;
                self.busy = false;
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.loaded && !self.busy, Button::new("Track peaks"))
                .clicked()
            {
                if self.doc.get("track").is_none() {
                    self.doc.set("track", self.range());
                    self.store_regions();
                }
                self.measure(false);
            }
            if !self.rows.is_empty() {
                ui.small(format!(
                    "{} to review",
                    self.rows
                        .iter()
                        .filter(|r| r["notes"].as_array().is_some_and(|a| !a.is_empty()))
                        .count()
                ));
            }
        });
        if !self.rows.is_empty() {
            ui.collapsing("Review assignments",|ui|{
                ui.horizontal(|ui|{
                    ui.label("Trace");
                    let mut n=self.active_trace+1;
                    if ui.add(DragValue::new(&mut n).range(1..=self.traces.len().max(1))).changed(){self.focus_trace(n-1,false,false);}
                });
                ui.small("Choose a peak and click its new position in the spectrum. Click × to discard a peak.");
                let mut discard=None;
                ui.horizontal_wrapped(|ui|{
                    for j in 0..self.doc.lab.tracking.count{
                        if ui.selectable_label(self.studio.edit_peak==Some(j),format!("P{}",j+1)).clicked(){
                            self.studio.edit_peak=if self.studio.edit_peak==Some(j){None}else{Some(j)};
                            self.expanded=false;
                        }
                        if ui.small_button("×").clicked(){discard=Some(j);}
                    }
                });
                if let Some(j)=discard{self.assign_peak(j,None);}
            });
        }
    }
    pub fn assign_peak(&mut self, j: usize, hz: Option<f64>) {
        let i = self.active_trace;
        let Some(t) = self.traces.get(i) else { return };
        let Some(row) = self
            .rows
            .iter_mut()
            .find(|r| r["index"].as_u64() == Some(i as u64))
        else {
            return;
        };
        let Some(peak) = row["components"].get_mut(j) else {
            return;
        };
        *peak = if let Some(hz) = hz {
            let bin = (((hz - t.origin) / t.df).round() as usize).min(t.nf - 1);
            json!({"f0":t.origin+bin as f64*t.df,"height":t.re[bin].hypot(t.im[bin]),"manual":true})
        } else {
            Value::Null
        };
        row["notes"] = json!(["Manually edited. Review assignments."]);
        derived(row);
        self.studio.edit_peak = None;
        self.clear_trend();
    }
    pub fn fit_controls(&mut self, ui: &mut Ui) {
        let mut changed = false;
        if ui
            .checkbox(&mut self.studio.global, "Global fit across traces")
            .changed()
        {
            self.scope = None;
            changed = true;
        }
        if self.studio.global {
            let opts = &mut self.doc.lab.global;
            ui.horizontal(|ui| {
                ui.label("Centers");
                changed |= choose(
                    ui,
                    "centers",
                    &mut opts.centers,
                    &["Shared", "Free", "Linear", "Locked"],
                );
            });
            if opts.centers == "Linear" {
                ui.small("Each center varies linearly with X. Set X values before fitting.");
            }
            if opts.centers != "Locked" {
                ui.horizontal(|ui| {
                    ui.label("Center bounds ±");
                    changed |= ui
                        .add(
                            DragValue::new(&mut opts.radius)
                                .speed(0.5)
                                .range(0.001..=1e6)
                                .suffix(" mHz"),
                        )
                        .changed();
                });
            }
            ui.horizontal_wrapped(|ui| {
                changed |= ui.checkbox(&mut opts.width, "Share width").changed();
                changed |= ui.checkbox(&mut opts.phase, "Share phase").changed();
            });
            ui.small("Amplitude varies per trace. Shared parameters link the same peak across all selected channels.");
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.studio.components, "Components");
            ui.checkbox(&mut self.studio.residual, "Residuals");
        });
        if self.studio.residual {
            if let Some(row) = self
                .rows
                .iter()
                .find(|r| r["index"].as_u64() == Some(self.active_trace as u64))
                .or_else(|| self.rows.first())
            {
                spark(
                    ui,
                    &row["residual"],
                    &format!("Residual #{} · Hz", row["index"].as_u64().unwrap_or(0) + 1),
                    78.,
                    true,
                );
            }
        }
        if changed {
            self.measure(false);
        }
    }
}

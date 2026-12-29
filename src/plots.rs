use super::*;
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Series {
    pub label: String,
    pub points: Vec<(f64, f64, usize)>,
    pub fit: Value,
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Analysis {
    pub title: String,
    pub axis: String,
    pub unit: String,
    pub series: Vec<Series>,
    pub mode: Mode,
    pub rows: Vec<Value>,
    pub members: Vec<PathBuf>,
    pub metric: String,
    pub tab: String,
    pub settings: Value,
    pub global: bool,
}
impl Viewer {
    fn capture_plot(&self) -> Option<Analysis> {
        if self.rows.is_empty() || self.mode == Mode::View || self.preview {
            return None;
        }
        let cumulative = self.mode == Mode::Integral && self.cumulative;
        let mut series = vec![];
        for (k, pts) in self.plot_groups() {
            let label = if cumulative {
                self.traces
                    .get(k)
                    .map(|t| t.label.clone())
                    .unwrap_or_default()
            } else {
                self.line_name(k)
            };
            series.push(Series {
                label,
                points: pts,
                fit: if self.studio.line == k {
                    self.studio.trend.clone()
                } else {
                    Value::Null
                },
            });
        }
        let members = self.doc.selected().map(|e| e.path.clone()).collect();
        let unit = self.metric_name();
        let title = format!(
            "{:?} {}  ·  {}",
            self.mode,
            self.doc.lib.plots.len() + 1,
            unit
        );
        Some(Analysis {
            title,
            axis: if cumulative {
                "Frequency (Hz)".into()
            } else {
                self.doc.axis.clone()
            },
            unit,
            series,
            mode: self.mode,
            rows: self.rows.clone(),
            members,
            metric: self.studio.metric.clone(),
            tab: self.doc.tab.clone(),
            settings: json!({"processing":self.processing_signature(),"profiles":self.profiles(),"regions":self.doc.regions,"guesses":self.doc.guesses,"tracking":self.doc.lab.tracking,"global":self.doc.lab.global,"x":self.doc.x_values()}),
            global: self.studio.global,
        })
    }
    pub fn snapshot_result(&mut self) {
        if let Some(plot) = self.capture_plot() {
            if !self.doc.lib.plots.iter().any(|a| {
                a.members == plot.members
                    && a.rows == plot.rows
                    && a.settings == plot.settings
                    && a.metric == plot.metric
                    && a.series
                        .iter()
                        .map(|s| &s.fit)
                        .eq(plot.series.iter().map(|s| &s.fit))
            }) {
                self.doc.lib.plots.push(plot);
            }
        }
    }
    pub fn save_graph(&mut self, append: bool) {
        if let Some(mut plot) = self.capture_plot() {
            let mut dest = None;
            if append {
                let i = self
                    .session
                    .graph
                    .unwrap_or(self.doc.lib.plots.len().saturating_sub(1));
                if let Some(saved) = self.doc.lib.plots.get_mut(i) {
                    if saved.axis != plot.axis
                        || saved.unit != plot.unit
                        || saved.members != plot.members
                    {
                        self.status = "Choose a plot with matching spectra and axes.".into();
                        return;
                    }
                    for mut s in plot.series {
                        s.label = format!("{} · {}", s.label, saved.series.len() + 1);
                        saved.series.push(s);
                    }
                    if saved.settings.get("additional").is_none() {
                        saved.settings["additional"] = json!([]);
                    }
                    saved.settings["additional"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!({"settings":plot.settings,"rows":plot.rows}));
                    dest = Some(i)
                }
            } else {
                if !self.session.graph_title.trim().is_empty() {
                    plot.title = std::mem::take(&mut self.session.graph_title);
                }
                dest = Some(self.doc.lib.plots.len());
                self.doc.lib.plots.push(plot);
            }
            self.session.graph = dest;
            self.session.curve = 0;
        }
    }
    pub fn plot_window(&mut self, ctx: &Context) {
        let Some(mut i) = self.session.graph else {
            return;
        };
        let mut open = true;
        let mut reopen = false;
        let mut create = false;
        let mut remove = false;
        let mut fit = false;
        let mut save = false;
        let mut jump = None;
        let mut png = None;
        let n = self.doc.lib.plots.len();
        i = i.min(n.saturating_sub(1));
        Window::new("Data Analysis")
            .default_width(580.)
            .default_pos(pos2(230., 132.))
            .resizable(true)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.strong("New graph");
                    for (label, m) in [
                        ("Integrals", Mode::Integral),
                        ("SNR", Mode::Snr),
                        ("Peaks", Mode::Track),
                    ] {
                        if ui
                            .add_enabled(!self.matrix() && self.loaded, Button::new(label))
                            .clicked()
                        {
                            self.set_mode(m);
                            let key = match m {
                                Mode::Integral => "integral",
                                Mode::Snr => "signal",
                                _ => "track",
                            };
                            self.doc.regions.remove(&self.doc.region(key));
                            self.seq += 1;
                            self.busy = false;
                            self.rows.clear();
                            self.session.auto_plot = true;
                            self.status =
                                "Draw a region on the spectrum to create the graph".into();
                            create = true;
                        }
                    }
                    if n > 0 {
                        if let Some(page) = self.doc.active.and_then(|j| self.doc.pages.get_mut(j))
                        {
                            let is_pinned = page.pins.contains(&i);
                            if ui
                                .add_enabled(
                                    is_pinned || page.pins.len() < 2,
                                    Button::new(if is_pinned { "Unpin" } else { "Pin to page" }),
                                )
                                .clicked()
                            {
                                if is_pinned {
                                    page.pins.retain(|&j| j != i);
                                } else {
                                    page.pins.push(i);
                                }
                                create = true;
                            }
                        }
                    }
                });
                if n == 0 || create {
                    ui.label("Choose a graph type above, then drag across the spectrum.");
                    return;
                }
                ui.horizontal(|ui| {
                    ComboBox::from_id_salt("plot list")
                        .selected_text(format!("Plot {} / {}", i + 1, n))
                        .show_ui(ui, |ui| {
                            for (j, p) in self.doc.lib.plots.iter().enumerate() {
                                if ui.selectable_value(&mut i, j, &p.title).clicked() {
                                    self.session.curve = 0;
                                }
                            }
                        });
                    let g = &mut self.doc.lib.plots[i];
                    ui.add(TextEdit::singleline(&mut g.title).desired_width(200.));
                    save = ui.button("CSV").clicked();
                    remove = ui.button("Delete").clicked();
                });
                let g = &mut self.doc.lib.plots[i];
                if matches!(g.mode, Mode::Track | Mode::Fit) {
                    reopen = ui
                        .button("Reopen measured spectra and assignments")
                        .clicked();
                }
                if g.series.is_empty() {
                    ui.label("No resolved values for this metric.");
                    return;
                }
                let mut c = self.session.curve.min(g.series.len() - 1);
                ui.horizontal_wrapped(|ui| {
                    for (j, s) in g.series.iter().enumerate() {
                        ui.selectable_value(&mut c, j, RichText::new(&s.label).color(color(j)));
                    }
                });
                self.session.curve = c;
                let (r, hit) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 205.), Sense::click());
                let points = g.series.iter().flat_map(|s| {
                    s.points.iter().map(|t| (t.0, t.1)).chain(
                        s.fit["curve"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|v| Some((v[0].as_f64()?, v[1].as_f64()?))),
                    )
                });
                let mut x = [f64::INFINITY, f64::NEG_INFINITY];
                let mut y = x;
                for (a, b) in points {
                    x = [x[0].min(a), x[1].max(a)];
                    y = [y[0].min(b), y[1].max(b)];
                }
                for v in [&mut x, &mut y] {
                    if v[0] == v[1] {
                        v[0] -= 0.5;
                        v[1] += 0.5;
                    }
                    let d = (v[1] - v[0]) * 0.08;
                    v[0] -= d;
                    v[1] += d;
                }
                let ax = charts::Axes {
                    rect: charts::plot_area(r),
                    x,
                    y,
                };
                ui.painter().rect_filled(r, 0., Color32::WHITE);
                ax.draw(ui.painter(), &g.axis, &g.unit, true);
                for (j, s) in g.series.iter().enumerate() {
                    let line: Vec<_> = s.points.iter().map(|&(x, y, _)| ax.point(x, y)).collect();
                    for (&p, (_, _, idx)) in line.iter().zip(&s.points) {
                        if line.len() < 400 {
                            ui.painter()
                                .circle_filled(p, if j == c { 3.5 } else { 2. }, color(j));
                        }
                        if hit.clicked()
                            && hit
                                .interact_pointer_pos()
                                .is_some_and(|q| p.distance(q) < 7.)
                        {
                            jump = g.members.get(*idx).cloned();
                        }
                    }
                    ui.painter()
                        .add(Shape::line(line, Stroke::new(1.3_f32, color(j))));
                    let fitline: Vec<_> = s.fit["curve"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|v| Some(ax.point(v[0].as_f64()?, v[1].as_f64()?)))
                        .collect();
                    if fitline.len() > 1 {
                        ui.painter().add(Shape::line(
                            fitline,
                            Stroke::new(2.0_f32, Color32::DARK_RED),
                        ));
                    }
                }
                let s = &mut g.series[c];
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut s.label).desired_width(100.));
                    lab::choose(
                        ui,
                        "stored_model",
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
                    fit = ui
                        .add_enabled(self.session.fit_job.is_none(), Button::new("Fit series"))
                        .clicked();
                    if ui.button("Plot PNG").clicked() {
                        png = Some(r);
                    }
                });
                if self.studio.model == "Custom" {
                    ui.text_edit_singleline(&mut self.studio.expression);
                }
                if self.studio.model == "Polynomial" {
                    ui.add(
                        DragValue::new(&mut self.studio.degree)
                            .range(1..=6)
                            .prefix("Degree "),
                    );
                }
                if let Some(rms) = s.fit["rms"].as_f64() {
                    ui.small(format!(
                        "{}    RMS {rms:.5}    {}",
                        s.fit["model"], s.fit["params"]
                    ));
                }
                ScrollArea::vertical()
                    .id_salt("graph rows")
                    .max_height(135.)
                    .show(ui, |ui| {
                        let mut changed = false;
                        Grid::new("xy").striped(true).show(ui, |ui| {
                            ui.strong("Spectrum");
                            ui.strong(&g.axis);
                            ui.strong(&g.unit);
                            ui.end_row();
                            for (x, y, idx) in &mut s.points {
                                let label = g
                                    .members
                                    .get(*idx)
                                    .and_then(|id| self.doc.lib.items.get(id))
                                    .map(|r| r.label())
                                    .unwrap_or_else(|| format!("#{}", *idx + 1));
                                if ui.selectable_label(false, label).clicked() {
                                    jump = g.members.get(*idx).cloned();
                                }
                                changed |= ui
                                    .add(DragValue::new(x).speed(0.001).max_decimals(9))
                                    .changed();
                                changed |= ui
                                    .add(DragValue::new(y).speed(0.001).max_decimals(9))
                                    .changed();
                                ui.end_row();
                            }
                        });
                        if changed {
                            s.fit = Value::Null;
                        }
                        if !ui.input(|i| i.pointer.any_down()) {
                            s.points.sort_by(|a, b| a.0.total_cmp(&b.0));
                        }
                    });
                ui.small("Edits affect this plot only. Click a point or row to open its source.");
                ui.collapsing("Measurement details", |ui| {
                    ScrollArea::vertical().max_height(104.).show(ui, |ui| {
                        for row in &g.rows {
                            let mut v = row.clone();
                            if let Some(obj) = v.as_object_mut() {
                                for k in ["curve", "residual"] {
                                    obj.remove(k);
                                }
                                if let Some(c) =
                                    obj.get_mut("components").and_then(Value::as_array_mut)
                                {
                                    for p in c {
                                        if let Some(o) = p.as_object_mut() {
                                            o.remove("curve");
                                        }
                                    }
                                }
                            }
                            ui.small(v.to_string());
                        }
                    });
                });
            });
        if reopen {
            let ids = self.doc.lib.plots[i].members.clone();
            if let Some(page) = self.doc.pages.iter().position(|p| p.paths == ids) {
                self.activate(page, false, false);
                if self.loaded {
                    self.recover_plot(i);
                } else {
                    self.session.recall = Some(i);
                }
                self.session.graph = None;
            } else {
                self.status =
                    "The source comparison has changed. Recreate it in the original order.".into();
            }
            return;
        }
        if create {
            self.session.graph = None;
            return;
        }
        if let Some(r) = png {
            self.export_graphic(ctx, r);
        }
        if let Some(id) = jump {
            if let Some(j) = self.doc.pages.iter().position(|p| p.paths == [id.clone()]) {
                self.activate(j, false, false);
                open = false;
            }
        }
        if save {
            if let Some(path) = rfd::FileDialog::new()
                .set_file_name("analysis.csv")
                .save_file()
            {
                let g = &self.doc.lib.plots[i];
                let result = (|| -> Result<(), Box<dyn std::error::Error>> {
                    let mut w = csv::Writer::from_path(path)?;
                    w.write_record(["series", "spectrum", "axis", "x", "metric", "value", "fit"])?;
                    for s in &g.series {
                        for (x, y, k) in &s.points {
                            w.write_record([
                                tools::csv_text(&s.label),
                                g.members
                                    .get(*k)
                                    .map(|p| tools::csv_text(&self.doc.label(p)))
                                    .unwrap_or_default(),
                                tools::csv_text(&g.axis),
                                x.to_string(),
                                g.unit.clone(),
                                y.to_string(),
                                s.fit["params"].to_string(),
                            ])?;
                        }
                    }
                    w.flush()?;
                    Ok(())
                })();
                if let Err(e) = result {
                    self.status = e.to_string();
                }
            }
        }
        if fit {
            let s = &self.doc.lib.plots[i].series[self.session.curve];
            self.studio.preview_id -= 1;
            let id = self.studio.preview_id - 1;
            self.studio.preview_id = id - 1;
            let req = json!({"op":"trend","points":s.points.iter().map(|(x,y,_)|[*x,*y]).collect::<Vec<_>>(),"model":self.studio.model,"degree":self.studio.degree,"expression":self.studio.expression,"initial":self.studio.initial});
            if self.engine.tx.send((id, req)).is_ok() {
                self.session.fit_job = Some((id, i, self.session.curve));
            }
        }
        if remove {
            self.session.fit_job = None;
            self.doc.lib.plots.remove(i);
            for page in &mut self.doc.pages {
                page.pins.retain(|&j| j != i);
                for j in &mut page.pins {
                    if *j > i {
                        *j -= 1;
                    }
                }
            }
            open = n > 1;
        }
        self.session.graph = open.then_some(i);
    }
    pub fn export_graphic(&mut self, ctx: &Context, r: Rect) {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name("Spectrum.png")
            .add_filter("PNG", &["png"])
            .save_file()
        {
            self.session.capture = Some(Rect::from_min_max(
                r.min * ctx.pixels_per_point(),
                r.max * ctx.pixels_per_point(),
            ));
            self.export_image = Some(path);
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
    }
}

impl Analysis {
    pub fn draw(&self, ui: &Ui, r: Rect) {
        if r.width() < 96. || r.height() < 85. {
            return;
        }
        let mut x = [f64::INFINITY, f64::NEG_INFINITY];
        let mut y = x;
        for &(a, b, _) in self.series.iter().flat_map(|s| &s.points) {
            x = [x[0].min(a), x[1].max(a)];
            y = [y[0].min(b), y[1].max(b)];
        }
        if !x[0].is_finite() {
            return;
        }
        for v in [&mut x, &mut y] {
            let d = ((v[1] - v[0]) * 0.08).max(1e-10);
            v[0] -= d;
            v[1] += d;
        }
        let p = ui.painter().with_clip_rect(r);
        let ax = charts::Axes {
            rect: charts::plot_area(r),
            x,
            y,
        };
        ax.draw(&p, &self.axis, &self.unit, true);
        p.text(
            r.center_top(),
            Align2::CENTER_TOP,
            &self.title,
            FontId::proportional(11.),
            NAVY,
        );
        for (i, s) in self.series.iter().enumerate() {
            let pts: Vec<_> = s.points.iter().map(|&(x, y, _)| ax.point(x, y)).collect();
            if pts.len() < 100 {
                for &pt in &pts {
                    p.circle_filled(pt, 2.7, color(i));
                }
            }
            if pts.len() > 1 {
                p.add(Shape::line(pts, Stroke::new(1.2_f32, color(i))));
            }
            let fits: Vec<_> = s.fit["curve"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| Some(ax.point(v[0].as_f64()?, v[1].as_f64()?)))
                .collect();
            if fits.len() > 1 {
                p.add(Shape::line(fits, Stroke::new(1.4_f32, Color32::DARK_RED)));
            }
        }
    }
}

impl Viewer {
    pub fn processing_signature(&self) -> Value {
        Value::Array(
            (0..self.doc.selected().count())
                .map(|i| {
                    if let Some(r) = self.doc.record(i) {
                        json!([r.params, r.extra, r.band, r.rotation(), r.factor, r.shift])
                    } else {
                        Value::Null
                    }
                })
                .collect(),
        )
    }
    pub fn recover_plot(&mut self, index: usize) {
        let Some(g) = self.doc.lib.plots.get(index).cloned() else {
            return;
        };
        if g.settings["processing"] != self.processing_signature()
            || g.rows.iter().any(|r| {
                r["index"]
                    .as_u64()
                    .is_none_or(|i| i as usize >= self.traces.len())
            })
        {
            self.status =
                "The processing has changed. The saved plot remains available separately.".into();
            return;
        }
        self.seq += 1;
        self.busy = false;
        self.mode = g.mode;
        self.studio.global = g.global;
        self.studio.metric = g.metric;
        self.doc.tab = g.tab;
        self.panel = true;self.process_tab=false;
        self.preview = false;
        self.doc.regions =
            serde_json::from_value(g.settings["regions"].clone()).unwrap_or_default();
        self.doc.guesses =
            serde_json::from_value(g.settings["guesses"].clone()).unwrap_or_default();
        self.doc.lab.global =
            serde_json::from_value(g.settings["global"].clone()).unwrap_or_default();
        self.doc.lab.tracking =
            serde_json::from_value(g.settings["tracking"].clone()).unwrap_or_default();
        self.tool = if self.mode == Mode::Track {
            "Track"
        } else {
            "Peaks"
        }
        .into();
        self.rows = g.rows;
        self.studio.trend = Value::Null;
        let indices: Vec<_> = self
            .rows
            .iter()
            .filter_map(|r| r["index"].as_u64().map(|n| n as usize))
            .collect();
        if let Some(page) = self.doc.active.and_then(|i| self.doc.pages.get_mut(i)) {
            page.view.picked = indices.iter().copied().collect();
            if indices.len() == self.traces.len() {
                page.view.picked.clear();
            }
        }
        self.scope = if self.mode == Mode::Fit && indices.len() == 1 {
            Some(indices[0])
        } else {
            None
        };
        self.status = "Restored measured values. Plot-only X/Y edits remain on the graph.".into();
    }
}

use super::*;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Filters {
    pub window: String,
    pub lb: f64,
    pub background: String,
    pub exclude: bool,
    pub protected: Range,
}
impl Default for Filters {
    fn default() -> Self {
        Self {
            window: "Off".into(),
            lb: 10.,
            background: "Off".into(),
            exclude: false,
            protected: [1., 4.],
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Arithmetic {
    pub kind: String,
    pub formula: String,
    pub a: String,
    pub b: String,
    pub angle: f64,
    pub gain: f64,
    pub reference: Option<PathBuf>,
}
impl Default for Arithmetic {
    fn default() -> Self {
        Self {
            kind: "Original".into(),
            formula: String::new(),
            a: "X".into(),
            b: "Z".into(),
            angle: 0.,
            gain: -1.,
            reference: None,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Tracking {
    pub count: usize,
    pub threshold: f64,
    pub spacing: f64,
    pub jump: f64,
}
impl Default for Tracking {
    fn default() -> Self {
        Self {
            count: 2,
            threshold: 20.,
            spacing: 40.,
            jump: 80.,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Global {
    pub centers: String,
    pub width: bool,
    pub phase: bool,
    pub radius: f64,
}
impl Default for Global {
    fn default() -> Self {
        Self {
            centers: "Shared".into(),
            width: true,
            phase: false,
            radius: 150.,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Lab {
    pub delay: f64,
    pub pivot: f64,
    pub filters: Filters,
    pub math: Arithmetic,
    pub tracking: Tracking,
    pub global: Global,
}
#[derive(Serialize, Deserialize)]
struct Template {
    format: String,
    params: Params,
    hz: Range,
    filters: Filters,
    phase: f64,
    delay: f64,
    pivot: f64,
    method: String,
    baseline: String,
}
pub struct Studio {
    pub processing_targets: Vec<PathBuf>,
    pub draft_edited: bool,
    pub filters: Filters,
    pub math: Arithmetic,
    pub section: usize,
    pub inspect: Value,
    pub preview_id: u64,
    pub pending: bool,
    pub dirty: bool,
    pub pick: bool,
    pub slope_units: bool,
    pub global: bool,
    pub residual: bool,
    pub components: bool,
    pub metric: String,
    pub trend: Value,
    pub model: String,
    pub initial: [f64; 6],
    pub expression: String,
    pub degree: usize,
    pub line: usize,
    pub plot_residual: bool,
    pub edit_peak: Option<usize>,
    pub template_dialog: bool,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            processing_targets: Vec::new(),
            draft_edited: false,
            filters: Default::default(),
            math: Default::default(),
            section: 0,
            inspect: Value::Null,
            preview_id: u64::MAX,
            pending: false,
            dirty: false,
            pick: false,
            slope_units: false,
            global: false,
            residual: false,
            components: true,
            metric: "I_0".into(),
            trend: Value::Null,
            model: "Linear".into(),
            initial: [1.; 6],
            expression: "a + b * exp(-x / c)".into(),
            degree: 2,
            line: 0,
            plot_residual: false,
            edit_peak: None,
            template_dialog: false,
        }
    }
}
impl Document {
    pub fn projection(&self) -> bool {
        matches!(
            self.lab.math.kind.as_str(),
            "Projection" | "Channels" | "Formula"
        )
    }
    pub fn nkeys(&self) -> usize {
        if self.projection() {
            1
        } else {
            self.keys.len().max(1)
        }
    }
    pub fn key_name(&self, i: usize) -> String {
        if self.lab.math.kind == "Formula" {
            self.lab.math.formula.clone()
        } else if self.projection() {
            format!("{}/{}", self.lab.math.a, self.lab.math.b)
        } else {
            self.keys.get(i % self.nkeys()).cloned().unwrap_or_default()
        }
    }
    pub fn x_values(&self) -> Vec<f64> {
        if !self.lib.items.is_empty() {
            return self.selected().map(|e| e.x).collect();
        }
        if self.lab.math.kind == "Average" {
            let mean =
                self.selected().map(|e| e.x).sum::<f64>() / self.selected().count().max(1) as f64;
            vec![mean; self.nkeys()]
        } else {
            self.selected()
                .flat_map(|e| std::iter::repeat_n(e.x, self.nkeys()))
                .collect()
        }
    }
    pub fn delay(&self) -> f64 {
        if self.phase_bypassed {
            0.
        } else {
            self.lab.delay
        }
    }
    pub fn angle(&self, hz: f64) -> f64 {
        (self.effective_phase() + 0.36 * self.delay() * (hz - self.lab.pivot)).to_radians()
    }
    pub fn template(&self) -> Value {
        json!(Template {
            format: "ZULF processing 1".into(),
            params: self.params.clone(),
            hz: self.hz,
            filters: self.lab.filters.clone(),
            phase: self.effective_phase(),
            delay: self.delay(),
            pivot: self.lab.pivot,
            method: self.method.clone(),
            baseline: self.baseline.clone()
        })
    }
    fn apply_template(&mut self, data: &[u8]) -> Result<(), String> {
        let t: Template = serde_json::from_slice(data)
            .map_err(|e| format!("Invalid processing template. {e}"))?;
        if t.format != "ZULF processing 1"
            || t.params.p0 != 0.
            || !(1..=256).contains(&t.params.ZF)
            || t.hz[0] < 0.
            || t.hz[0] >= t.hz[1]
            || !(-180.0..=180.).contains(&t.phase)
            || t.filters.lb < 0.
            || t.params.ini_cut < 0.
            || t.params.ave_time < 0.
            || t.params.window_size > 1_000_000
            || t.params.rescale_data && t.params.cal_factor == 0.
            || !["Off", "Exponential", "Gaussian", "Hann"].contains(&t.filters.window.as_str())
            || !["Off", "Constant", "Linear", "Quadratic"].contains(&t.filters.background.as_str())
            || !["signed", "absolute"].contains(&t.method.as_str())
            || !["none", "endpoints", "noise"].contains(&t.baseline.as_str())
        {
            return Err("Invalid template settings".into());
        }
        self.params = t.params;
        self.hz = t.hz;
        self.lab.filters = t.filters;
        self.phase = t.phase;
        self.phase_bypassed = false;
        self.lab.delay = t.delay;
        self.lab.pivot = t.pivot;
        self.method = t.method;
        self.baseline = t.baseline;
        Ok(())
    }
}
pub fn choose(ui: &mut Ui, id: &str, value: &mut String, names: &[&str]) -> bool {
    let mut changed = false;
    ComboBox::from_id_salt(id)
        .selected_text(value.as_str())
        .show_ui(ui, |ui| {
            for &s in names {
                changed |= ui.selectable_value(value, s.into(), s).changed();
            }
        });
    changed
}
pub fn spark(ui: &mut Ui, data: &Value, title: &str, height: f32, zero: bool) {
    let points: Vec<_> = data
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| Some([v[0].as_f64()?, v[1].as_f64()?]))
        .collect();
    if points.len() < 2 {
        return;
    }
    let (a, b) = (points.first().unwrap()[0], points.last().unwrap()[0]);
    let min = points.iter().map(|q| q[1]).fold(0., f64::min);
    let max = points.iter().map(|q| q[1]).fold(0., f64::max);
    ui.horizontal(|ui| {
        ui.strong(title);
        ui.small(format!("{a:.2} – {b:.2}"));
    });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, 0., Color32::WHITE);
    let r = r.shrink(5.);
    let at = |x: f64, y: f64| {
        pos2(
            r.left() + r.width() * ((x - a) / (b - a).max(1e-16)) as f32,
            r.bottom() - r.height() * ((y - min) / (max - min).max(1e-16)) as f32,
        )
    };
    p.hline(
        r.x_range(),
        at(a, 0.).y,
        Stroke::new(0.7_f32, Color32::LIGHT_GRAY),
    );
    p.add(Shape::line(
        points.iter().map(|q| at(q[0], q[1])).collect(),
        Stroke::new(1.15_f32, if zero { color(1) } else { TEAL }),
    ));
}
impl Viewer {
    pub fn open_settings(&mut self, section: usize) {
        if !self.settings {
            self.studio.processing_targets = self.target_ids();
            self.studio.draft_edited = false;
            self.draft = self.doc.params.clone();
            self.limits = self.doc.hz;
            self.studio.filters = self.doc.lab.filters.clone();
            self.studio.math = Default::default();
            self.studio.inspect = Value::Null;
            self.studio.dirty = true;
        }
        self.studio.dirty |= self.studio.section != section;
        self.studio.section = section;
        self.settings = true;
    }
    pub fn inspect(&mut self) {
        if self.studio.pending || !self.studio.dirty || !self.settings {
            return;
        }
        let ids = self.target_ids();
        let mut sources: Vec<_> = ids
            .iter()
            .filter_map(|id| self.doc.lib.items.get(id))
            .collect();
        if let Some(focus) = self.doc.record(self.active_trace) {
            if let Some(i) = sources.iter().position(|r| std::ptr::eq(*r, focus)) {
                sources.swap(0, i);
            }
        }
        let mut files: Vec<_> = sources.iter().map(|r| &r.files[0]).collect();
        let mut keys = self.doc.keys.clone();
        let mut math = if self.studio.section == 2 {
            self.studio.math.clone()
        } else {
            Default::default()
        };
        if let Some(r) = sources.first() {
            keys = vec![r.key.clone()];
            if math.kind == "Original" {
                math = r.math.clone();
                files = r.files.iter().collect();
            } else if math.kind == "Average" {
                files = sources
                    .iter()
                    .filter(|s| s.key == r.key)
                    .map(|s| &s.files[0])
                    .collect();
            } else {
                files.truncate(1);
            }
        } else {
            files = self.doc.selected().map(|e| &e.path).collect();
        }

        if files.is_empty() {
            return;
        }
        self.studio.preview_id -= 1;
        let req = json!({"op":"inspect","files":files,"params":self.draft,"band":self.limits,
           "math":math,"extra":self.studio.filters,"keys":keys,
           "phase":self.doc.effective_phase(),"delay":self.doc.delay(),"pivot":self.doc.lab.pivot,"tab":self.doc.tab});
        self.studio.pending = self.engine.tx.send((self.studio.preview_id, req)).is_ok();
        self.studio.dirty = false;
    }
    pub fn filter_controls(&mut self, ui: &mut Ui) {
        let s = &mut self.studio.filters;
        ui.strong("Apodization");
        choose(
            ui,
            "window",
            &mut s.window,
            &["Off", "Exponential", "Gaussian", "Hann"],
        );
        match s.window.as_str() {
            "Exponential" | "Gaussian" => {
                ui.label("Line broadening");
                ui.add(
                    Slider::new(&mut s.lb, 0.0..=500.)
                        .clamping(SliderClamping::Edits)
                        .suffix(" mHz"),
                );
                ui.small("Windowing changes measured linewidths.");
            }
            "Hann" => {
                ui.small("Half-Hann taper, from one to zero.");
            }
            _ => {
                ui.small("Use the original FID without a taper.");
            }
        }
        ui.separator();
        ui.strong("Frequency baseline");
        choose(
            ui,
            "background",
            &mut s.background,
            &["Off", "Constant", "Linear", "Quadratic"],
        );
        if s.background != "Off" {
            ui.small("Robust complex polynomial in the processing band, before phase correction.");
            ui.checkbox(&mut s.exclude, "Protect peak interval");
            if s.exclude {
                ui.horizontal(|ui| {
                    for q in &mut s.protected {
                        ui.add(DragValue::new(q).speed(0.001).suffix(" Hz"));
                    }
                });
            }
        }
        ui.separator();
        ui.label("Processing band");
        ui.horizontal(|ui| {
            for q in &mut self.limits {
                ui.add(DragValue::new(q).speed(0.01).suffix(" Hz"));
            }
        });
    }
    pub fn math_controls(&mut self, ui: &mut Ui) {
        let s = &mut self.studio.math;
        ui.strong("Spectrum arithmetic");
        choose(
            ui,
            "operation",
            &mut s.kind,
            &["Original", "Reference", "Channels", "Projection", "Average"],
        );
        if s.kind == "Original" {
            ui.label("Show the selected raw channels with processing applied.");
            return;
        }
        if s.kind == "Average" {
            ui.label("Coherent mean of the selected FIDs for each key. X is the mean of the selected X values.");
        }
        if s.kind == "Reference" {
            ui.label("Each selected file + gain × reference");
            ComboBox::from_id_salt("reference")
                .selected_text(
                    s.reference
                        .as_deref()
                        .map(name)
                        .unwrap_or("Choose a file".into()),
                )
                .width(210.)
                .show_ui(ui, |ui| {
                    for e in &self.doc.list {
                        let Some(rec) = self.doc.lib.items.get(&e.path) else {
                            continue;
                        };
                        ui.selectable_value(
                            &mut s.reference,
                            Some(rec.files[0].clone()),
                            rec.label(),
                        )
                        .on_hover_text(rec.files[0].display().to_string());
                    }
                });
        }
        if matches!(s.kind.as_str(), "Channels" | "Projection") {
            for (id, key) in [("A", &mut s.a), ("B", &mut s.b)] {
                ui.horizontal(|ui| {
                    ui.label(id);
                    choose(
                        ui,
                        id,
                        key,
                        &self.common.iter().map(String::as_str).collect::<Vec<_>>(),
                    );
                });
            }
            if s.kind == "Projection" {
                ui.label("A cos θ + B sin θ");
                ui.add(Slider::new(&mut s.angle, -180.0..=180.).suffix("°"));
            } else {
                ui.label("A + gain × B");
            }
        }
        if matches!(s.kind.as_str(), "Reference" | "Channels") {
            ui.horizontal(|ui| {
                ui.label("Gain");
                ui.add(DragValue::new(&mut s.gain).speed(0.01));
            });
            ui.small("Use −1 to subtract and +1 to add.");
        }
        ui.separator();
        ui.small("Use synchronized, calibrated signals. Rates and lengths must match. Select Original to restore the source view.");
    }
    pub fn templates(&mut self, ctx: &Context) {
        let mut open = true;
        Window::new("Processing templates").open(&mut open).resizable(false).show(ctx,|ui|{
            ui.set_width(348.);
            ui.label("Save the current preparation, window, baseline, band, P0/P1 and integration settings. Files and arithmetic stay with the document.");
            ui.label(format!("{} – {} Hz   ·   P0 {}°   ·   P1 {} ms",self.doc.hz[0],self.doc.hz[1],self.doc.effective_phase(),self.doc.delay()));
            for (b,n) in self.session.masks.iter_mut().zip(["Signal preparation","Window and baseline","Frequency band","Phase and pivot","Integration settings"]){ui.checkbox(b,n);}
            ui.horizontal(|ui|{
                if ui.button("Save template").clicked(){
                    if let Some(p)=rfd::FileDialog::new().set_file_name("ZULF.processing.json").add_filter("JSON",&["json"]).save_file(){
                        self.status=if !p.extension().is_some_and(|v|v=="json"){"Choose a .json filename".into()}else{
                            std::fs::write(&p,serde_json::to_vec_pretty(&{let mut v=self.doc.template();v["include"]=json!(self.session.masks);v}).unwrap()).map(|_|format!("Saved {}",name(&p))).unwrap_or_else(|e|e.to_string())};
                    }
                }
                if ui.button("Load and apply").clicked(){
                    if let Some(p)=rfd::FileDialog::new().add_filter("JSON",&["json"]).pick_file(){
                        match std::fs::read(&p).map_err(|e|e.to_string()).and_then(|b|{self.doc.apply_template(&b)?;let v:Value=serde_json::from_slice(&b).unwrap();
                            if let Ok(mask)=serde_json::from_value::<[bool;5]>(v["include"].clone()){for (a,m) in self.session.masks.iter_mut().zip(mask){*a &=m;}} Ok::<(),String>(())}){
                            Ok(())=>{self.settings=false;self.reset();self.apply_parts(self.session.masks);self.studio.template_dialog=false;}
                            Err(e)=>self.status=e,
                        }
                    }
                }
            });
            ui.label(&self.status);
        });
        self.studio.template_dialog &= open;
    }
}
#[test]
fn template_roundtrip_preserves_active_files_and_arithmetic() {
    let mut d = Document::default();
    d.lab.delay = -12.;
    d.lab.filters.window = "Hann".into();
    d.lab.math.kind = "Average".into();
    let t = d.template();
    assert!(t.get("math").is_none());
    let mut dest = Document::default();
    dest.apply_template(&serde_json::to_vec(&t).unwrap())
        .unwrap();
    assert_eq!(dest.lab.delay, -12.);
    assert_eq!(dest.lab.filters.window, "Hann");
    assert_eq!(dest.lab.math.kind, "Original");
}

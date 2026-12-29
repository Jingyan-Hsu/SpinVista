#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod analysis;
mod charts;
mod drop_files;
use drop_files::{DropTarget, PendingImport};
mod engine;
mod formula;
mod icons;
mod lab;
mod library;
mod pages;
mod phase;
mod plots;
mod stack;
mod workspace;
use stack::{StackMode, StackView};
#[cfg(test)]
mod tests;
mod tools;
#[cfg(target_os = "macos")]
mod touch;
mod virtual_keys;
use eframe::egui::*;
use engine::{Engine, Params, Trace};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const TEAL: Color32 = Color32::from_rgb(18, 83, 164);
const NAVY: Color32 = Color32::from_rgb(28, 47, 74);
const COLORS: [Color32; 8] = [
    Color32::from_rgb(18, 96, 178),
    Color32::from_rgb(206, 84, 21),
    Color32::from_rgb(2, 133, 106),
    Color32::from_rgb(142, 74, 191),
    Color32::from_rgb(190, 44, 91),
    Color32::from_rgb(148, 106, 16),
    Color32::from_rgb(0, 138, 169),
    Color32::from_rgb(83, 83, 170),
];
fn color(i: usize) -> Color32 {
    COLORS[i % COLORS.len()]
}
type Range = [f64; 2];
fn name(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string()
}
fn voltage(p: &Path) -> Option<f64> {
    let s = p.file_stem()?.to_str()?.rsplit(['_', ' ']).next()?;
    let v: f64 = s.strip_suffix(['v', 'V'])?.parse().ok()?;
    v.is_finite().then_some(v)
}
fn files(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut list = Vec::new();
    for p in paths {
        for entry in walkdir::WalkDir::new(p).into_iter().flatten() {
            if entry.file_type().is_file()
                && entry
                    .path()
                    .extension()
                    .and_then(|v| v.to_str())
                    .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "h5" | "hdf5"))
            {
                let path = entry.into_path();
                list.push(std::path::absolute(&path).unwrap_or(path))
            }
        }
    }
    list.sort();
    list.dedup();
    list
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Entry {
    path: PathBuf,
    selected: bool,
    x: f64,
    #[serde(default)]
    thumbnail: Vec<[f32; 2]>,
}
#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
struct Guess {
    f0: f64,
    #[serde(rename = "I_0")]
    area: Option<f64>,
    #[serde(rename = "FWHM_mHz")]
    width: Option<f64>,
    p0: Option<f64>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Document {
    #[serde(default)]
    lib: library::Library,
    #[serde(default)]
    lab: lab::Lab,
    #[serde(default)]
    pages: Vec<pages::Page>,
    #[serde(default)]
    active: Option<usize>,
    list: Vec<Entry>,
    keys: Vec<String>,
    params: Params,
    phase: f64,
    #[serde(default)]
    phase_bypassed: bool,
    stack: bool,
    scale: f64,
    tab: String,
    hz: Range,
    axis: String,
    regions: BTreeMap<String, Range>,
    method: String,
    baseline: String,
    guesses: Vec<Guess>,
    legend: bool,
}
impl Default for Document {
    fn default() -> Self {
        Self {
            lib: Default::default(),
            pages: vec![],
            lab: lab::Lab::default(),
            active: None,
            list: vec![],
            keys: vec![],
            params: Params::default(),
            phase: 0.,
            phase_bypassed: false,
            stack: true,
            scale: 1.,
            tab: "fft_real".into(),
            hz: [0., 5.],
            axis: "File number".into(),
            regions: BTreeMap::new(),
            method: "signed".into(),
            baseline: "none".into(),
            guesses: vec![],
            legend: false,
        }
    }
}
impl Document {
    // Store paths below the project folder with portable separators so a
    // directory of experiments can travel with its project between systems.
    fn for_save(&self, parent: &Path) -> Self {
        let mut copy = self.clone();
        let legacy = copy.lib.items.is_empty();
        for path in copy
            .list
            .iter_mut()
            .map(|e| &mut e.path)
            .chain(copy.pages.iter_mut().flat_map(|p| &mut p.paths))
            .filter(|_| legacy)
            .chain(
                copy.lib
                    .items
                    .values_mut()
                    .flat_map(|r| r.files.iter_mut().chain(r.math.reference.iter_mut())),
            )
            .chain(copy.lab.math.reference.iter_mut())
        {
            if let Ok(rel) = path.strip_prefix(parent) {
                let parts: Vec<_> = rel.iter().map(|p| p.to_string_lossy()).collect();
                *path = PathBuf::from(parts.join("/"));
            }
        }
        copy
    }
    fn resolve(&mut self, parent: &Path) {
        let legacy = self.lib.items.is_empty();
        for path in self
            .list
            .iter_mut()
            .map(|e| &mut e.path)
            .chain(self.pages.iter_mut().flat_map(|p| &mut p.paths))
            .filter(|_| legacy)
            .chain(
                self.lib
                    .items
                    .values_mut()
                    .flat_map(|r| r.files.iter_mut().chain(r.math.reference.iter_mut())),
            )
            .chain(self.lab.math.reference.iter_mut())
        {
            if path.is_relative() {
                *path = parent.join(&*path);
            }
        }
    }
    fn selected(&self) -> impl Iterator<Item = &Entry> {
        self.list.iter().filter(|e| e.selected)
    }
    fn region(&self, key: &str) -> String {
        format!("{}/{}", self.tab, key)
    }
    fn get(&self, key: &str) -> Option<Range> {
        self.regions.get(&self.region(key)).copied()
    }
    fn set(&mut self, key: &str, r: Range) {
        self.regions.insert(self.region(key), r);
    }
}
#[derive(PartialEq, Clone, Copy, Serialize, Deserialize, Debug)]
enum Mode {
    View,
    Integral,
    Snr,
    Fit,
    Track,
}
struct Viewer {
    session: library::Session,
    studio: lab::Studio,
    phase_panel: bool,
    tab: &'static str,
    show_table: bool,
    process_tab: bool,
    results_open: bool,
    active_trace: usize,
    crosshair: bool,
    manual: Option<Range>,
    document_name: String,
    pages: pages::Navigation,
    doc: Document,
    engine: Engine,
    traces: Vec<Trace>,
    common: Vec<String>,
    rows: Vec<Value>,
    seq: u64,
    virtual_seq: u64,
    busy: bool,
    loaded: bool,
    status: String,
    mode: Mode,
    tool: String,
    panel: bool,
    navigator: bool,
    settings: bool,
    scope: Option<usize>,
    expanded: bool,
    cumulative: bool,
    freq: Option<Range>,
    time: Option<Range>,
    zoom: f64,
    pan: f64,
    history: Vec<(Option<Range>, f64, f64)>,
    forward: Vec<(Option<Range>, f64, f64)>,
    drag: Option<(Pos2, Range, f64)>,
    draft: Params,
    limits: Range,
    preview: bool,
    search: String,
    export_image: Option<PathBuf>,
    render_check: Option<PathBuf>,
    rendered_frames: usize,
}
impl Viewer {
    fn new(ctx: &Context, paths: Vec<PathBuf>) -> Self {
        let mut style = Style {
            visuals: Visuals::light(),
            ..Default::default()
        };
        style.visuals.panel_fill = Color32::from_rgb(245, 248, 252);
        style.visuals.selection.bg_fill = Color32::from_rgb(218, 233, 255);

        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(227, 235, 242);

        style.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, NAVY);
        style.spacing.item_spacing = vec2(7., 7.);
        style.spacing.button_padding = vec2(9., 6.);
        style.spacing.interact_size.y = 25.;
        style.visuals.widgets.inactive.corner_radius = 7.into();
        style.visuals.widgets.hovered.corner_radius = 7.into();
        style.visuals.widgets.active.corner_radius = 7.into();
        style.visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(221, 233, 250);
        style.visuals.widgets.noninteractive.bg_stroke =
            Stroke::new(1.0_f32, Color32::from_rgb(215, 225, 238));
        style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(230, 237, 247);
        style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, NAVY);
        style.visuals.selection.stroke = Stroke::new(1.0_f32, TEAL);
        ctx.set_theme(Theme::Light);
        ctx.all_styles_mut(|dst| *dst = style.clone());
        let mut this = Self {
            session: library::Session {
                masks: [true; 5],

                ..Default::default()
            },
            studio: Default::default(),
            phase_panel: false,
            tab: "Home",
            show_table: false,
            process_tab: false,
            results_open: true,
            active_trace: 0,
            crosshair: false,
            manual: None,
            document_name: "Document 1".into(),
            pages: Default::default(),
            doc: Document::default(),
            engine: Engine::new(ctx.clone()),
            traces: vec![],
            common: vec![],
            rows: vec![],
            seq: 0,
            virtual_seq: 1 << 62,
            busy: false,
            loaded: false,
            status: "Ready".into(),
            mode: Mode::View,
            tool: "Pointer".into(),
            panel: false,
            navigator: true,
            settings: false,
            scope: None,
            expanded: false,
            cumulative: false,
            freq: None,
            time: None,
            zoom: 1.,
            pan: 0.,
            history: vec![],
            forward: vec![],
            drag: None,
            draft: Params::default(),
            limits: [0., 5.],
            preview: false,
            search: String::new(),
            export_image: None,
            render_check: None,
            rendered_frames: 0,
        };
        if !paths.is_empty() {
            this.import(paths)
        }
        this
    }
    fn send(&mut self, req: Value) {
        self.seq += 1;
        self.busy = self.engine.tx.send((self.seq, req)).is_ok();
        self.status = if !self.busy {
            "Engine unavailable"
        } else if self.loaded {
            "Calculating…"
        } else {
            "Reading signals…"
        }
        .into();
    }
    fn reload(&mut self) {
        self.session.resume = None;
        self.studio.trend = Value::Null;
        self.studio.dirty = true;
        self.studio.edit_peak = None;
        self.scope = None;
        self.active_trace = 0;
        self.rows.clear();
        self.traces.clear();
        self.loaded = false;
        self.seq += 1;
        self.busy = false;
        let paths: Vec<_> = self.doc.selected().map(|e| &e.path).collect();
        if paths.is_empty() {
            self.status = "Select files to compare".into();
            return;
        }
        if !self.doc.lib.items.is_empty() {
            let records: Vec<_> = self
                .doc
                .selected()
                .filter_map(|e| self.doc.lib.items.get(&e.path))
                .collect();
            if records.len() != paths.len() {
                self.status = "Invalid spectrum reference".into();
                return;
            }
            self.send(json!({"op":"load","records":records}));
            return;
        }
        self.send(json!({"op":"load","files":paths,"keys":self.doc.keys,"params":self.doc.params,"extra":self.doc.lab.filters,"math":self.doc.lab.math,"band":self.doc.hz}));
    }
    fn poll(&mut self) {
        while let Ok((id, res)) = self.engine.rx.try_recv() {
            if self.session.virtual_editor.pending == Some(id) {
                let e = &mut self.session.virtual_editor;
                e.pending = None;
                e.result = match res {
                    Ok(r) => r.inspect,
                    Err(msg) => json!({"error":msg}),
                };
                continue;
            }
            if id == self.studio.preview_id {
                self.studio.pending = false;
                self.studio.inspect = match res {
                    Ok(r) => r.inspect,
                    Err(e) => json!({"error":e}),
                };
                continue;
            }
            if self.session.pending.as_ref().is_some_and(|p| p.seq == id) {
                let PendingImport {
                    title, map, target, ..
                } = self.session.pending.take().unwrap();
                self.busy = false;
                match res {
                    Ok(r) => self.finish_import(r.inspect, title, map, target),
                    Err(e) => self.status = e,
                }
                continue;
            }
            if self.session.fit_job.is_some_and(|p| p.0 == id) {
                let (_, g, c) = self.session.fit_job.take().unwrap();
                if let Some(curve) = self
                    .doc
                    .lib
                    .plots
                    .get_mut(g)
                    .and_then(|a| a.series.get_mut(c))
                {
                    match res {
                        Ok(r) => curve.fit = r.trend,
                        Err(e) => self.status = e,
                    }
                }
                continue;
            }
            if id != self.seq {
                continue;
            }
            self.busy = false;
            match res {
                Err(e) => self.status = e,
                Ok(r) if !r.traces.is_empty() => {
                    self.doc.keys = r.keys;
                    if self.doc.lib.items.is_empty() {
                        self.common = r.common;
                    } else {
                        self.doc.keys.sort();
                        self.doc.keys.dedup();
                        self.common = self
                            .doc
                            .lib
                            .items
                            .values()
                            .filter(|r| r.math.kind == "Original")
                            .map(|r| r.key.clone())
                            .collect();
                        self.common.sort();
                        self.common.dedup();
                    }
                    self.traces = r.traces;
                    self.loaded = true;
                    if self.stacked_page() {
                        let n = self.traces.len();
                        let v = &mut self.doc.pages[self.doc.active.unwrap()].view;
                        v.picked.retain(|i| *i < n);
                        v.hidden.retain(|i| *i < n);
                        if v.hidden.len() == n {
                            v.hidden.clear();
                        }
                        v.focus = v.focus.min(n - 1);
                        if v.hidden.contains(&v.focus) {
                            v.focus = (0..n).find(|i| !v.hidden.contains(i)).unwrap_or_default();
                        }
                        self.active_trace = v.focus;
                    }
                    if !self.doc.lib.items.is_empty() {
                        self.sync_focus();
                    }
                    self.refresh_thumbnails();
                    if let Some((seq, rows, trend, metric)) = self.session.resume.take() {
                        if seq == id {
                            self.rows = rows;
                            self.studio.trend = trend;
                            self.studio.metric = metric;
                            self.status = "Restored analysis".into();
                            continue;
                        }
                    }
                    if let Some(index) = self.session.recall.take() {
                        self.recover_plot(index);
                        continue;
                    }
                    if let Some(first) = self.pages.after_import.take() {
                        if self
                            .render_check
                            .as_ref()
                            .is_none_or(|p| self.phase_panel || p.ends_with("pages.png"))
                            && self.doc.selected().count() > 1
                        {
                            self.activate(first, false, false);
                            continue;
                        }
                    }
                    if std::mem::take(&mut self.session.pending_virtual) {
                        self.navigator = true;
                        self.doc.lib.group = 0;
                        self.open_virtual_keys();
                    }
                    if std::mem::take(&mut self.session.pending_demo) {
                        self.tracking_demo();
                        continue;
                    }
                    self.status = if self.traces.len() == 1 {
                        "1 spectrum loaded".into()
                    } else {
                        format!("{} traces loaded", self.traces.len())
                    };
                    self.measure(false);
                }
                Ok(r) if !r.trend.is_null() => {
                    self.studio.trend = r.trend;
                    self.status = "Series fit complete".into();
                }
                Ok(r) => {
                    self.rows = r.rows;
                    if std::mem::take(&mut self.session.auto_plot) && !self.rows.is_empty() {
                        self.save_graph(false);
                    }
                    self.status = if self.preview {
                        "Preview ready"
                    } else {
                        "Analysis complete"
                    }
                    .into();
                }
            }
        }
    }
    fn import(&mut self, paths: Vec<PathBuf>) {
        self.import_with_title(paths, None)
    }
    fn import_with_title(&mut self, paths: Vec<PathBuf>, title: Option<String>) {
        self.import_at(paths, title, None)
    }
    fn import_at(
        &mut self,
        paths: Vec<PathBuf>,
        title: Option<String>,
        target: Option<DropTarget>,
    ) {
        if paths.len() == 1 && paths[0].extension().is_some_and(|e| e == "json") {
            self.open_project(&paths[0]);
            return;
        }
        let paths = files(paths);
        if paths.is_empty() {
            self.status = "No .h5 or .hdf5 files found".into();
            return;
        }
        if self.session.pending.is_some() {
            self.status = "Wait for the current import to finish".into();
            return;
        }
        self.send(json!({"op":"catalog","files":paths,"virtual_keys":self.doc.import_rules(),"params":Params::default(),"band":[0.,5.]}));
        self.session.pending = Some(PendingImport {
            seq: self.seq,
            title,
            map: false,
            target,
        });
    }
    fn reset(&mut self) {
        self.freq = None;
        self.time = None;
        self.zoom = 1.;
        self.pan = 0.;
        self.history.clear();
        self.forward.clear();
        self.drag = None
    }
    fn current(&self) -> Option<Range> {
        if self.doc.tab == "time" {
            self.time
        } else {
            self.freq
        }
    }
    fn set_range(&mut self, r: Option<Range>) {
        if self.doc.tab == "time" {
            self.time = r
        } else {
            self.freq = r
        }
    }
    fn remember(&mut self) {
        self.forward.clear();
        self.history.push((self.current(), self.zoom, self.pan));
        if self.history.len() > 40 {
            self.history.remove(0);
        }
    }
    fn set_mode(&mut self, m: Mode) {
        self.session.auto_plot = false;
        self.studio.pick = false;
        self.studio.edit_peak = None;
        if self.mode != m {
            self.snapshot_result();
        }
        self.studio.line = 0;
        self.studio.metric = match m {
            Mode::Track => "f0",
            Mode::Fit => "I_0",
            Mode::Snr => "snr",
            _ => "integral",
        }
        .into();
        if m == Mode::Track {
            self.scope = None;
            self.doc.tab = "fft_amp".into();
        }
        self.mode = m;
        if m != Mode::View {
            self.tab = "Analyze";
        }
        self.panel = m != Mode::View;
        self.process_tab = false;
        self.expanded = false;
        if m == Mode::Fit || (m != Mode::View && self.doc.tab == "time") {
            self.doc.tab = "fft_real".into()
        }
        self.tool = match m {
            Mode::View => "Pointer",
            Mode::Integral => "Integral",
            Mode::Snr => "Signal",
            Mode::Fit => "Fit range",
            Mode::Track => "Track",
        }
        .into();
        self.measure(false)
    }
    fn tracking_demo(&mut self) {
        self.process_tab = false;
        self.freq = Some([1.35, 2.05]);
        self.doc.tab = "fft_amp".into();
        self.doc.set("track", [1.45, 1.95]);
        self.set_mode(Mode::Track);
        self.store_regions();
        self.measure(false);
        self.studio.metric = "gap".into();
    }
    fn open_files(&mut self) {
        if let Some(v) = rfd::FileDialog::new()
            .add_filter("ZULF data", &["h5", "hdf5", "json"])
            .pick_files()
        {
            self.import(v)
        }
    }
    fn save(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_file_name("experiment.zulf.json")
            .add_filter("Workspace", &["json"])
            .save_file()
        {
            if p.extension().is_none_or(|e| e != "json") {
                self.status = "Save projects with a .json extension".into();
                return;
            }
            self.snapshot_result();
            let mut saved = self.doc.for_save(p.parent().unwrap());
            saved.scale = if self.stacked_page() { self.zoom } else { 1. };
            self.status = match serde_json::to_vec_pretty(&saved)
                .map_err(|e| e.to_string())
                .and_then(|v| std::fs::write(&p, v).map_err(|e| e.to_string()))
            {
                Ok(_) => {
                    self.document_name = name(&p);
                    format!("Saved {} · references original data", name(&p))
                }
                Err(e) => e,
            };
        }
    }
    fn open_project(&mut self, p: &Path) {
        match std::fs::read(p)
            .map_err(|e| e.to_string())
            .and_then(|b| serde_json::from_slice::<Document>(&b).map_err(|e| e.to_string()))
        {
            Ok(mut d)
                if d.hz[0] < d.hz[1]
                    && (1..=256).contains(&d.params.ZF)
                    && d.params.window_size <= 1_000_000
                    && d.params.p0 == 0.
                    && d.scale > 0.
                    && ["time", "fft_amp", "fft_real"].contains(&d.tab.as_str()) =>
            {
                d.resolve(p.parent().unwrap());
                self.document_name = name(p);
                d.migrate();
                if d.lib
                    .items
                    .values()
                    .any(|r| r.files.is_empty() || r.band[0] >= r.band[1] || r.key.is_empty())
                    || d.pages.iter().any(|p| {
                        p.paths.is_empty()
                            || (!d.lib.items.is_empty()
                                && p.paths.iter().any(|id| !d.lib.items.contains_key(id)))
                    })
                {
                    self.status = "Invalid project spectrum references".into();
                    return;
                }
                if d.active.is_some_and(|i| i >= d.pages.len()) {
                    self.status = "Invalid project page".into();
                    return;
                }
                self.doc = d;
                self.session = library::Session {
                    masks: [true; 5],

                    ..Default::default()
                };
                self.mode = Mode::View;
                self.settings = false;
                self.studio = Default::default();
                self.pages = Default::default();
                if let Some(i) = self.doc.active.filter(|i| *i < self.doc.pages.len()) {
                    self.pages.marked.insert(i);
                    self.pages.scroll = Some(i);
                }
                self.reset();
                if let Some(p) = self.doc.active.and_then(|i| self.doc.pages.get(i)) {
                    self.zoom = p.view.intensity.unwrap_or(self.doc.scale).clamp(0.02, 1e6);
                }
                self.set_mode(Mode::View);
                self.reload();
                self.search.clear();
            }
            Ok(_) => self.status = "Invalid project settings".into(),
            Err(e) => self.status = e,
        }
    }
    fn sidebar(&mut self, ui: &mut Ui) {
        ui.spacing_mut().button_padding = vec2(4., 2.);
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Spectra").size(17.).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("×").on_hover_text("Close").clicked() {
                    self.navigator = false
                }
                let action = if self.pages.floating { "Dock" } else { "Float" };
                let float = ui.add_sized(vec2(22., 20.), Button::new(""));
                icons::draw(ui.painter(), float.rect.center(), 16., action);
                if float.on_hover_text(action).clicked() {
                    self.pages.floating = !self.pages.floating
                }
            });
        });
        ui.add_space(3.);
        ui.add(Label::new(RichText::new(&self.document_name).small().weak()).truncate())
            .on_hover_text(&self.document_name);
        ui.separator();
        self.show_pages(ui);
    }
    fn manage_files(&mut self, ui: &mut Ui) {
        {
            let mut change = false;
            ui.horizontal(|ui| {
                if ui.button("+ Virtual key").clicked() {
                    self.open_virtual_keys();
                }
                ui.label("File order");
                if ui.button("Reverse").clicked() {
                    self.doc.list.reverse();
                    change = true;
                }
            });
            ui.add(
                TextEdit::singleline(&mut self.search)
                    .hint_text("Filter filenames")
                    .desired_width(f32::INFINITY),
            );

            let mut shift = None;

            ScrollArea::vertical()
                .id_salt("files")
                .auto_shrink([false, false])
                .max_height((ui.available_height() - 47.).max(70.))
                .show(ui, |ui| {
                    for (i, e) in self.doc.list.iter().enumerate() {
                        let filename = self.doc.label(&e.path);
                        if !filename
                            .to_lowercase()
                            .contains(&self.search.to_lowercase())
                        {
                            continue;
                        }
                        ui.push_id(i, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(format!("{}.", i + 1));
                                let w = (ui.available_width() - 40.).max(60.);
                                ui.add_sized([w, 25.], Label::new(filename).truncate())
                                    .on_hover_text(e.path.display().to_string());
                                ui.menu_button("...", |ui| {
                                    for (action, dir) in
                                        [("Move up", -1), ("Move down", 1), ("Remove from list", 0)]
                                    {
                                        if ui.button(action).clicked() {
                                            shift = Some((i, dir));
                                            ui.close_menu()
                                        }
                                    }
                                });
                            });
                        });
                    }
                });
            if let Some((i, d)) = shift {
                let j = i as i32 + d;
                if d == 0 {
                    self.doc.list.remove(i);
                } else if j >= 0 && j < (self.doc.list.len() as i32) {
                    self.doc.list.swap(i, j as usize)
                }
                change = true
            }
            if change {
                self.sync_file_order();
                self.reload()
            }
        }
        if ui
            .button("Clear list")
            .on_hover_text("Remove references only. Original files stay on disk.")
            .clicked()
        {
            self.doc.lib = Default::default();
            self.session.graph = None;
            self.session.fit_job = None;
            self.doc.list.clear();
            self.doc.pages.clear();
            self.doc.active = None;
            self.pages = Default::default();
            self.common.clear();
            self.reload()
        }
    }
}
impl eframe::App for Viewer {
    #[cfg(target_os = "macos")]
    fn raw_input_hook(&mut self, _: &Context, input: &mut RawInput) {
        touch::drain(input);
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.poll();
        self.edit_history(ctx);
        if self.render_check.is_some() && self.loaded && !self.busy {
            if self.rendered_frames == 0 {
                let file = self
                    .render_check
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_owned();
                if file == "stacked-tab.png" {
                    self.tab = "Stacked";
                } else if file == "grouped.png" {
                    self.doc.lib.group = 1;
                } else if file == "focused.png" {
                    self.focus_trace(1, true, false);
                    self.focus_trace(4, true, false);
                    self.doc.phase = 90.;
                    self.write_phase();
                    self.phase_panel = true;
                } else if file == "tracking.png" || file == "trend.png" {
                    if self.mode != Mode::Track {
                        self.tracking_demo();
                    }
                } else if file == "process-icons.png" {
                    self.tab = "Process";
                    self.process_tab = true;
                    self.panel = true;
                } else if file == "analysis-icons.png" {
                    self.tab = "Analyze";
                    self.process_tab = false;
                    self.panel = true;
                } else if file == "convert-icons.png" {
                    self.set_matrix(true);
                    self.process_tab = false;
                } else if file == "processing.png" {
                    self.process_tab = true;
                    self.open_settings(1);
                    self.studio.filters.window = "Exponential".into();
                } else if matches!(
                    file.as_str(),
                    "virtual.png" | "virtual-result.png" | "rename.png" | "project-keys.png"
                ) {
                    self.navigator = true;
                    self.doc.lib.group = 0;
                    self.session.collapsed.insert("stack".into());
                    self.open_virtual_keys();
                    self.session.virtual_editor.name = "Difference".into();
                } else if file == "arithmetic.png" {
                    self.process_tab = true;
                    self.open_settings(2);
                    self.studio.math.kind = "Projection".into();
                    self.studio.math.angle = 45.;
                } else if file == "global.png" {
                    self.process_tab = false;
                    self.studio.global = true;
                    self.set_mode(Mode::Fit);
                    self.freq = Some([3., 3.8]);
                    self.doc.set("fit", [3., 3.8]);
                    self.doc.guesses = vec![Guess {
                        f0: 3.38,
                        width: Some(50.),
                        ..Default::default()
                    }];
                    self.store_regions();
                    self.measure(true);
                } else if self.phase_panel {
                    self.process_tab = true;
                } else if file == "view.png" {
                    self.panel = true;
                } else if matches!(file.as_str(), "file.png" | "pages.png") {
                    self.navigator = true;
                } else if matches!(
                    file.as_str(),
                    "stack.png"
                        | "matrix.png"
                        | "overlay.png"
                        | "onephase.png"
                        | "oneprocess.png"
                        | "intensity.png"
                        | "properties.png"
                        | "adjust.png"
                        | "clipped.png"
                ) {
                    self.set_matrix(true);
                    if file != "matrix.png" {
                        self.set_matrix(false);
                    }
                    if file == "onephase.png" || file == "oneprocess.png" {
                        self.select_one(2);
                        if file == "onephase.png" {
                            self.toggle_phase();
                        } else {
                            self.open_settings(0);
                        }
                    }
                    if file == "intensity.png" {
                        self.zoom = 2.5;
                    }
                    if file == "properties.png" || file == "clipped.png" {
                        self.pages.options = file == "properties.png";
                        self.doc.pages[self.doc.active.unwrap()].view.style.clip = true;
                        self.zoom = 3.;
                    }
                    if file == "adjust.png" {
                        self.pages.adjust = true;
                        let k = self.doc.gain_key(2);
                        self.focus_trace(2, false, false);
                        let style = &mut self.doc.pages[self.doc.active.unwrap()].view.style;
                        style.normalize = true;
                        style.gains.insert(k, 1.75);
                    }
                    if file == "overlay.png" {
                        self.compare(false);
                    }
                } else {
                    self.compare(true);
                    self.process_tab = false;
                    self.doc.set("integral", [1., 2.]);
                    self.set_mode(Mode::Integral);
                    self.store_regions();
                    self.measure(false);
                }
            } else if self.rendered_frames == 10
                && self
                    .render_check
                    .as_ref()
                    .is_some_and(|p| p.ends_with("graphs.png"))
            {
                self.save_graph(false);
            } else if self.rendered_frames == 10
                && self
                    .render_check
                    .as_ref()
                    .is_some_and(|p| p.ends_with("pinned.png"))
            {
                self.save_graph(false);
                self.session.graph = None;
                self.doc.pages[self.doc.active.unwrap()].pins.push(0);
                self.set_mode(Mode::View);
            } else if self.rendered_frames == 15
                && self
                    .render_check
                    .as_ref()
                    .is_some_and(|p| p.ends_with("trend.png"))
            {
                self.fit_trend();
                self.expanded = true;
            } else if self.rendered_frames == 15
                && self.render_check.as_ref().is_some_and(|p| {
                    p.ends_with("virtual-result.png")
                        || p.ends_with("rename.png")
                        || p.ends_with("project-keys.png")
                })
                && self.session.virtual_editor.pending.is_none()
            {
                self.create_virtual_keys();
                if self
                    .render_check
                    .as_ref()
                    .is_some_and(|p| p.ends_with("rename.png"))
                {
                    self.begin_rename("Difference");
                } else if self
                    .render_check
                    .as_ref()
                    .is_some_and(|p| p.ends_with("project-keys.png"))
                {
                    self.open_virtual_keys();
                }
            } else if self.rendered_frames == 30 && self.settings && self.studio.pending {
                ctx.request_repaint();
            } else if self.rendered_frames == 30 {
                if self
                    .render_check
                    .as_ref()
                    .is_some_and(|p| p.ends_with("only.png"))
                {
                    self.session.capture = self.session.sheet.map(|r| {
                        Rect::from_min_max(
                            r.min * ctx.pixels_per_point(),
                            r.max * ctx.pixels_per_point(),
                        )
                    });
                }
                self.export_image = self.render_check.clone();
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
            if self.session.virtual_editor.pending.is_none()
                && (self.rendered_frames != 30 || !self.settings || !self.studio.pending)
            {
                self.rendered_frames += 1;
            }
            ctx.request_repaint();
        }
        if self.export_image.is_some() {
            let buffer = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let Event::Screenshot { image, .. } = e {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            });
            if let Some(buffer) = buffer {
                let path = self.export_image.take().unwrap();
                let size = vec2(buffer.width() as f32, buffer.height() as f32);
                let full = Rect::from_min_size(Pos2::ZERO, size);
                let r = self
                    .session
                    .capture
                    .take()
                    .map(|r| r.intersect(full))
                    .filter(|r| r.is_positive())
                    .unwrap_or(full);
                let (l, t, w, h) = (
                    r.left() as usize,
                    r.top() as usize,
                    r.width() as usize,
                    r.height() as usize,
                );
                let pixels: Vec<_> = buffer
                    .pixels
                    .chunks_exact(buffer.width())
                    .skip(t)
                    .take(h)
                    .flat_map(|line| line.iter().skip(l).take(w))
                    .flat_map(|c| c.to_array())
                    .collect();
                self.status = match image::save_buffer(
                    &path,
                    &pixels,
                    w as u32,
                    h as u32,
                    image::ColorType::Rgba8,
                ) {
                    Ok(()) => format!("Saved {}", name(&path)),
                    Err(e) => e.to_string(),
                };
                if self.render_check.is_some() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
        self.session.drop_zone = None;
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
            self.open_files()
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            self.save()
        }
        if !self.settings
            && !self.session.virtual_editor.open
            && !ctx.wants_keyboard_input()
            && !ctx.memory(|m| m.any_popup_open())
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::P))
        {
            self.toggle_phase()
        }
        if !self.settings
            && !self.session.virtual_editor.open
            && !ctx.wants_keyboard_input()
            && !ctx.memory(|m| m.any_popup_open())
        {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::I)) && !self.matrix() {
                self.set_mode(Mode::Integral);
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::P)) {
                self.toggle_phase();
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::ArrowLeft)) {
                self.change_zoom(true);
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::ArrowRight)) {
                self.change_zoom(false);
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Z)) {
                self.tool = match self.tool.as_str() {
                    "Zoom" => "Vertical zoom",
                    "Vertical zoom" => "Box zoom",
                    _ => "Zoom",
                }
                .into();
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::C)) {
                self.tool = "Cursor".into();
                self.crosshair = true;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.pointer_tool();
            }
            if ctx.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Plus)
                    || i.consume_key(Modifiers::NONE, Key::Equals)
            }) {
                self.zoom = (self.zoom * 1.5).min(1e6)
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Minus)) {
                self.zoom = (self.zoom / 1.5).max(0.02)
            }
        }
        self.stack_shortcuts(ctx);
        TopBottomPanel::top("header")
            .frame(Frame::new().fill(Color32::from_rgb(248, 250, 253)))
            .show(ctx, |ui| self.header(ui));
        if self.phase_panel
            && self.doc.tab == "fft_real"
            && !self.expanded
            && self.session.capture.is_none()
        {
            self.phase_window(ctx);
        } else {
            self.studio.pick = false;
        }
        TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.small(format!(
                    "Page {} / {}    |    Target {}    |    Traces {}   ·   {:.2}×",
                    self.doc.active.map_or(0, |i| i + 1),
                    self.doc.pages.len(),
                    self.target_ids().len(),
                    self.traces.len(),
                    self.zoom
                ));
                ui.separator();
                if self.doc.tab == "fft_real" {
                    if ui
                        .small_button(format!("P0  {}°", self.doc.effective_phase()))
                        .on_hover_text("Show or hide phase adjustment (P)")
                        .clicked()
                    {
                        self.toggle_phase();
                    }
                    ui.separator();
                }
                ui.small(self.hint());
                ui.separator();
                if self.busy {
                    ui.spinner();
                }
                ui.add(Label::new(&self.status).truncate())
                    .on_hover_text(&self.status);
            });
        });
        if self.navigator && self.pages.floating {
            Window::new("Spectra")
                .default_width(235.)
                .default_height(590.)
                .min_width(220.)
                .show(ctx, |ui| self.sidebar(ui));
        } else if self.navigator {
            SidePanel::left("navigator")
                .default_width(226.)
                .width_range(220.0..=(ctx.screen_rect().width() - 690.).clamp(220., 400.))
                .show(ctx, |ui| self.sidebar(ui));
        }
        self.right_tools(ctx);
        self.manual_zoom(ctx);
        if self.panel {
            SidePanel::right("analysis")
                .default_width(324.)
                .width_range(268.0..=(ctx.available_rect().width() - 333.).clamp(268., 620.))
                .show(ctx, |ui| {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.inspector(ui));
                });
        }
        if self.show_table && !self.rows.is_empty() && self.mode != Mode::View && !self.expanded {
            self.results_panel(ctx);
        }
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(230, 235, 243))
                    .inner_margin(10),
            )
            .show(ctx, |ui| self.sheet(ui));
        self.stack_dialogs(ctx);
        if self.session.capture.is_none() || self.session.graph.is_some() {
            self.plot_window(ctx);
        }
        if self.pages.manage_files {
            let mut open = true;
            Window::new("Manage files")
                .default_width(345.)
                .default_height(440.)
                .open(&mut open)
                .show(ctx, |ui| self.manage_files(ui));
            self.pages.manage_files = open && !self.session.virtual_editor.open;
        }
        if self.studio.template_dialog {
            self.templates(ctx);
        }
        if self.session.virtual_editor.open {
            self.virtual_dialog(ctx);
        }
        if self.settings {
            self.process_dialog(ctx)
        }
        if let Some(p) = self.doc.active.and_then(|i| self.doc.pages.get_mut(i)) {
            p.view.intensity = Some(self.zoom);
        }
        self.handle_file_drop(ctx);
        self.finish_history();
    }
}
fn main() -> eframe::Result {
    let mut paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if paths
        .first()
        .is_some_and(|p| p.as_os_str() == "--self-test")
    {
        paths.remove(0);
        if let Err(e) = engine::self_test(paths) {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return Ok(());
    }
    if paths.is_empty() && engine::resources().join("Examples").is_dir() {
        paths.push(engine::resources().join("Examples"))
    }
    let render_check = if paths.len() > 2
        && paths[0] == Path::new("--render-check")
        && paths[1].extension().is_some_and(|s| s == "png")
    {
        paths.remove(0);
        Some(paths.remove(0))
    } else {
        None
    };
    let virtual_keys = paths
        .first()
        .is_some_and(|p| p == Path::new("--virtual-keys"));
    if virtual_keys {
        paths.remove(0);
    }
    let phase_panel = paths.first().is_some_and(|p| p == Path::new("--phase"));
    if phase_panel {
        paths.remove(0);
    }
    let demo = paths
        .first()
        .is_some_and(|p| p == Path::new("--track-demo"));
    let series = demo
        || paths
            .first()
            .is_some_and(|p| p == Path::new("--series") || p == Path::new("--matrix"));
    let map = series && paths[0] == Path::new("--matrix");
    if series {
        paths.remove(0);
    }
    // AppKit displays the running Dock image directly, without Finder's mask.
    #[cfg(target_os = "macos")]
    let icon = include_bytes!("../icons/SpinVista.png");
    #[cfg(not(target_os = "macos"))]
    let icon = include_bytes!("../icons/SpinVista256.png");
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_icon(eframe::icon_data::from_png_bytes(icon).unwrap())
            .with_inner_size(
                if render_check
                    .as_ref()
                    .is_some_and(|p| p.ends_with("compact.png"))
                {
                    [920., 600.]
                } else {
                    [1320., 820.]
                },
            )
            .with_min_inner_size([920., 600.]),
        ..Default::default()
    };
    eframe::run_native(
        "SpinVista",
        options,
        Box::new(move |cc| {
            #[cfg(target_os = "macos")]
            touch::install(cc);
            let mut app = if series && !paths.is_empty() {
                let mut app = Viewer::new(&cc.egui_ctx, vec![]);
                let title = name(&paths[0]);
                app.import_with_title(paths, Some(title));
                app.set_matrix(map);
                app
            } else {
                Viewer::new(&cc.egui_ctx, paths)
            };
            app.render_check = render_check;
            app.session.pending_virtual = virtual_keys;
            if demo {
                app.session.pending_demo = true;
            }
            if phase_panel {
                app.toggle_phase();
                app.process_tab = true;
            }
            Ok(Box::new(app))
        }),
    )
}

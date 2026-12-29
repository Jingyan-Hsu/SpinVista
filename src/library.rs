use super::*;
use std::collections::BTreeSet;

// New documents use stable local identifiers for Entry.path and Page.paths.
// Only Spectrum.files contains acquisition paths. The old path-only layout
// is still readable so old documents can be migrated without changing files.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Spectrum {
    pub files: Vec<PathBuf>,
    pub key: String,
    pub params: Params,
    pub extra: lab::Filters,
    pub math: lab::Arithmetic,
    pub band: Range,
    pub phase: f64,
    pub delay: f64,
    pub pivot: f64,
    pub bypass: bool,
    pub shift: f64,
    pub factor: f64,
    #[serde(default)]
    pub gain: Option<f64>,
    pub ink: Option<[u8; 3]>,
    pub regions: BTreeMap<String, Range>,
    pub guesses: Vec<Guess>,
    pub override_fit: bool,
    pub method: String,
    pub baseline: String,
    pub intervals: BTreeMap<String, Vec<Range>>,
}
impl Spectrum {
    pub fn from_doc(d: &Document, files: Vec<PathBuf>, key: String) -> Self {
        Self {
            files,
            key,
            params: d.params.clone(),
            extra: d.lab.filters.clone(),
            math: d.lab.math.clone(),
            band: d.hz,
            phase: d.phase,
            delay: d.lab.delay,
            pivot: d.lab.pivot,
            bypass: d.phase_bypassed,
            shift: 0.,
            factor: 1.,
            gain: None,
            ink: None,
            regions: d.regions.clone(),
            guesses: d.guesses.clone(),
            override_fit: false,
            method: d.method.clone(),
            baseline: d.baseline.clone(),
            intervals: Default::default(),
        }
    }
    pub fn rotation(&self) -> (f64, f64, f64) {
        if self.bypass {
            (0., 0., self.pivot)
        } else {
            (self.phase, self.delay, self.pivot)
        }
    }
    pub fn group_key(&self) -> String {
        if self.math.kind == "Virtual" {
            format!("fx  {}", self.key)
        } else {
            self.key.clone()
        }
    }
    pub fn label(&self) -> String {
        let file = name(&self.files[0]);
        if self.math.kind == "Virtual" {
            format!("fx  {}  ·  {}  ·  {}", self.key, file, self.math.formula)
        } else if self.math.kind == "Original" {
            format!("{}  ·  {}", self.key, file)
        } else {
            format!("{}  ·  {}  ·  {}", self.math.kind, self.key, file)
        }
    }
}
#[derive(Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Library {
    pub items: BTreeMap<PathBuf, Spectrum>,
    pub next: usize,
    pub group: usize,
    pub virtual_keys: BTreeMap<String, String>,
    pub paused_keys: BTreeSet<String>,
    pub selections: BTreeMap<String, Vec<PathBuf>>,
    pub plots: Vec<crate::plots::Analysis>,
}
pub struct Revision {
    doc: Document,
    rows: Vec<Value>,
    trend: Value,
    metric: String,
    mode: Mode,
    global: bool,
    scope: Option<usize>,
}
#[derive(Default)]
pub struct Session {
    pub pending: Option<PendingImport>,
    pub drop_zone: Option<(Rect, LayerId)>,
    pub collapsed: BTreeSet<String>,
    pub selection_name: String,
    pub pending_demo: bool,
    pub virtual_editor: virtual_keys::Editor,
    pub pending_virtual: bool,
    pub import_skipped: Vec<String>,
    pub recall: Option<usize>,
    pub resume: Option<(u64, Vec<Value>, Value, String)>,
    pub commit: bool,
    pub undo: Vec<Revision>,
    pub redo: Vec<Revision>,
    pub checkpoint: Option<Revision>,
    pub masks: [bool; 5],
    pub cross: Option<(f64, f64)>,
    pub cursor: String,
    pub handle: Option<(String, usize)>,
    pub manual_gain: f64,
    pub graph: Option<usize>,
    pub curve: usize,
    pub fit_job: Option<(u64, usize, usize)>,
    pub capture: Option<Rect>,
    pub sheet: Option<Rect>,
    pub chart: Option<Rect>,

    pub graph_title: String,
    pub auto_plot: bool,
}
impl Document {
    pub fn record(&self, i: usize) -> Option<&Spectrum> {
        self.lib.items.get(&self.selected().nth(i)?.path)
    }
    pub fn record_mut(&mut self, i: usize) -> Option<&mut Spectrum> {
        let id = &self.list.iter().filter(|e| e.selected).nth(i)?.path;
        self.lib.items.get_mut(id)
    }
    pub fn label(&self, id: &Path) -> String {
        self.lib
            .items
            .get(id)
            .map(Spectrum::label)
            .unwrap_or_else(|| name(id))
    }
    pub fn rotation(&self, i: usize) -> (f64, f64, f64) {
        self.record(i).map(Spectrum::rotation).unwrap_or((
            self.effective_phase(),
            self.delay(),
            self.lab.pivot,
        ))
    }
    pub fn ink(&self, i: usize) -> Color32 {
        self.record(i)
            .and_then(|r| r.ink)
            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
            .unwrap_or_else(|| color(i))
    }
    pub fn channel(&self, i: usize) -> usize {
        self.record(i)
            .and_then(|r| self.keys.iter().position(|k| k == &r.key))
            .unwrap_or(i % self.nkeys())
    }
    pub fn add_record(&mut self, r: Spectrum, x: f64, thumb: Vec<[f32; 2]>) -> PathBuf {
        self.lib.next += 1;
        let id = PathBuf::from(format!("s{:08}", self.lib.next));
        self.lib.items.insert(id.clone(), r);
        self.list.push(Entry {
            path: id.clone(),
            selected: false,
            x,
            thumbnail: thumb,
        });
        id
    }
    pub fn migrate(&mut self) {
        if !self.lib.items.is_empty() || self.list.is_empty() || self.keys.is_empty() {
            return;
        }
        let mut map = BTreeMap::new();
        let old = std::mem::take(&mut self.list);
        let mut keys = self.keys.clone();
        if self.projection() {
            keys.truncate(1);
        }
        for e in old {
            let ids: Vec<_> = keys
                .iter()
                .map(|k| {
                    let r = Spectrum::from_doc(self, vec![e.path.clone()], k.clone());
                    let id = self.add_record(r, e.x, e.thumbnail.clone());
                    self.list.last_mut().unwrap().selected = e.selected;
                    id
                })
                .collect();
            map.insert(e.path, ids);
        }
        for page in &mut self.pages {
            page.paths = page
                .paths
                .iter()
                .flat_map(|p| map.get(p).into_iter().flatten().cloned())
                .collect();
            if page.paths.len() == 1 {
                page.title = Some(self.lib.items[&page.paths[0]].label())
            }
        }
        let singles: Vec<_> = self.list.iter().map(|e| e.path.clone()).collect();
        for id in singles {
            self.ensure_single(id);
        }
    }
    pub fn ensure_single(&mut self, id: PathBuf) -> usize {
        if let Some(i) = self
            .pages
            .iter()
            .position(|p| p.paths.as_slice() == std::slice::from_ref(&id))
        {
            return i;
        }
        let title = Some(self.label(&id));
        self.pages.push(pages::Page {
            pins: vec![],
            paths: vec![id],
            stack: true,
            matrix: false,
            view: Default::default(),
            title,
        });
        self.pages.len() - 1
    }
    pub fn restore_controls(&mut self, i: usize) {
        if let Some(r) = self.record(i).cloned() {
            self.params = r.params;
            self.lab.filters = r.extra;
            self.hz = r.band;
            self.phase = r.phase;
            self.phase_bypassed = r.bypass;
            self.lab.delay = r.delay;
            self.lab.pivot = r.pivot;
            self.method = r.method;
            self.baseline = r.baseline;
            self.regions = r.regions;
            self.guesses = r.guesses;
        }
    }
}
impl Viewer {
    pub fn finish_import(
        &mut self,
        data: Value,
        title: Option<String>,
        map: bool,
        target: Option<DropTarget>,
    ) {
        let Some(rows) = data["catalog"].as_array() else {
            self.status = "Invalid file catalog".into();
            return;
        };
        self.checkpoint();
        self.session.import_skipped =
            serde_json::from_value(data["skipped"].clone()).unwrap_or_default();
        let mut all = Vec::new();
        let mut groups = BTreeMap::<String, Vec<PathBuf>>::new();
        let mut files: Vec<PathBuf> = Vec::new();
        for r in self.doc.lib.items.values() {
            if !files.contains(&r.files[0]) {
                files.push(r.files[0].clone());
            }
        }
        let volts = rows
            .iter()
            .all(|e| voltage(Path::new(e["path"].as_str().unwrap_or(""))).is_some());
        if self.doc.list.is_empty() {
            self.doc.axis = if volts { "Voltage (V)" } else { "File number" }.into();
        }
        if !volts && self.doc.axis == "Voltage (V)" {
            self.doc.axis = "File number".into();
            for e in &mut self.doc.list {
                if let Some(r) = self.doc.lib.items.get(&e.path) {
                    e.x = (1 + files.iter().position(|p| p == &r.files[0]).unwrap_or(0)) as f64;
                }
            }
        }
        for row in rows {
            let path = PathBuf::from(row["path"].as_str().unwrap());
            let key = row["key"].as_str().unwrap().to_string();
            let formula = row["formula"].as_str();
            let kind = if formula.is_some() {
                "Virtual"
            } else {
                "Original"
            };
            if formula.is_some()
                && self.doc.lib.virtual_keys.get(&key).map(String::as_str) != formula
            {
                continue;
            }
            if !files.contains(&path) {
                files.push(path.clone())
            }
            let x = if self.doc.axis == "Voltage (V)" {
                voltage(&path).unwrap_or(0.)
            } else {
                (files.iter().position(|p| p == &path).unwrap() + 1) as f64
            };
            let found =
                self.doc
                    .list
                    .iter()
                    .find(|e| {
                        self.doc.lib.items.get(&e.path).is_some_and(|r| {
                            r.files[0] == path && r.key == key && r.math.kind == kind
                        })
                    })
                    .map(|e| e.path.clone());
            let id = found.unwrap_or_else(|| {
                let mut r = Spectrum::from_doc(&Document::default(), vec![path], key.clone());
                if let Some(expr) = formula {
                    r.math.kind = kind.into();
                    r.math.formula = expr.to_owned();
                }
                self.doc.add_record(
                    r,
                    x,
                    serde_json::from_value(row["thumbnail"].clone()).unwrap_or_default(),
                )
            });
            all.push(self.doc.ensure_single(id.clone()));
            groups
                .entry(self.doc.lib.items[&id].group_key())
                .or_default()
                .push(id);
        }
        if all.is_empty() {
            return;
        }
        if let Some(target) = target {
            if self.stack_import(target, &groups) {
                return;
            }
        }
        let mut active = all[0];
        if let Some(t) = title {
            self.doc.lib.group = 1;
            let mut first = None;
            let mut groups: Vec<_> = groups.into_iter().collect();
            groups.sort_by_key(|(_, ids)| self.doc.lib.items[&ids[0]].math.kind == "Virtual");
            for (key, ids) in groups {
                if ids.len() < 2 {
                    continue;
                }
                self.add_series(&ids, format!("{key}  ·  {t}"));
                let i = self.doc.active.unwrap();
                self.doc.pages[i].matrix = map;
                self.doc.pages[i].view.mode = None;
                first.get_or_insert(i);
                self.session.collapsed.insert(format!("Key {key}"));
            }
            if let Some(i) = first {
                active = i
            }
        }
        self.navigator = true;
        self.reset();
        self.search.clear();
        self.pages.after_import = None;
        self.activate(active, false, false);
        if !self.busy {
            self.reload();
        }
    }
    pub fn target_ids(&self) -> Vec<PathBuf> {
        let marked = self.pages.marked.len() > 1;
        let view = self.stack_view();
        let mut ids = Vec::new();
        if marked {
            for &i in &self.pages.marked {
                if let Some(page) = self.doc.pages.get(i) {
                    for id in &page.paths {
                        if !ids.contains(id) {
                            ids.push(id.clone())
                        }
                    }
                }
            }
        } else {
            for (i, e) in self.doc.selected().enumerate() {
                if !view.hidden.contains(&i) && (view.picked.is_empty() || view.picked.contains(&i))
                {
                    ids.push(e.path.clone())
                }
            }
        }
        ids
    }
    pub fn subset(&self) -> Vec<usize> {
        if let Some(i) = self.scope {
            return vec![i];
        }
        let view = self.stack_view();
        if view.picked.is_empty() && !view.hidden.is_empty() {
            return (0..self.traces.len())
                .filter(|i| !view.hidden.contains(i))
                .collect();
        }
        view.picked
            .into_iter()
            .filter(|i| !view.hidden.contains(i))
            .collect()
    }
    pub fn targeted(&self) -> usize {
        self.subset().first().copied().unwrap_or(self.active_trace)
    }
    pub fn sync_focus(&mut self) {
        let i = self.targeted();
        self.doc.restore_controls(i);
        if self.mode == Mode::Fit
            && self.scope.is_none()
            && self.doc.record(i).is_some_and(|r| r.override_fit)
        {
            let rec = self
                .doc
                .selected()
                .filter_map(|e| self.doc.lib.items.get(&e.path))
                .find(|r| !r.override_fit)
                .cloned();
            if let Some(r) = rec {
                self.doc.guesses = r.guesses;
                if let Some(&v) = r.regions.get(&self.doc.region("fit")) {
                    self.doc.set("fit", v);
                }
            }
        }
        self.studio.dirty = true;
    }
    pub fn write_phase(&mut self) {
        for id in self.target_ids() {
            if let Some(r) = self.doc.lib.items.get_mut(&id) {
                r.phase = self.doc.phase;
                r.delay = self.doc.lab.delay;
                r.pivot = self.doc.lab.pivot;
                r.bypass = self.doc.phase_bypassed;
            }
        }
    }
    pub fn apply_parts(&mut self, mask: [bool; 5]) {
        for id in self.target_ids() {
            if let Some(r) = self.doc.lib.items.get_mut(&id) {
                if mask[0] {
                    r.params = self.doc.params.clone();
                }
                if mask[1] {
                    r.extra = self.doc.lab.filters.clone();
                }
                if mask[2] {
                    r.band = self.doc.hz;
                }
                if mask[3] {
                    r.phase = self.doc.phase;
                    r.bypass = self.doc.phase_bypassed;
                    r.delay = self.doc.lab.delay;
                    r.pivot = self.doc.lab.pivot;
                }
                if mask[4] {
                    r.method = self.doc.method.clone();
                    r.baseline = self.doc.baseline.clone();
                }
            }
        }
        self.reload();
    }
    pub fn store_regions(&mut self) {
        let keys: Vec<_> = ["integral", "signal", "noise", "fit", "track"]
            .into_iter()
            .filter(|k| self.valid_region(k))
            .map(|k| self.doc.region(k))
            .collect();
        let subset = self.subset();
        let ids: Vec<_> = self
            .doc
            .selected()
            .enumerate()
            .filter(|(i, _)| subset.is_empty() || subset.contains(i))
            .map(|(_, e)| e.path.clone())
            .collect();
        for id in ids {
            if let Some(r) = self.doc.lib.items.get_mut(&id) {
                if self.mode == Mode::Fit {
                    if self.scope.is_none() && r.override_fit && !self.studio.global {
                        continue;
                    }
                    r.override_fit = self.scope.is_some();
                    r.guesses = self.doc.guesses.clone();
                }
                if self.mode == Mode::Integral {
                    r.method = self.doc.method.clone();
                    r.baseline = self.doc.baseline.clone();
                }
                for k in &keys {
                    if let Some(b) = self.doc.regions.get(k) {
                        r.regions.insert(k.clone(), *b);
                    } else {
                        r.regions.remove(k);
                    }
                }
            }
        }
    }
    pub fn profiles(&self) -> Vec<Value> {
        self.doc
            .selected()
            .enumerate()
            .map(|(i, _)| {
                let (phase, delay, pivot) = self.doc.rotation(i);
                let mut p = json!({"phase":phase,"delay":delay,"pivot":pivot});
                if let Some(r) = self.doc.record(i) {
                    let mut regions = BTreeMap::new();
                    for k in ["integral", "signal", "noise", "track", "fit"] {
                        if self.valid_region(k) {
                            if let Some(b) = r.regions.get(&self.doc.region(k)) {
                                regions.insert(k, *b);
                            }
                        }
                    }
                    p["regions"] = json!(regions);
                    p["guesses"] = json!(r.guesses);
                    p["method"] = json!(r.method);
                    p["baseline"] = json!(r.baseline);
                    if self.mode == Mode::Integral {
                        p["intervals"] = json!(r.intervals.get(&self.doc.tab));
                    }
                }
                p
            })
            .collect()
    }
    pub fn arithmetic(&mut self) {
        let op = self.studio.math.clone();
        if op.kind == "Original" {
            self.status = "Choose an arithmetic operation first.".into();
            return;
        }
        let mut outputs: Vec<(Spectrum, f64, usize)> = vec![];
        for id in self.target_ids() {
            let Some(r) = self.doc.lib.items.get(&id) else {
                continue;
            };
            let x = self.doc.list.iter().find(|e| e.path == id).unwrap().x;
            let mut out = r.clone();
            out.math = op.clone();
            out.files.truncate(1);
            out.extra = self.studio.filters.clone();
            out.params = self.draft.clone();
            out.band = self.limits;
            out.regions.clear();
            out.intervals.clear();
            out.guesses.clear();
            out.override_fit = false;
            out.factor = 1.;
            out.shift = 0.;
            if matches!(op.kind.as_str(), "Projection" | "Channels") {
                if outputs.iter().any(|(s, _, _)| s.files == out.files) {
                    continue;
                }
                out.key = format!("{}/{}", op.a, op.b);
            }
            if op.kind == "Average" {
                if let Some((s, sum, n)) = outputs.iter_mut().find(|(s, _, _)| s.key == out.key) {
                    s.files.push(out.files[0].clone());
                    *sum += x;
                    *n += 1;
                    continue;
                }
            }
            outputs.push((out, x, 1));
        }
        if outputs.is_empty() {
            return;
        }
        let mut ids = vec![];
        for (r, x, n) in outputs {
            let id = self.doc.add_record(r, x / n as f64, vec![]);
            self.doc.ensure_single(id.clone());
            ids.push(id);
        }
        if ids.is_empty() {
            return;
        }
        let i = if ids.len() == 1 {
            self.doc.ensure_single(ids[0].clone())
        } else {
            self.add_series(&ids, format!("{} · {} results", op.kind, ids.len()));
            self.doc.active.unwrap()
        };
        self.activate(i, false, false);
    }
}

impl Viewer {
    fn mark_group(&mut self, mut pages: Vec<usize>) {
        pages.retain(|i| *i < self.doc.pages.len());
        if let Some(&first) = pages.first() {
            self.activate(first, false, false);
            self.pages.marked = pages.into_iter().collect();
            for id in self.target_ids() {
                if let Some(r) = self.doc.lib.items.get(&id) {
                    self.session
                        .collapsed
                        .remove(&format!("Key {}", r.group_key()));
                    self.session
                        .collapsed
                        .remove(&format!("File {}", r.files[0].display()));
                }
            }
        }
    }
    pub fn select_ids(&mut self, ids: &[PathBuf]) {
        let pages = self
            .doc
            .pages
            .iter()
            .enumerate()
            .filter(|(_, p)| p.paths.len() == 1 && ids.contains(&p.paths[0]))
            .map(|(i, _)| i)
            .collect();
        self.mark_group(pages);
    }
    pub fn library_pages(&mut self, ui: &mut Ui) {
        let mut select = None;
        let mut target = None;
        let mut remove = false;
        let mut combine = None;
        let mut over = None;
        let active = self.doc.active.unwrap_or_default();

        ui.horizontal(|ui| {
            ComboBox::from_id_salt("grouping")
                .width(97.)
                .selected_text(["By file", "By key", "Separate"][self.doc.lib.group.min(2)])
                .show_ui(ui, |ui| {
                    for (i, s) in ["By file", "By key", "Separate"].iter().enumerate() {
                        ui.selectable_value(&mut self.doc.lib.group, i, *s);
                    }
                });
            ui.menu_button("Select", |ui| {
                if ui.button("All spectra").clicked() {
                    select = Some(
                        self.doc
                            .list
                            .iter()
                            .map(|e| e.path.clone())
                            .collect::<Vec<_>>(),
                    );
                    ui.close_menu();
                }
                let focus = self.doc.record(self.active_trace).map(|r| r.group_key());
                let keys: BTreeSet<_> = self
                    .doc
                    .list
                    .iter()
                    .filter_map(|e| self.doc.lib.items.get(&e.path).map(|r| r.group_key()))
                    .collect();
                for (same, k) in focus
                    .iter()
                    .map(|k| (true, k))
                    .chain(keys.iter().map(|k| (false, k)))
                {
                    let label = if same {
                        "Select same key".into()
                    } else {
                        format!("All {k}")
                    };
                    if ui.button(label).clicked() {
                        select = Some(
                            self.doc
                                .list
                                .iter()
                                .filter(|e| {
                                    self.doc
                                        .lib
                                        .items
                                        .get(&e.path)
                                        .is_some_and(|r| r.group_key() == *k)
                                })
                                .map(|e| e.path.clone())
                                .collect(),
                        );
                        ui.close_menu();
                    }
                }
                ui.separator();
                ui.label("Named selections");
                let mut del = None;
                for (label, ids) in &self.doc.lib.selections {
                    ui.horizontal(|ui| {
                        if ui.button(label).clicked() {
                            select = Some(ids.clone());
                            ui.close_menu();
                        }
                        if ui.small_button("×").clicked() {
                            del = Some(label.clone());
                        }
                    });
                }
                if let Some(k) = del {
                    self.doc.lib.selections.remove(&k);
                }
                ui.add(
                    TextEdit::singleline(&mut self.session.selection_name)
                        .hint_text("Selection name")
                        .desired_width(140.),
                );
                let title = self.session.selection_name.trim().to_owned();
                if ui
                    .add_enabled(!title.is_empty(), Button::new("Save selection"))
                    .clicked()
                {
                    self.doc.lib.selections.insert(title, self.target_ids());
                    self.session.selection_name.clear();
                    ui.close_menu();
                }
            });
            if ui
                .button("Plots")
                .on_hover_text("Saved analysis plots")
                .clicked()
            {
                self.session.graph = Some(0);
            }
        });
        if self.doc.lib.group == 0 && ui.small_button("+ Virtual key").clicked() {
            self.open_virtual_keys();
        }
        if !self.session.import_skipped.is_empty() {
            ui.horizontal(|ui| {
                ui.menu_button(
                    format!("{} virtual keys skipped", self.session.import_skipped.len()),
                    |ui| {
                        ui.set_max_width(320.);
                        ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                            for note in &self.session.import_skipped {
                                ui.label(note);
                            }
                        });
                    },
                );
                if ui.small_button("×").clicked() {
                    self.session.import_skipped.clear();
                }
            });
        }
        let mut groups = Vec::<(String, String, Vec<usize>)>::new();
        for (i, p) in self.doc.pages.iter().enumerate() {
            let (id, caption) = if p.paths.len() > 1 {
                ("stack".into(), "Comparisons".into())
            } else if let Some(r) = p.paths.first().and_then(|id| self.doc.lib.items.get(id)) {
                match self.doc.lib.group {
                    0 => (format!("File {}", r.files[0].display()), name(&r.files[0])),
                    1 => (format!("Key {}", r.group_key()), r.group_key()),
                    _ => (String::new(), String::new()),
                }
            } else {
                continue;
            };
            if let Some(g) = groups.iter_mut().find(|g| g.0 == id) {
                g.2.push(i)
            } else {
                groups.push((id, caption, vec![i]));
            }
        }
        groups.sort_by_key(|g| g.0 != "stack");
        let visible: Vec<_> = groups
            .iter()
            .filter(|g| !self.session.collapsed.contains(&g.0))
            .flat_map(|g| g.2.iter().copied())
            .collect();
        if !ui.ctx().wants_keyboard_input()
            && !self.settings
            && !ui.ctx().memory(|m| m.any_popup_open())
        {
            ui.input(|input| {
                let index = visible
                    .iter()
                    .position(|&i| i == active)
                    .unwrap_or_default();
                if !(input.modifiers.shift && self.stacked_page()) {
                    for (key, next) in [
                        (Key::ArrowUp, index.saturating_sub(1)),
                        (Key::ArrowDown, index + 1),
                    ] {
                        if input.key_pressed(key) {
                            if let Some(&i) = visible.get(next) {
                                target = Some((i, false, input.modifiers.shift))
                            }
                        }
                    }
                }
                remove = input.key_pressed(Key::Delete);
                if input.modifiers.command && input.key_pressed(Key::A) {
                    select = Some(self.doc.list.iter().map(|e| e.path.clone()).collect())
                }
            });
        }
        let mut group_pick = None;
        let mut rename = None;
        ScrollArea::vertical()
            .id_salt("spectrum_tree")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(4., 4.);
                for (id, caption, indices) in groups {
                    if !caption.is_empty() {
                        let closed = self.session.collapsed.contains(&id);
                        ui.horizontal(|ui| {
                            if ui.small_button(if closed { "+" } else { "−" }).clicked() {
                                if closed {
                                    self.session.collapsed.remove(&id);
                                } else {
                                    self.session.collapsed.insert(id.clone());
                                }
                            }
                            let w = (ui.available_width() - 26.).max(40.);
                            let r = ui.add_sized(
                                [w, 19.],
                                Label::new(RichText::new(&caption).strong().color(NAVY).size(12.))
                                    .truncate()
                                    .sense(Sense::click()),
                            );
                            if r.on_hover_text(&id).clicked() {
                                group_pick = Some(indices.clone());
                            }
                            ui.small(indices.len().to_string());
                        });
                        if closed {
                            continue;
                        }
                    }
                    for i in indices {
                        let p = &self.doc.pages[i];
                        let w = ui.available_width() - 2.;
                        let h = if p.paths.len() > 1 { 102. } else { 71. };
                        let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
                        if self.pages.scroll == Some(i) {
                            resp.scroll_to_me(None);
                            self.pages.scroll = None;
                        }
                        if !ui.is_rect_visible(r) {
                            continue;
                        }
                        let marked = self.pages.marked.contains(&i);
                        let painter = ui.painter();
                        let selected = marked || i == active;
                        painter.rect_filled(
                            r,
                            9.,
                            if selected {
                                Color32::from_rgb(219, 234, 255)
                            } else if resp.hovered() {
                                Color32::from_rgb(230, 237, 249)
                            } else {
                                Color32::WHITE
                            },
                        );
                        if i == active {
                            painter.rect_filled(
                                Rect::from_min_size(r.min + vec2(2., 9.), vec2(3., h - 18.)),
                                2.,
                                TEAL,
                            );
                        }
                        let paper = Rect::from_min_max(r.min + vec2(9., 23.), r.max - vec2(7., 6.));
                        pages::paint_preview(painter, paper, p, &self.doc);
                        let label = if p.paths.len() == 1 && self.doc.lib.group == 0 {
                            self.doc
                                .lib
                                .items
                                .get(&p.paths[0])
                                .map(|s| {
                                    if s.math.kind == "Virtual" {
                                        format!("fx  {}  ·  {}", s.key, s.math.formula)
                                    } else if s.math.kind == "Original" {
                                        s.key.clone()
                                    } else {
                                        s.label()
                                    }
                                })
                                .unwrap_or_default()
                        } else {
                            p.caption()
                        };
                        painter
                            .with_clip_rect(r.shrink(2.).intersect(ui.clip_rect()))
                            .text(
                                r.min + vec2(12., 6.),
                                Align2::LEFT_TOP,
                                format!("{}   {}", i + 1, label),
                                FontId::proportional(12.),
                                NAVY,
                            );
                        if resp.clicked() {
                            target = Some(ui.input(|x| (i, x.modifiers.command, x.modifiers.shift)))
                        }
                        if resp.drag_started() {
                            self.pages.drag = Some(i)
                        }
                        if resp.contains_pointer() {
                            over = Some(i);
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Show page").clicked() {
                                target = Some((i, false, false));
                                ui.close_menu();
                            }
                            if let Some(r) = self.doc.lib.items.get(&p.paths[0]) {
                                if self.doc.lib.group == 0
                                    && p.paths.len() == 1
                                    && r.math.kind == "Virtual"
                                    && ui.button("Rename virtual key…").clicked()
                                {
                                    rename = Some(r.key.clone());
                                    ui.close_menu();
                                }
                                if ui.button("Select same key").clicked() {
                                    select = Some(
                                        self.doc
                                            .list
                                            .iter()
                                            .filter(|e| {
                                                self.doc.lib.items[&e.path].group_key()
                                                    == r.group_key()
                                            })
                                            .map(|e| e.path.clone())
                                            .collect(),
                                    );
                                    ui.close_menu();
                                }
                            }
                            if self.pages.marked.len() > 1 {
                                for (label, stack) in
                                    [("Stack Items", true), ("Superimpose Items", false)]
                                {
                                    if ui.button(label).clicked() {
                                        combine = Some(stack);
                                        ui.close_menu();
                                    }
                                }
                            }
                            if ui.button("Delete page").clicked() {
                                if !marked {
                                    target = Some((i, false, false))
                                }
                                remove = true;
                                ui.close_menu();
                            }
                        });
                        resp.on_hover_text(
                            p.paths
                                .iter()
                                .filter_map(|id| self.doc.lib.items.get(id))
                                .map(|s| format!("{} / {}", s.files[0].display(), s.key))
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                    }
                }
            });
        if let Some(i) = self.pages.drag {
            if ui.input(|s| s.pointer.any_released()) {
                self.pages.drag = None;
                if self
                    .pages
                    .canvas
                    .zip(ui.input(|s| s.pointer.latest_pos()))
                    .is_some_and(|(r, p)| r.contains(p))
                {
                    if !self.pages.marked.contains(&i) {
                        self.activate(i, true, false);
                    }
                    combine = Some(true)
                } else if let Some(j) = over {
                    self.reorder(i, j);
                }
            }
        }
        if let Some(key) = rename {
            self.begin_rename(&key);
        }
        if let Some(ids) = select {
            self.select_ids(&ids)
        }
        if let Some(group) = group_pick {
            self.mark_group(group)
        }
        if let Some((i, cmd, shift)) = target {
            if let (true, Some(a), Some(b)) = (
                shift,
                visible
                    .iter()
                    .position(|&j| j == self.pages.anchor.unwrap_or(active)),
                visible.iter().position(|&j| j == i),
            ) {
                let anchor = self.pages.anchor;
                let prior = self.pages.marked.clone();
                self.activate(i, false, false);
                if cmd {
                    self.pages.marked.extend(prior);
                }
                self.pages.marked.extend(&visible[a.min(b)..=a.max(b)]);
                self.pages.anchor = anchor;
            } else {
                self.activate(i, cmd, false)
            }
        }
        if remove {
            self.delete_pages();
        } else if let Some(stack) = combine {
            self.compare(stack)
        }
    }
    fn revision(&self) -> Revision {
        Revision {
            doc: self.doc.clone(),
            rows: self.rows.clone(),
            trend: self.studio.trend.clone(),
            metric: self.studio.metric.clone(),
            mode: self.mode,
            global: self.studio.global,
            scope: self.scope,
        }
    }
    pub fn checkpoint(&mut self) {
        if self.session.undo.len() >= 16 {
            self.session.undo.remove(0);
        }
        self.session.undo.push(self.revision());
        self.session.redo.clear();
    }
    pub fn undo_edit(&mut self, redo: bool) {
        let prev = if redo {
            self.session.redo.pop()
        } else {
            self.session.undo.pop()
        };
        if let Some(rev) = prev {
            let current = self.revision();
            self.doc = rev.doc;
            self.mode = rev.mode;
            self.studio.global = rev.global;
            self.panel = self.mode != Mode::View;
            self.process_tab = false;
            self.tool = match self.mode {
                Mode::View => "Zoom",
                Mode::Fit => "Peaks",
                Mode::Track => "Track",
                Mode::Integral => "Integral",
                Mode::Snr => "Signal",
            }
            .into();
            if redo {
                self.session.undo.push(current)
            } else {
                self.session.redo.push(current)
            }
            self.session.checkpoint = None;
            self.pages = Default::default();
            self.session.graph = None;
            self.session.recall = None;
            self.session.fit_job = None;
            self.settings = false;
            self.session.handle = None;
            if let Some(i) = self.doc.active {
                self.pages.marked.insert(i);
                self.pages.scroll = Some(i);
            }
            self.zoom = self
                .doc
                .active
                .and_then(|i| self.doc.pages.get(i))
                .and_then(|p| p.view.intensity)
                .unwrap_or(1.);
            self.reload();
            self.scope = rev.scope;
            if !rev.rows.is_empty() {
                self.session.resume = Some((self.seq, rev.rows, rev.trend, rev.metric));
            }
        }
    }
    pub fn edit_history(&mut self, ctx: &Context) {
        let (down, release, typing) = ctx.input(|i| {
            (
                i.pointer.any_pressed(),
                i.pointer.any_released(),
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Text(_) | Event::Paste(_) | Event::Key { pressed: true, .. }
                    )
                }),
            )
        });
        if !ctx.wants_keyboard_input() {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                self.undo_edit(false);
                return;
            }
            if ctx.input_mut(|i| {
                i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
                    || i.consume_key(Modifiers::COMMAND, Key::Y)
            }) {
                self.undo_edit(true);
                return;
            }
        }
        if down || typing {
            self.session.checkpoint = Some(self.revision());
        }
        if release || typing {
            self.session.commit = true;
        }
    }
    pub fn finish_history(&mut self) {
        if !std::mem::take(&mut self.session.commit) {
            return;
        }
        if let Some(old) = self.session.checkpoint.take() {
            // Compare only the undoable state. Serializing both documents here
            // used to re-encode every thumbnail and saved plot on each click.
            let before = &old.doc;
            let after = &self.doc;
            if before.axis != after.axis
                || before.regions != after.regions
                || before.guesses != after.guesses
                || before.lab != after.lab
                || before.pages != after.pages
                || before.list != after.list
                || before.lib != after.lib
                || (self.mode == Mode::Track && old.rows != self.rows)
            {
                if self.session.undo.len() >= 16 {
                    self.session.undo.remove(0);
                }
                self.session.undo.push(old);
                self.session.redo.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Viewer {
        let mut v = Viewer::new(&Context::default(), vec![]);
        v.finish_import(
            json!({"catalog":[
            {"path":"one.h5","key":"X"},{"path":"one.h5","key":"Z"},{"path":"two.h5","key":"X"}]}),
            None,
            false,
            None,
        );
        v
    }
    #[test]
    fn history_ignores_unchanged_clicks_and_restores_key_definitions() {
        let mut v = sample();
        v.session.undo.clear();
        v.session.checkpoint = Some(v.revision());
        v.session.commit = true;
        v.finish_history();
        assert!(v.session.undo.is_empty());
        v.session.checkpoint = Some(v.revision());
        v.doc
            .lib
            .virtual_keys
            .insert("Delta".into(), "X - Z".into());
        v.session.commit = true;
        v.finish_history();
        assert_eq!(v.session.undo.len(), 1);
        v.undo_edit(false);
        assert!(v.doc.lib.virtual_keys.is_empty());
        v.undo_edit(true);
        assert_eq!(v.doc.lib.virtual_keys["Delta"], "X - Z");
    }
    #[test]
    fn pointer_click_selects_and_double_click_opens_adjustments_without_zoom() {
        let mut v = sample();
        v.mark_group(vec![0, 2]);
        v.compare(true);
        v.traces = (0..2)
            .map(|_| Trace {
                nf: 4,
                df: 1.,
                re: vec![0., 1., 0., 0.],
                im: vec![0.; 4],
                ..Default::default()
            })
            .collect();
        v.doc.tab = "fft_real".into();
        v.freq = Some([0., 3.]);
        v.tool = "Pan".into();
        v.pointer_tool();
        let ctx = Context::default();
        let frame = |v: &mut Viewer, events: Vec<Event>| {
            let mods = events
                .iter()
                .find_map(|e| {
                    if let Event::PointerButton { modifiers, .. } = e {
                        Some(*modifiers)
                    } else {
                        None
                    }
                })
                .unwrap_or_default();
            let out = ctx.run(
                RawInput {
                    modifiers: mods,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| v.spectrum(ui));
                },
            );
            out.shapes
                .into_iter()
                .filter_map(|s| match s.shape {
                    Shape::Path(p) if p.points.len() == 4 => Some(p.points[2]),
                    _ => None,
                })
                .next_back()
                .unwrap()
        };
        let pos = frame(&mut v, vec![]);
        frame(&mut v, vec![Event::PointerMoved(pos)]);
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        for _ in 0..2 {
            frame(&mut v, vec![press(pos, true)]);
            frame(&mut v, vec![press(pos, false)]);
        }
        assert!(v.pages.adjust);
        assert_eq!(v.target_label(), "Selected trace only");
        assert_eq!(v.target_ids(), vec![v.doc.list[2].path.clone()]);
        v.doc.phase = 37.;
        v.write_phase();
        assert_eq!(v.doc.record(0).unwrap().phase, 0.);
        assert_eq!(v.doc.record(1).unwrap().phase, 37.);
        let end = pos + vec2(-100., 80.);
        frame(&mut v, vec![press(pos, true)]);
        frame(&mut v, vec![Event::PointerMoved(end)]);
        frame(&mut v, vec![press(end, false)]);
        assert_eq!(v.freq, Some([0., 3.]));
        assert!(v.drag.is_none());
        assert_eq!(v.pan, 0.);
        // Empty space within a row selects it. Only the outer margins clear it.
        let click = |v: &mut Viewer, p, mods: Modifiers| {
            frame(v, vec![Event::PointerMoved(p)]);
            for pressed in [true, false] {
                let mut event = press(p, pressed);
                if let Event::PointerButton { modifiers, .. } = &mut event {
                    *modifiers = mods;
                }
                frame(v, vec![event]);
            }
        };
        let plot = charts::plot_area(v.session.drop_zone.unwrap().0);
        let empty = pos + vec2(0., 60.);
        let other = pos2(pos.x, plot.bottom() - 70.);
        let margins = [
            plot.left_center() - vec2(15., 0.),
            plot.right_center() + vec2(11., 0.),
            plot.center_top() - vec2(0., 9.),
            plot.center_bottom() + vec2(0., 22.),
        ];
        v.tool = "Pan".into();
        click(&mut v, margins[0], Modifiers::NONE);
        assert_eq!(v.target_ids().len(), 1);
        v.pointer_tool();
        click(&mut v, margins[0], Modifiers::SHIFT);
        assert_eq!(v.target_ids().len(), 1);
        v.studio.pick = true;
        click(&mut v, other, Modifiers::NONE);
        assert_eq!(v.target_ids(), vec![v.doc.list[2].path.clone()]);
        assert!(!v.studio.pick);
        for margin in margins {
            click(&mut v, empty, Modifiers::NONE);
            assert_eq!(v.target_ids(), vec![v.doc.list[2].path.clone()]);
            frame(&mut v, vec![Event::PointerMoved(other)]);
            assert_eq!(v.active_trace, 1);
            assert_eq!(v.target_ids().len(), 1);
            click(&mut v, margin, Modifiers::NONE);
            assert!(v.stack_view().picked.is_empty());
            assert_eq!(v.active_trace, 1);
            assert_eq!(v.target_ids().len(), 2);
        }
        click(&mut v, other, Modifiers::NONE);
        assert_eq!(v.target_ids(), vec![v.doc.list[0].path.clone()]);
        click(&mut v, empty, Modifiers::CTRL);
        assert_eq!(v.stack_view().picked.len(), 2);
        click(&mut v, other, Modifiers::CTRL);
        assert_eq!(v.target_ids(), vec![v.doc.list[2].path.clone()]);
        click(&mut v, empty, Modifiers::NONE);
        click(&mut v, other, Modifiers::SHIFT);
        assert_eq!(v.stack_view().picked.len(), 2);
        click(&mut v, margins[2], Modifiers::NONE);
        assert_eq!(v.target_label(), "All 2 traces");
        assert_eq!(v.doc.record(0).unwrap().phase, 0.);
        assert_eq!(v.doc.record(1).unwrap().phase, 37.);
        v.doc.phase = 16.;
        v.write_phase();
        assert!((0..2).all(|i| v.doc.record(i).unwrap().phase == 16.));
        v.select_one(1);
        v.doc.phase = 37.;
        v.write_phase();
        v.open_settings(0);
        v.select_one(0);
        assert_ne!(v.studio.processing_targets, v.target_ids());
        assert_eq!(v.doc.phase, 16.);
        let _ = ctx.run(RawInput::default(), |ctx| v.process_dialog(ctx));
        assert_eq!(v.studio.processing_targets, v.target_ids());
        let target = v.studio.processing_targets.clone();
        v.studio.draft_edited = true;
        v.process_all();
        let _ = ctx.run(RawInput::default(), |ctx| v.process_dialog(ctx));
        assert_eq!(v.studio.processing_targets, target);
        assert_eq!(v.target_ids().len(), 2);
    }
    #[test]
    fn separate_channels_select_and_target_stable_ids() {
        let mut v = sample();
        assert_eq!(v.doc.pages.len(), 3);
        v.mark_group(vec![0, 2]);
        assert_eq!(v.target_ids().len(), 2);
        v.doc.phase = 40.;
        v.write_phase();
        v.compare(true);
        assert_eq!(v.doc.selected().count(), 2);
        v.traces = vec![Trace::default(), Trace::default()];
        v.focus_trace(1, true, false);
        v.doc.phase = 70.;
        v.write_phase();
        v.doc.params.ZF = 4;
        v.apply_parts([true, false, false, false, false]);
        let records = &v.doc.lib.items;
        let phases: Vec<_> = v.doc.list.iter().map(|e| records[&e.path].phase).collect();
        assert_eq!(phases, vec![40., 0., 70.]);
        assert_eq!(v.doc.record(0).unwrap().params.ZF, 1);
        assert_eq!(v.doc.record(1).unwrap().params.ZF, 4);
        let id = v.doc.gain_key(1);
        v.doc.pages[3].view.style.gains.insert(id.clone(), 4.);
        v.doc.list.reverse();
        v.sync_file_order();
        assert!(v.doc.pages[3].view.picked.contains(&0));
        assert_eq!(v.doc.pages[3].view.style.gain(&id), 4.);
    }
    #[test]
    fn independent_fit_override_survives_batch_and_undo() {
        let mut v = sample();
        v.mark_group(vec![0, 1]);
        v.compare(true);
        v.mode = Mode::Fit;
        v.doc.set("fit", [1., 2.]);
        v.doc.guesses = vec![Guess {
            f0: 1.75,
            ..Default::default()
        }];
        v.store_regions();
        v.scope = Some(1);
        v.doc.guesses[0].f0 = 1.8;
        v.store_regions();
        v.scope = None;
        v.doc.guesses[0].f0 = 1.6;
        v.store_regions();
        assert_eq!(v.profiles()[0]["guesses"][0]["f0"], 1.6);
        assert_eq!(v.profiles()[1]["guesses"][0]["f0"], 1.8);
        v.checkpoint();
        v.doc.phase = 90.;
        v.write_phase();
        v.undo_edit(false);
        assert_eq!(v.doc.record(1).unwrap().phase, 0.);
        v.undo_edit(true);
        assert_eq!(v.doc.record(1).unwrap().phase, 90.);
    }
    #[test]
    fn plot_roundtrip_and_grouping_by_identity() {
        let mut v = sample();
        v.mark_group(vec![0, 1, 2]);
        v.compare(true);
        v.doc.keys = vec!["X".to_owned(), "Z".to_owned()];
        v.mode = Mode::Integral;
        v.studio.metric = "integral".into();
        v.rows = vec![
            json!({"index":0,"integral":1.,"areas":[2.]}),
            json!({"index":1,"integral":2.,"areas":[3.]}),
            json!({"index":2,"integral":4.,"areas":[5.]}),
        ];
        assert_eq!(v.plot_groups().len(), 4);
        v.snapshot_result();
        v.snapshot_result();
        assert_eq!(v.doc.lib.plots.len(), 1);
        let root = std::env::current_dir().unwrap();
        let mut d: Document =
            serde_json::from_slice(&serde_json::to_vec(&v.doc.for_save(&root)).unwrap()).unwrap();
        d.resolve(&root);
        assert_eq!(d.lib.plots[0].series[0].points.len(), 2);
        assert_eq!(d.lib.plots[0].rows[2]["integral"], 4.);
        assert_eq!(d.record(1).unwrap().files[0], root.join("one.h5"));
    }
    #[test]
    #[ignore = "requires packaged worker and eight example HDF5 acquisitions"]
    fn packaged_worker_roundtrip() {
        let mut v = Viewer::new(&Context::default(), vec![]);
        let wait = |v: &mut Viewer| {
            let start = std::time::Instant::now();
            while v.busy
                || v.session.pending.is_some()
                || v.studio.pending
                || v.session.virtual_editor.pending.is_some()
            {
                std::thread::sleep(std::time::Duration::from_millis(20));
                v.poll();
                assert!(start.elapsed().as_secs() < 60, "{}", v.status);
            }
            assert!(v.loaded, "{}", v.status);
        };
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("Data_viewer/data");
        v.import_with_title(vec![dir.clone()], Some("Sweep".into()));
        wait(&mut v);
        assert_eq!(v.doc.list.len(), 16);
        assert_eq!(v.traces.len(), 8);
        assert_eq!(v.doc.record(7).unwrap().key, "X");
        let labels = v.traces.iter().map(|t| t.label.clone()).collect::<Vec<_>>();
        v.focus_trace(1, true, false);
        v.focus_trace(4, true, false);
        v.doc.phase = 90.;
        v.write_phase();
        v.doc.params.ZF = 2;
        v.apply_parts([true, false, false, false, false]);
        wait(&mut v);
        assert!((v.traces[1].df / v.traces[0].df - 0.5).abs() < 1e-10);
        v.mode = Mode::Integral;
        v.studio.metric = "integral".into();
        v.doc.set("integral", [1., 2.]);
        v.store_regions();
        v.measure(false);
        wait(&mut v);
        assert_eq!(v.rows.len(), 2, "{}", v.status);
        assert_eq!(v.rows[0]["index"], 1);
        assert_eq!(v.rows[1]["index"], 4);
        assert!(v.rows[1]["integral"].is_number());
        let csv = std::env::temp_dir().join(format!("scope-check-{}.csv", std::process::id()));
        v.export(&csv).unwrap();
        let data = csv::Reader::from_path(&csv)
            .unwrap()
            .records()
            .map(Result::unwrap)
            .collect::<Vec<_>>();
        assert_eq!(data.len(), 2);
        assert_eq!(&data[0][5], "90");
        assert!(data[0][0].ends_with("/ X"));
        std::fs::remove_file(csv).unwrap();
        v.snapshot_result();
        let root = std::env::temp_dir();
        let file = root.join(format!("zulf-scope-{}.json", std::process::id()));
        std::fs::write(&file, serde_json::to_vec(&v.doc.for_save(&root)).unwrap()).unwrap();
        v.open_project(&file);
        wait(&mut v);
        std::fs::remove_file(file).unwrap();
        assert_eq!(v.doc.lib.plots.len(), 1);
        assert_eq!(
            v.traces.iter().map(|t| t.label.clone()).collect::<Vec<_>>(),
            labels
        );
        assert_eq!(v.doc.record(4).unwrap().phase, 90.);
        assert_eq!(v.doc.record(2).unwrap().phase, 0.);
        v.activate(17, false, false);
        wait(&mut v);
        assert_eq!(v.doc.record(4).unwrap().key, "Z");
        assert_eq!(v.doc.record(4).unwrap().phase, 0.);
        v.tracking_demo();
        wait(&mut v);
        assert_eq!(v.rows.len(), 8);
        v.assign_peak(0, Some(1.63));
        let assigned = v.rows[0]["components"][0]["f0"].clone();
        assert_eq!(v.rows[0]["components"][0]["manual"], true);
        v.snapshot_result();
        let index = v.doc.lib.plots.len() - 1;
        v.set_mode(Mode::View);
        v.recover_plot(index);
        assert_eq!(v.rows[0]["components"][0]["f0"], assigned);
        v.set_mode(Mode::View);
        v.studio.math.kind = "Projection".into();
        v.arithmetic();
        wait(&mut v);
        assert_eq!(v.traces.len(), 8);
        assert_eq!(v.doc.list.len(), 24);

        // Route file events through the actual sheet and packaged HDF5 engine.
        let paths = files(vec![dir]);
        let ctx = Context::default();
        let mut a = Viewer::new(&ctx, vec![paths[0].clone()]);
        wait(&mut a);
        let frame = |a: &mut Viewer, pos: Pos2, files: &[PathBuf]| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1024., 720.))),
                events: vec![Event::PointerMoved(pos)],
                dropped_files: files
                    .iter()
                    .map(|p| DroppedFile {
                        path: Some(p.clone()),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                a.session.drop_zone = None;
                CentralPanel::default().show(ctx, |ui| a.sheet(ui));
                a.handle_file_drop(ctx);
            });
        };
        frame(&mut a, Pos2::ZERO, &[]);
        let center = a.session.drop_zone.unwrap().0.center();
        frame(&mut a, center, &paths[1..3]);
        wait(&mut a);
        assert_eq!(a.traces.len(), 3);
        assert_eq!(a.doc.pages.len(), 7);
        assert!(a.stacked_page() && a.doc.stack);
        assert!((0..3).all(|i| a.doc.record(i).unwrap().key == "X"));
        let stack = a.doc.active;
        a.set_display(StackMode::Superimposed);
        frame(&mut a, center, &paths[2..4]);
        wait(&mut a);
        assert_eq!(a.doc.active, stack);
        assert!(a.doc.stack);
        assert_eq!(a.traces.len(), 4);
        assert_eq!(a.doc.pages.len(), 9);
        frame(&mut a, center, &paths[2..4]);
        wait(&mut a);
        assert_eq!(a.traces.len(), 4);
        assert_eq!(a.doc.pages.len(), 9);
        frame(&mut a, pos2(2., 2.), &paths[4..5]);
        wait(&mut a);
        assert_eq!(a.traces.len(), 1);
        assert_eq!(a.doc.pages.len(), 11);
        a.activate(stack.unwrap(), false, false);
        wait(&mut a);
        a.set_matrix(true);
        frame(&mut a, center, &paths[5..6]);
        wait(&mut a);
        assert_eq!(a.traces.len(), 1);
        assert_eq!(a.doc.pages[stack.unwrap()].paths.len(), 4);
        assert_eq!(a.doc.pages.len(), 13);
        a.activate(stack.unwrap(), false, false);
        wait(&mut a);
        a.set_matrix(false);
        a.select_one(2);
        let before: Vec<_> = a.traces.iter().map(|t| t.df).collect();
        a.doc.phase = 63.;
        a.doc.lab.delay = 4.;
        a.write_phase();
        a.doc.params.ZF = 2;
        a.apply_parts([true, false, false, false, false]);
        wait(&mut a);
        assert_eq!(a.target_label(), "Selected trace only");
        for (i, t) in a.traces.iter().enumerate() {
            let rec = a.doc.record(i).unwrap();
            assert_eq!(rec.phase, if i == 2 { 63. } else { 0. });
            assert_eq!(rec.delay, if i == 2 { 4. } else { 0. });
            assert!((t.df / before[i] - if i == 2 { 0.5 } else { 1. }).abs() < 1e-10);
        }
        // A saved one-off formula from an older project is still readable.
        let mut f = Viewer::new(&ctx, paths[..1].to_vec());
        wait(&mut f);
        let rec = f.doc.record_mut(0).unwrap();
        rec.math.kind = "Formula".into();
        rec.math.formula = "X + 2Z".into();
        rec.key = rec.math.formula.clone();
        f.reload();
        wait(&mut f);
        assert!(f.traces[0].label.contains("X + 2Z"));
        let mut keys = Viewer::new(&ctx, paths[..2].to_vec());
        wait(&mut keys);
        keys.open_virtual_keys();
        keys.session.virtual_editor.name = "X".into();
        keys.check_virtual_keys();
        wait(&mut keys);
        assert_eq!(
            keys.session.virtual_editor.result["catalog"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
        keys.create_virtual_keys();
        assert_eq!(keys.doc.list.len(), 4);
        keys.session.virtual_editor.name = "Difference".into();
        keys.create_virtual_keys();
        wait(&mut keys);
        assert_eq!(keys.doc.lib.group, 0);
        assert_eq!(keys.doc.record(0).unwrap().key, "Difference");
        assert_eq!(keys.doc.record(0).unwrap().math.kind, "Virtual");
        assert!(keys.traces[0].label.contains("Difference"));
        assert_eq!(keys.doc.list.len(), 6);
        assert_eq!(keys.doc.pages.len(), 6);
        let ids = keys.target_ids();
        keys.doc.record_mut(0).unwrap().phase = 29.;
        assert!(!keys.rename_virtual_key("Difference", "X"));
        assert!(!keys.rename_virtual_key("Difference", "  "));
        assert!(keys.rename_virtual_key("Difference", "  Gradient "));
        assert_eq!(keys.doc.record(0).unwrap().phase, 29.);
        assert_eq!(keys.target_ids(), ids);
        assert!(keys.traces[0].label.contains("Gradient"));
        assert_eq!(keys.doc.keys, ["Gradient"]);
        assert_eq!(
            keys.doc
                .pages
                .iter()
                .filter(|p| p.caption().contains("Gradient"))
                .count(),
            2
        );
        assert!(!keys.doc.lib.virtual_keys.contains_key("Difference"));
        let mut saved: Document = serde_json::from_slice(
            &serde_json::to_vec(&keys.doc.for_save(paths[0].parent().unwrap())).unwrap(),
        )
        .unwrap();
        saved.resolve(paths[0].parent().unwrap());
        assert_eq!(saved.import_rules()["Gradient"], "X - Z");
        keys.doc = saved;
        keys.reload();
        wait(&mut keys);
        frame(&mut keys, Pos2::ZERO, &[]);
        let pos = keys.session.drop_zone.unwrap().0.center();
        frame(&mut keys, pos, &paths[2..3]);
        wait(&mut keys);
        assert_eq!(keys.doc.list.len(), 9);
        assert_eq!(keys.traces.len(), 2);
        assert!((0..2).all(|i| keys.doc.record(i).unwrap().key == "Gradient"));
        let stack_page = keys.doc.active.unwrap();
        keys.import(paths[2..3].to_vec());
        wait(&mut keys);
        assert_eq!(keys.doc.list.len(), 9);
        keys.activate(stack_page, false, false);
        wait(&mut keys);
        keys.doc.lib.paused_keys.insert("Gradient".into());
        let members = keys.target_ids();
        assert!(keys.rename_virtual_key("Gradient", "Delta"));
        assert_eq!(keys.target_ids(), members);
        assert_eq!(keys.traces.len(), 2);
        assert!(keys.traces.iter().all(|t| t.label.contains("Delta")));
        assert!(keys.doc.lib.paused_keys.contains("Delta"));
        assert!(keys.doc.import_rules().is_empty());
        keys.import(paths[3..4].to_vec());
        wait(&mut keys);
        assert_eq!(keys.doc.list.len(), 11);
    }
}

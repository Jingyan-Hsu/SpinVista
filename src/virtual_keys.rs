use super::*;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Editor {
    pub open: bool,
    pub name: String,
    pub formula: String,
    pub pending: Option<u64>,
    pub result: Value,
    requested: Option<(String, Vec<PathBuf>)>,
    auto: bool,
    rename: Option<String>,
    focus_name: bool,
}

impl Document {
    fn acquisitions(&self) -> BTreeMap<PathBuf, f64> {
        let mut files = BTreeMap::new();
        for entry in &self.list {
            if let Some(record) = self
                .lib
                .items
                .get(&entry.path)
                .filter(|r| r.files.len() == 1)
            {
                files.entry(record.files[0].clone()).or_insert(entry.x);
            }
        }
        files
    }

    pub fn import_rules(&self) -> BTreeMap<&str, &str> {
        self.lib
            .virtual_keys
            .iter()
            .filter(|(k, _)| !self.lib.paused_keys.contains(*k))
            .map(|(k, f)| (k.as_str(), f.as_str()))
            .collect()
    }
}

impl Viewer {
    fn raw_key_names(&self) -> Vec<String> {
        self.doc
            .list
            .iter()
            .filter_map(|e| self.doc.lib.items.get(&e.path))
            .filter(|r| r.math.kind == "Original")
            .map(|r| formula::literal(&r.key))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub fn open_virtual_keys(&mut self) {
        if self.session.virtual_editor.open {
            return;
        }
        let keys = self.raw_key_names();
        let expression = match self.doc.record(self.active_trace) {
            Some(r) if r.math.kind == "Formula" => r.math.formula.clone(),
            _ => keys.iter().take(2).cloned().collect::<Vec<_>>().join(" - "),
        };
        self.session.virtual_editor = Editor {
            open: true,
            auto: true,
            formula: expression,
            ..Default::default()
        };
        self.pages.manage_files = false;
    }

    fn key_conflict(&self, name: &str) -> bool {
        self.doc.lib.virtual_keys.contains_key(name)
            || self
                .doc
                .list
                .iter()
                .filter_map(|e| self.doc.lib.items.get(&e.path))
                .any(|r| r.key == name)
    }

    // Use a separate sequence from spectrum loads and Processing previews.
    pub fn check_virtual_keys(&mut self) {
        let e = &mut self.session.virtual_editor;
        let files = self.doc.acquisitions().into_keys().collect::<Vec<_>>();
        let current = (e.formula.trim().to_owned(), files);
        if e.requested.as_ref() == Some(&current) {
            return;
        }
        e.result = Value::Null;
        if e.pending.is_some() {
            return;
        }
        if !current.0.is_empty() && !current.1.is_empty() {
            self.virtual_seq += 1;
            let req = json!({"op":"virtual","files":current.1,"formula":current.0,
                "params":Params::default(),"band":[0.,5.]});
            if self.engine.tx.send((self.virtual_seq, req)).is_ok() {
                e.pending = Some(self.virtual_seq);
            } else {
                e.result = json!({"error":"Processing engine unavailable."});
            }
        }
        e.requested = Some(current);
    }

    pub fn create_virtual_keys(&mut self) {
        self.check_virtual_keys();
        let e = &self.session.virtual_editor;
        let key = e.name.trim().to_owned();
        if key.is_empty()
            || self.key_conflict(&key)
            || e.pending.is_some()
            || self.session.pending.is_some()
        {
            return;
        }
        let Some(rows) = e.result["catalog"].as_array().filter(|r| !r.is_empty()) else {
            return;
        };
        let expression = e.formula.trim().to_owned();
        let files = self.doc.acquisitions();
        let focused = self
            .doc
            .record(self.active_trace)
            .map(|r| r.files[0].clone());
        let mut pages = Vec::new();
        // Keep the same order as the acquisitions, even when filenames sort differently.
        let mut by_path: BTreeMap<_, _> = rows
            .iter()
            .filter_map(|r| Some((PathBuf::from(r["path"].as_str()?), r)))
            .collect();
        let sources: Vec<_> = self
            .doc
            .list
            .iter()
            .filter_map(|entry| {
                let r = self.doc.lib.items.get(&entry.path)?;
                if r.files.len() != 1 {
                    return None;
                }
                let path = &r.files[0];
                Some((path.clone(), by_path.remove(path)?))
            })
            .collect();
        if sources.is_empty() {
            return;
        }
        self.doc
            .lib
            .virtual_keys
            .insert(key.clone(), expression.clone());
        if !e.auto {
            self.doc.lib.paused_keys.insert(key.clone());
        }
        for (path, row) in sources {
            let mut r =
                library::Spectrum::from_doc(&Document::default(), vec![path.clone()], key.clone());
            r.math.kind = "Virtual".into();
            r.math.formula = expression.clone();
            let id = self.doc.add_record(
                r,
                files[&path],
                serde_json::from_value(row["thumbnail"].clone()).unwrap_or_default(),
            );
            pages.push((path, self.doc.ensure_single(id)));
        }
        let (path, i) = pages
            .iter()
            .find(|(path, _)| Some(path) == focused.as_ref())
            .unwrap_or(&pages[0]);
        self.doc.lib.group = 0;
        self.navigator = true;
        self.session
            .collapsed
            .remove(&format!("File {}", path.display()));
        self.session.collapsed.remove(&format!("Key fx  {key}"));
        self.session.virtual_editor = Editor::default();
        self.set_mode(Mode::View);
        self.activate(*i, false, false);
    }

    pub fn begin_rename(&mut self, old: &str) {
        if !self.doc.lib.virtual_keys.contains_key(old) {
            return;
        }
        self.session.virtual_editor = Editor {
            open: true,
            rename: Some(old.to_owned()),
            name: old.to_owned(),
            focus_name: true,
            ..Default::default()
        };
    }

    pub fn rename_virtual_key(&mut self, old: &str, new: &str) -> bool {
        let new = new.trim();
        if self.busy
            || self.session.pending.is_some()
            || new.is_empty()
            || new.chars().count() > 64
            || self.key_conflict(new)
        {
            return false;
        }
        let Some(formula) = self.doc.lib.virtual_keys.remove(old) else {
            return false;
        };
        self.doc.lib.virtual_keys.insert(new.to_owned(), formula);
        if self.doc.lib.paused_keys.remove(old) {
            self.doc.lib.paused_keys.insert(new.to_owned());
        }
        if self.session.collapsed.remove(&format!("Key fx  {old}")) {
            self.session.collapsed.insert(format!("Key fx  {new}"));
        }

        // Stable IDs keep stacks, plot members and processing linked. Only labels change.
        let mut affected = BTreeSet::new();
        let mut trace_names = BTreeMap::new();
        for (id, r) in &mut self.doc.lib.items {
            if r.math.kind != "Virtual" || r.key != old {
                continue;
            }
            let trace = |k: &str| format!("{} / {} · {}", name(&r.files[0]), k, r.math.formula);
            trace_names.insert(trace(old), trace(new));
            r.key = new.to_owned();
            affected.insert(id.clone());
        }
        let prefix = format!("fx  {old}  ·  ");
        for p in &mut self.doc.pages {
            if p.paths.iter().any(|id| affected.contains(id)) {
                if let Some(rest) = p
                    .title
                    .as_deref()
                    .and_then(|title| title.strip_prefix(&prefix))
                {
                    p.title = Some(format!("fx  {new}  ·  {rest}"));
                }
            }
        }
        for plot in &mut self.doc.lib.plots {
            if !plot.members.iter().any(|id| affected.contains(id)) {
                continue;
            }
            for line in &mut plot.series {
                if let Some(label) = trace_names.get(&line.label) {
                    line.label = label.clone();
                } else if line.label == old {
                    line.label = new.to_owned();
                } else if let Some(prefix) = line
                    .label
                    .strip_suffix(old)
                    .and_then(|s| s.strip_suffix(" · "))
                {
                    if prefix
                        .strip_prefix(['P', 'I'])
                        .is_some_and(|n| n.parse::<usize>().is_ok())
                    {
                        line.label = format!("{prefix} · {new}");
                    }
                }
            }
        }
        for (entry, trace) in self.doc.selected().zip(&mut self.traces) {
            if affected.contains(&entry.path) {
                if let Some(label) = trace_names.get(&trace.label) {
                    trace.label = label.clone();
                }
            }
        }
        self.doc.keys = self
            .doc
            .selected()
            .filter_map(|e| self.doc.lib.items.get(&e.path).map(|r| r.key.clone()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        self.status = format!("Renamed virtual key {old} to {new}");
        true
    }

    fn rename_dialog(&mut self, ctx: &Context, old: &str) {
        let Some(expr) = self.doc.lib.virtual_keys.get(old).cloned() else {
            self.session.virtual_editor = Editor::default();
            return;
        };
        let mut open = true;
        let mut cancel = false;
        let mut apply = false;
        Window::new("Rename virtual key").open(&mut open).collapsible(false).resizable(false)
            .default_width(345.).show(ctx,|ui|{
            ui.set_width(345.);
            ui.strong(format!("{old} = {expr}"));
            ui.label("New name");
            let e=&mut self.session.virtual_editor;
            let response=ui.add(TextEdit::singleline(&mut e.name).char_limit(64).desired_width(f32::INFINITY));
            if std::mem::take(&mut e.focus_name){
                response.request_focus();
                if let Some(mut state)=TextEdit::load_state(ctx,response.id){
                    state.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0),text::CCursor::new(e.name.chars().count()))));
                    state.store(ctx,response.id);
                }
            }
            let key=e.name.trim().to_owned();
            let conflict=key!=old && self.key_conflict(&key);
            if conflict{ui.colored_label(Color32::DARK_RED,"This key name is already in use.");}
            else if self.busy||self.session.pending.is_some(){ui.weak("Waiting for the current operation to finish…");}
            else{ui.label("Applies to all files in this project. The formula and processing settings stay the same.");}
            let valid=!key.is_empty() && key!=old && !conflict && !self.busy && self.session.pending.is_none();
            ui.horizontal(|ui|{
                apply=ui.add_enabled(valid,Button::new("Rename")).clicked() || (valid && response.lost_focus() && ui.input(|i|i.key_pressed(Key::Enter)));
                cancel=ui.button("Cancel").clicked() || ui.input(|i|i.key_pressed(Key::Escape));
            });
        });
        let name = self.session.virtual_editor.name.clone();
        if !open || cancel || (apply && self.rename_virtual_key(old, &name)) {
            self.session.virtual_editor = Editor::default();
        }
    }

    pub fn virtual_dialog(&mut self, ctx: &Context) {
        let mut open = true;
        if let Some(key) = self.session.virtual_editor.rename.clone() {
            self.rename_dialog(ctx, &key);
            return;
        }
        let mut rename = None;
        let mut create = false;
        let keys = self.raw_key_names();
        let n = self.doc.acquisitions().len();
        Window::new("Virtual keys").open(&mut open).collapsible(false).resizable(false)
            .default_width(605.).show(ctx,|ui|{
            ui.spacing_mut().item_spacing.y=6.;
            ui.spacing_mut().button_padding=vec2(7.,4.);
            ui.horizontal_top(|ui|{
                ui.vertical(|ui|{
                    ui.set_width(286.);
                    ui.strong("New key");
                    let e=&mut self.session.virtual_editor;
                    ui.add(TextEdit::singleline(&mut e.name).hint_text("Name, e.g. Difference").char_limit(64).desired_width(276.));
                    ui.label("Formula");
                    ui.add(TextEdit::singleline(&mut e.formula).font(TextStyle::Monospace).hint_text("X - Y").desired_width(276.));
                    ui.horizontal_wrapped(|ui|{
                        ui.label("Raw keys");
                        for k in &keys{
                            if ui.add(Button::new(k).truncate()).on_hover_text(k).clicked(){
                                formula::append_key(&mut e.formula,k);
                            }
                        }
                        if ui.small_button("Clear").clicked(){e.formula.clear();}
                    });
                    if keys.len()>=2 && keys[0].len()+keys[1].len()<26 {
                        let (a,b)=(&keys[0],&keys[1]);
                        ui.horizontal_wrapped(|ui|{
                            for example in [format!("{a} + {b}"),format!("{a} - {b}"),format!("{a} + 2*{b}")] {
                                if ui.button(&example).clicked(){e.formula=example;}
                            }
                        });
                    }
                    ui.separator();
                    ui.checkbox(&mut e.auto,"Add to future imports in this project");
                    ui.label("Each compatible file gets its own spectrum. The original HDF5 files stay unchanged.");
                    if !self.doc.lib.virtual_keys.is_empty(){
                        ui.separator();
                        ui.strong("Project keys");
                        ScrollArea::vertical().id_salt("definitions").max_height(90.).show(ui,|ui|{
                            for (name,expr) in &self.doc.lib.virtual_keys{
                                let mut auto=!self.doc.lib.paused_keys.contains(name);
                                ui.horizontal(|ui|{
                                    if ui.checkbox(&mut auto,"Auto").on_hover_text("Add this key to future imports").changed(){
                                        if auto {self.doc.lib.paused_keys.remove(name);} else {self.doc.lib.paused_keys.insert(name.clone());}
                                    }
                                    let title=format!("{name} = {expr}");
                                    let width=(ui.available_width()-75.).max(60.);
                                    if ui.add_sized([width,23.],Button::new(&title).truncate()).on_hover_text(&title).clicked(){e.formula=expr.clone();}
                                    if ui.button("Rename").clicked(){rename=Some(name.clone());}
                                });
                            }
                        });
                    }
                });
                self.check_virtual_keys();
                ui.add_space(6.);
                ui.vertical(|ui|{
                    ui.set_width(291.);
                    ui.set_min_height(282.);
                    let e=&self.session.virtual_editor;
                    let result=&e.result;
                    ui.strong("Live preview");
                    if e.pending.is_some(){ui.spinner();ui.weak("Checking files…");return;}
                    if let Some(error)=result["error"].as_str(){ui.colored_label(Color32::DARK_RED,error);return;}
                    if n==0{ui.label("Open an HDF5 file to begin.");return;}
                    let preview=&result["preview"];
                    if let Some(label)=preview["label"].as_str(){
                        ui.add(Label::new(label).truncate()).on_hover_text(label);
                        lab::spark(ui,&preview["time"],"FID · s",82.,false);
                        lab::spark(ui,&preview["fft"],"Real · Hz",109.,false);
                    } else if e.formula.trim().is_empty(){ui.label("Enter a formula using the raw keys.");}
                    if let Some(skipped)=result["skipped"].as_array().filter(|s|!s.is_empty()){
                        ui.colored_label(Color32::DARK_RED,format!("Skipped {} of {n} files",skipped.len()));
                        ScrollArea::vertical().id_salt("skipped").max_height(70.).show(ui,|ui|{
                            for msg in skipped{ui.small(msg.as_str().unwrap_or_default());}
                        });
                    }
                });
            });
            ui.separator();
            let e=&self.session.virtual_editor;
            let key=e.name.trim();
            let conflict=self.key_conflict(key);
            let count=e.result["catalog"].as_array().map_or(0,Vec::len);
            let ready=count>0 && !key.is_empty() && !conflict && e.pending.is_none() && self.session.pending.is_none();
            ui.horizontal(|ui|{
                create=ui.add_enabled(ready,Button::new("Create virtual key")).clicked();
                if conflict {ui.colored_label(Color32::DARK_RED,"This key name is already in use.");}
                else if e.pending.is_none(){ui.colored_label(TEAL,format!("{count} of {n} files compatible"));}
            });
        });
        if let Some(key) = rename {
            self.begin_rename(&key);
        } else if create {
            self.create_virtual_keys();
        } else if !open {
            self.session.virtual_editor = Editor::default();
        }
    }
}

use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Page {
    #[serde(default)]
    pub pins: Vec<usize>,
    pub paths: Vec<PathBuf>,
    pub stack: bool,
    #[serde(default)]
    pub matrix: bool,
    #[serde(default)]
    pub view: StackView,
    #[serde(default)]
    pub title: Option<String>,
}
impl Page {
    pub fn remap(&mut self, previous: &[PathBuf]) {
        let v = &mut self.view;
        let remap = |i: usize| {
            previous
                .get(i)
                .and_then(|id| self.paths.iter().position(|p| p == id))
        };
        v.focus = remap(v.focus).unwrap_or_default();
        v.hidden = v.hidden.iter().filter_map(|&i| remap(i)).collect();
        v.picked = v.picked.iter().filter_map(|&i| remap(i)).collect();
    }
    pub fn caption(&self) -> String {
        if let Some(title) = &self.title {
            return title.clone();
        }
        if self.matrix {
            return format!("2D series  ·  {} spectra", self.paths.len());
        }
        if self.paths.len() == 1 {
            name(&self.paths[0])
        } else {
            format!(
                "{}  ·  {} spectra",
                if self.stack { "Stack" } else { "Superposition" },
                self.paths.len()
            )
        }
    }
}
#[derive(Default)]
pub struct Navigation {
    pub options: bool,
    pub adjust: bool,
    pub manage_files: bool,
    pub floating: bool,
    pub marked: BTreeSet<usize>,
    pub scroll: Option<usize>,
    pub after_import: Option<usize>,
    pub canvas: Option<Rect>,
    pub anchor: Option<usize>,
    pub drag: Option<usize>,
}
impl Navigation {
    fn mark(&mut self, i: usize, command: bool, shift: bool) {
        if shift {
            let a = self.anchor.unwrap_or(i);
            if !command {
                self.marked.clear()
            }
            self.marked.extend(a.min(i)..=a.max(i));
        } else {
            if !command {
                self.marked.clear()
            }
            if !self.marked.insert(i) && self.marked.len() > 1 {
                self.marked.remove(&i);
            }
            self.anchor = Some(i)
        }
    }
}

fn thumbnail(trace: &Trace, hz: Range) -> Vec<[f32; 2]> {
    let a = (((hz[0] - trace.origin) / trace.df).floor() as usize).min(trace.nf);
    let b = (((hz[1] - trace.origin) / trace.df).ceil() as usize)
        .saturating_add(1)
        .min(trace.nf);
    if b <= a {
        return vec![];
    }
    let max = trace.re[a..b]
        .iter()
        .zip(&trace.im[a..b])
        .enumerate()
        .filter(|(i, _)| (i + a) as f64 * trace.df >= 0.1 || hz[1] <= 0.1)
        .map(|(_, (&r, &im))| r.hypot(im))
        .fold(1e-18, f64::max);
    let step = (b - a).div_ceil(160);
    (a..b)
        .step_by(step)
        .map(|start| {
            let j = (start..(start + step).min(b))
                .max_by(|&j, &k| {
                    trace.re[j]
                        .hypot(trace.im[j])
                        .total_cmp(&trace.re[k].hypot(trace.im[k]))
                })
                .unwrap();
            [
                (trace.re[j] / max).clamp(-1., 1.) as f32,
                (trace.im[j] / max).clamp(-1., 1.) as f32,
            ]
        })
        .collect()
}
pub(super) fn paint_preview(p: &Painter, paper: Rect, page: &Page, doc: &Document) {
    let r = paper.shrink2(vec2(7., 10.));
    for i in 0..=14 {
        let grid = Stroke::new(0.45_f32, Color32::from_gray(220));
        p.vline(r.left() + r.width() * i as f32 / 14., r.y_range(), grid);
        if i <= 8 {
            p.hline(r.x_range(), r.top() + r.height() * i as f32 / 8., grid);
        }
    }
    let plot = p.with_clip_rect(r.intersect(p.clip_rect()));
    let mode = page.view.mode(page.stack);
    let order = page
        .view
        .order(page.paths.len(), page.view.focus, mode == StackMode::Active);
    let mut files = vec![];
    for trace in order {
        let k = trace;
        if files.last() != Some(&k) {
            files.push(k);
        }
    }
    let n = files.len();
    let phase = |i: usize, n: usize| {
        (doc.angle(
            doc.hz[0] + (doc.hz[1] - doc.hz[0]) * i as f64 / n.saturating_sub(1).max(1) as f64,
        ) as f32)
            .sin_cos()
    };
    let separate = mode == StackMode::Stacked && n > 1;
    let style = &page.view.style;
    let gain_for = |path: &PathBuf| {
        doc.lib
            .items
            .get(path)
            .and_then(|r| r.gain)
            .unwrap_or_else(|| style.gain(&path.to_string_lossy()))
    };
    let mut extents = [0., n.saturating_sub(1) as f64];
    if separate && style.fit_edges {
        for (k, &source) in files.iter().enumerate() {
            let gain = gain_for(&page.paths[source]);
            let (lo, hi) = if doc.tab == "fft_amp" {
                (-0.39, 0.8 * gain - 0.39)
            } else {
                (-0.46 * gain, 0.46 * gain)
            };
            extents[0] = extents[0].min(k as f64 + lo);
            extents[1] = extents[1].max(k as f64 + hi);
        }
    }
    let layout = style.layout(r, n, extents);
    for (k, &source) in files.iter().enumerate() {
        let path = &page.paths[source];
        let phase = |i: usize, n: usize| {
            if let Some(r) = doc.lib.items.get(path) {
                let (p, d, f) = r.rotation();
                let hz = r.band[0]
                    + (r.band[1] - r.band[0]) * i as f64 / n.saturating_sub(1).max(1) as f64;
                (((p + 0.36 * d * (hz - f)).to_radians()) as f32).sin_cos()
            } else {
                phase(i, n)
            }
        };
        let Some(data) = doc
            .list
            .iter()
            .find(|e| &e.path == path)
            .map(|e| &e.thumbnail)
        else {
            continue;
        };
        if data.len() < 2 {
            continue;
        }
        if page.matrix || mode == StackMode::Bitmap {
            let dy = r.height() / n as f32;
            let dx = r.width() / data.len() as f32;
            for (j, v) in data.iter().enumerate() {
                let (sin, cos) = phase(j, data.len());
                let value = if doc.tab == "fft_amp" {
                    v[0].hypot(v[1])
                } else {
                    v[0] * cos - v[1] * sin
                };
                let a = value.abs().min(1.).sqrt();
                plot.rect_filled(
                    Rect::from_min_size(
                        pos2(r.left() + j as f32 * dx, r.bottom() - (k + 1) as f32 * dy),
                        vec2(dx + 0.2, dy),
                    ),
                    0.,
                    (if value >= 0. {
                        Color32::from_rgb(180, 18, 24)
                    } else {
                        color(0)
                    })
                    .gamma_multiply(a),
                );
            }
            continue;
        }
        let band = if separate { layout.row(k) } else { r };
        let height = band.height();
        let base = band.center().y;
        let gain = gain_for(path) as f32;
        let plot = if separate && style.clip {
            plot.with_clip_rect(band.intersect(plot.clip_rect()))
        } else {
            plot.clone()
        };
        let pts = data
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let (sin, cos) = phase(i, data.len());
                let y = if doc.tab == "fft_amp" {
                    v[0].hypot(v[1])
                } else {
                    v[0] * cos - v[1] * sin
                };
                let y = if doc.tab == "fft_amp" {
                    base + height * (0.39 - 0.8 * y * gain)
                } else {
                    base - height * 0.46 * y * gain
                };
                pos2(
                    band.left() + i as f32 / (data.len() - 1) as f32 * band.width(),
                    y,
                )
            })
            .collect::<Vec<_>>();
        plot.add(Shape::line(
            pts,
            Stroke::new(
                0.95_f32,
                doc.lib
                    .items
                    .get(path)
                    .and_then(|s| s.ink)
                    .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                    .unwrap_or_else(|| color(source)),
            ),
        ));
    }
    let y = paper.bottom() - 7.;
    p.hline(r.x_range(), y, Stroke::new(0.6_f32, Color32::GRAY));
    for i in 0..=10 {
        p.vline(
            r.left() + r.width() * i as f32 / 10.,
            y..=y + 2.,
            Stroke::new(0.5_f32, Color32::GRAY),
        );
    }
}

impl Viewer {
    pub fn add_series(&mut self, paths: &[PathBuf], title: String) {
        self.pages = Navigation::default();
        let index = self
            .doc
            .pages
            .iter()
            .position(|p| p.paths == paths && p.title.as_ref() == Some(&title))
            .unwrap_or_else(|| {
                self.doc.pages.push(Page {
                    pins: vec![],
                    view: Default::default(),
                    matrix: false,
                    title: Some(title),
                    paths: paths.to_vec(),
                    stack: true,
                });
                self.doc.pages.len() - 1
            });
        self.pages.mark(index, false, false);
        self.pages.scroll = Some(index);
        self.doc.active = Some(index);
        self.doc.stack = self.doc.pages[index].stack;
    }
    #[cfg(test)]
    pub fn add_pages(&mut self, paths: &[PathBuf]) {
        self.pages = Navigation::default();
        for path in paths {
            let i = self
                .doc
                .pages
                .iter()
                .position(|p| p.paths.as_slice() == std::slice::from_ref(path))
                .unwrap_or_else(|| {
                    self.doc.pages.push(Page {
                        pins: vec![],
                        view: Default::default(),
                        matrix: false,
                        title: None,
                        paths: vec![path.clone()],
                        stack: true,
                    });
                    self.doc.pages.len() - 1
                });
            self.pages.marked.insert(i);
        }
        let first = self.pages.marked.first().copied();
        self.doc.active = first;
        self.pages.anchor = first;
        self.pages.scroll = first;
        self.pages.after_import = first;
    }
    pub fn refresh_thumbnails(&mut self) {
        if self.doc.lab.math.kind != "Original" {
            return;
        }
        let n = if self.doc.lib.items.is_empty() {
            self.doc.nkeys()
        } else {
            1
        };
        for (e, signals) in self
            .doc
            .list
            .iter_mut()
            .filter(|e| e.selected)
            .zip(self.traces.chunks(n))
        {
            e.thumbnail = thumbnail(&signals[0], self.doc.hz)
        }
    }
    fn paths_for_marked(&self) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        for i in &self.pages.marked {
            if let Some(page) = self.doc.pages.get(*i) {
                for path in &page.paths {
                    if !paths.contains(path) {
                        paths.push(path.clone())
                    }
                }
            }
        }
        paths
    }
    pub fn activate(&mut self, i: usize, command: bool, shift: bool) {
        if i >= self.doc.pages.len() {
            return;
        }
        if self.doc.active != Some(i) {
            self.session.auto_plot = false;
            self.snapshot_result();
        }
        self.pages.after_import = None;
        self.pages.mark(i, command, shift);
        let active = if self.pages.marked.contains(&i) {
            i
        } else {
            *self.pages.marked.first().unwrap()
        };
        self.doc.active = Some(active);
        self.zoom = self.doc.pages[active]
            .view
            .intensity
            .unwrap_or(1.)
            .clamp(0.02, 1e6);
        self.pages.scroll = Some(active);
        // Marking pages chooses inputs for Stack Items. Keep the current
        // spectrum on screen until the user actually combines the pages.
        let paths = self.doc.pages[active].paths.clone();
        let same = self.doc.selected().map(|e| &e.path).eq(paths.iter());
        for e in &mut self.doc.list {
            e.selected = paths.contains(&e.path)
        }
        if paths.len() > 1 {
            self.doc.stack = self.doc.pages[active].stack
        }
        self.expanded = false;
        self.active_trace = self.doc.pages[active]
            .view
            .focus
            .min(self.traces.len().saturating_sub(1));
        if self.matrix() && self.mode != Mode::View {
            self.set_mode(Mode::View);
        }
        if !same {
            self.session.handle = None;
            self.session.cross = None;
            self.session.cursor.clear();
            self.drag = None;
            self.doc.restore_controls(self.active_trace);
            self.reload()
        }
    }
    pub fn matrix(&self) -> bool {
        self.pages.marked.len() == 1
            && self
                .doc
                .active
                .and_then(|i| self.doc.pages.get(i))
                .is_some_and(|p| p.matrix)
    }
    pub fn set_matrix(&mut self, enabled: bool) {
        if let Some(p) = &mut self.session.pending {
            p.map = enabled;
            return;
        }
        if self.pages.marked.len() != 1 {
            return;
        }
        let Some(p) = self.doc.active.and_then(|i| self.doc.pages.get_mut(i)) else {
            return;
        };
        if p.paths.len() < 2 {
            return;
        }
        p.matrix = enabled;
        p.view = Default::default();
        self.active_trace = 0;
        p.stack = true;
        self.doc.stack = true;
        self.zoom = 1.;
        self.pan = 0.;
        if enabled && self.mode != Mode::View {
            self.set_mode(Mode::View);
        }
        self.status = format!(
            "{} traces  ·  {}",
            self.traces.len(),
            if enabled {
                "2D series — Choose Convert to spectra"
            } else {
                "1D stack"
            }
        );
    }
    pub fn select_pages(&mut self) {
        if !self.doc.lib.items.is_empty() {
            let ids: Vec<_> = self.doc.list.iter().map(|e| e.path.clone()).collect();
            self.select_ids(&ids);
            return;
        }
        if !self.doc.pages.is_empty() {
            self.pages.anchor = Some(0);
            self.activate(self.doc.pages.len() - 1, false, true)
        }
    }
    pub fn compare(&mut self, stack: bool) {
        if self.matrix() {
            self.status = "Choose 2D to 1D Stack first".into();
            return;
        }
        if self.stacked_page() {
            self.set_display(if stack {
                StackMode::Stacked
            } else {
                StackMode::Superimposed
            });
            return;
        }
        if self.pages.marked.iter().any(|&i| self.doc.pages[i].matrix) {
            self.status = "Convert each 2D series before combining pages".into();
            return;
        }
        let marked = self.paths_for_marked();
        let paths: Vec<_> = self
            .doc
            .list
            .iter()
            .filter(|e| marked.contains(&e.path))
            .map(|e| e.path.clone())
            .collect();
        if paths.len() < 2 {
            return;
        }
        self.doc.stack = stack;
        let page = self
            .doc
            .pages
            .iter()
            .position(|p| !p.matrix && p.paths == paths)
            .unwrap_or_else(|| {
                self.doc.pages.push(Page {
                    pins: vec![],
                    view: Default::default(),
                    matrix: false,
                    paths,
                    stack,
                    title: None,
                });
                self.doc.pages.len() - 1
            });
        self.activate(page, false, false);
        self.set_display(if stack {
            StackMode::Stacked
        } else {
            StackMode::Superimposed
        });
    }
    pub fn sync_file_order(&mut self) {
        self.pages.after_import = None;
        let mut current = self.doc.active.unwrap_or_default();
        let mut kept = Vec::new();
        for (i, mut page) in self.doc.pages.drain(..).enumerate() {
            let previous = page.paths.clone();
            page.paths
                .retain(|p| self.doc.list.iter().any(|e| e.path == *p));
            page.paths
                .sort_by_key(|path| self.doc.list.iter().position(|e| e.path == *path));
            if page.paths != previous {
                page.remap(&previous);
            }
            if page.paths.len() < 2 {
                page.matrix = false;
            }
            if i == self.doc.active.unwrap_or_default() {
                current = kept.len();
            }
            if !page.paths.is_empty() {
                kept.push(page);
            }
        }
        self.doc.pages = kept;
        self.pages.marked.clear();
        self.doc.active = None;
        if !self.doc.pages.is_empty() {
            self.activate(current.min(self.doc.pages.len() - 1), false, false);
        }
    }
    pub fn delete_pages(&mut self) {
        let first = self.pages.marked.first().copied().unwrap_or(0);
        for i in self.pages.marked.iter().rev() {
            if *i < self.doc.pages.len() {
                self.doc.pages.remove(*i);
            }
        }
        self.doc
            .list
            .retain(|e| self.doc.pages.iter().any(|p| p.paths.contains(&e.path)));
        self.pages.marked.clear();
        self.doc.active = None;
        if self.doc.pages.is_empty() {
            self.reload()
        } else {
            self.activate(first.min(self.doc.pages.len() - 1), false, false);
            self.reload()
        }
    }
    pub fn reorder(&mut self, from: usize, to: usize) {
        if from == to {
            return;
        }
        let item = self.doc.pages.remove(from);
        self.doc.pages.insert(to, item);
        let order: Vec<_> = self
            .doc
            .pages
            .iter()
            .filter(|p| p.paths.len() == 1)
            .map(|p| &p.paths[0])
            .collect();
        self.doc.list.sort_by_key(|e| {
            order
                .iter()
                .position(|p| **p == e.path)
                .unwrap_or(usize::MAX)
        });
        self.sync_file_order();
        self.activate(to, false, false);
        self.reload();
    }
    pub fn show_pages(&mut self, ui: &mut Ui) {
        if !self.doc.lib.items.is_empty() {
            self.library_pages(ui);
            return;
        }
        let count = self.doc.pages.len();
        if count == 0 {
            ui.weak("Open or drop HDF5 files to add pages.");
            return;
        }
        let mut target = None;
        let mut remove = false;
        let mut select_all = false;
        let mut combine = None;
        let mut drop_at = None;
        let active = self.doc.active.unwrap_or(0).min(count - 1);
        if !ui.ctx().wants_keyboard_input()
            && !self.settings
            && !ui.ctx().memory(|m| m.any_popup_open())
        {
            ui.input(|input| {
                let browse_trace = input.modifiers.shift && self.stacked_page();
                for (key, next) in [
                    (Key::ArrowUp, active.saturating_sub(1)),
                    (Key::ArrowDown, (active + 1).min(count - 1)),
                ] {
                    if input.key_pressed(key) && !browse_trace {
                        target = Some((next, false, input.modifiers.shift))
                    }
                }
                select_all |= input.modifiers.command && input.key_pressed(Key::A);
                remove = input.key_pressed(Key::Delete);
            });
        }
        let max_height = ui.available_height().max(70.);
        ScrollArea::vertical()
            .id_salt("pages")
            .auto_shrink([false, false])
            .max_height(max_height)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 5.;
                for (i, page) in self.doc.pages.iter().enumerate() {
                    let w = ui.available_width() - 3.;
                    let (outer, resp) = ui.allocate_exact_size(
                        vec2(w, (w - 18.) / std::f32::consts::SQRT_2 + 29.),
                        Sense::click_and_drag(),
                    );
                    if self.pages.scroll == Some(i) {
                        resp.scroll_to_me(None);
                        self.pages.scroll = None;
                    }
                    if !ui.is_rect_visible(outer) {
                        continue;
                    }
                    let selected = self.pages.marked.contains(&i);
                    let focused = self.doc.active == Some(i);
                    let paper =
                        Rect::from_min_max(outer.min + vec2(9., 22.), outer.max - vec2(9., 7.));
                    let p = ui.painter();
                    if selected || resp.hovered() {
                        p.rect_stroke(
                            outer,
                            0.,
                            Stroke::new(
                                if focused { 1.0_f32 } else { 0.65_f32 },
                                if selected {
                                    Color32::from_gray(88)
                                } else {
                                    Color32::from_gray(160)
                                },
                            ),
                            StrokeKind::Inside,
                        );
                    }
                    p.rect_filled(paper, 0., Color32::WHITE);
                    paint_preview(p, paper, page, &self.doc);
                    p.rect_stroke(
                        paper,
                        0.,
                        Stroke::new(0.65_f32, Color32::from_gray(123)),
                        StrokeKind::Inside,
                    );
                    p.with_clip_rect(outer.shrink(5.).intersect(ui.clip_rect()))
                        .text(
                            outer.min + vec2(9., 5.),
                            Align2::LEFT_TOP,
                            format!("{}. {}", i + 1, page.caption()),
                            FontId::proportional(11.),
                            NAVY,
                        );
                    if resp.clicked() {
                        target = Some(ui.input(|v| (i, v.modifiers.command, v.modifiers.shift)))
                    }
                    if resp.drag_started() {
                        self.pages.drag = Some(i)
                    }
                    if self.pages.drag.is_some()
                        && ui
                            .input(|input| input.pointer.latest_pos())
                            .is_some_and(|p| outer.intersect(ui.clip_rect()).contains(p))
                    {
                        drop_at = Some(i);
                        p.hline(outer.x_range(), outer.top(), Stroke::new(2.0_f32, color(0)));
                    }
                    resp.context_menu(|ui| {
                        if ui.button("Show page").clicked() {
                            target = Some((i, false, false));
                            ui.close_menu()
                        }
                        if ui
                            .add_enabled(
                                selected && self.pages.marked.len() > 1,
                                Button::new("Stack Items"),
                            )
                            .clicked()
                        {
                            combine = Some(true);
                            ui.close_menu()
                        }
                        if ui
                            .add_enabled(
                                selected && self.pages.marked.len() > 1,
                                Button::new("Superimpose Items"),
                            )
                            .clicked()
                        {
                            combine = Some(false);
                            ui.close_menu()
                        }
                        if ui.button("Delete page").clicked() {
                            if !selected {
                                self.pages.mark(i, false, false)
                            }
                            remove = true;
                            ui.close_menu()
                        }
                    });
                    resp.on_hover_text(format!(
                        "{}\nCtrl/Cmd + click to select · drag to reorder or stack",
                        page.paths
                            .iter()
                            .map(|p| p.display().to_string())
                            .collect::<Vec<_>>()
                            .join("\n")
                    ));
                }
            });
        if let Some(from) = self.pages.drag {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            if ui.input(|i| i.pointer.any_released()) {
                self.pages.drag = None;
                let over_canvas = self
                    .pages
                    .canvas
                    .zip(ui.input(|i| i.pointer.latest_pos()))
                    .is_some_and(|(r, p)| r.contains(p));
                if over_canvas {
                    if !self.pages.marked.contains(&from) {
                        self.activate(from, true, false)
                    }
                    combine = Some(true)
                } else if let Some(to) = drop_at {
                    self.reorder(from, to)
                }
            }
        }
        if select_all {
            self.pages.anchor = Some(0);
            self.activate(count - 1, false, true);
        } else if remove {
            self.delete_pages()
        } else if let Some((i, command, shift)) = target {
            self.activate(i, command, shift)
        }
        if let Some(stack) = combine {
            self.compare(stack)
        }
    }
}
#[test]
fn import_multiple_experiments_as_numbered_pages() {
    let mut app = Viewer::new(&Context::default(), vec![]);
    let paths: Vec<_> = (0..80)
        .map(|id| PathBuf::from(format!("trace{id}.h5")))
        .collect();
    app.add_series(&paths, "Experiment A".into());
    assert_eq!(app.doc.pages.len(), 1);
    assert_eq!(app.doc.pages[0].paths.len(), 80);
    assert_eq!(app.doc.active, Some(0));
    app.add_series(&[PathBuf::from("additional.h5")], "Experiment B".into());
    assert_eq!(app.doc.pages.len(), 2);
    assert_eq!(app.doc.active, Some(1));
    assert_eq!(app.doc.pages[1].caption(), "Experiment B");
}

#[test]
fn select_multiple_and_range() {
    let mut nav = Navigation::default();
    nav.mark(1, false, false);
    nav.mark(3, true, false);
    assert_eq!(nav.marked, BTreeSet::from([1, 3]));
    nav.mark(3, true, false);
    assert_eq!(nav.marked, BTreeSet::from([1]));
    nav.mark(0, false, false);
    nav.mark(4, false, true);
    assert_eq!(nav.marked.len(), 5);
}

#[test]
fn pages_compare_reorder_remove_and_restore() {
    let mut app = Viewer::new(&Context::default(), vec![]);
    let paths: Vec<_> = (1..=4)
        .map(|id| PathBuf::from(format!("test_{id}V.h5")))
        .collect();
    app.add_pages(&paths);
    for (i, p) in paths.iter().enumerate() {
        app.doc.list.push(Entry {
            path: p.clone(),
            selected: true,
            x: i as f64 + 1.,
            thumbnail: vec![],
        });
    }
    app.activate(0, false, false);
    assert_eq!(app.doc.selected().count(), 1);
    app.activate(2, true, false);
    assert_eq!(
        app.doc.selected().count(),
        1,
        "marking inputs does not create a stack"
    );
    assert_eq!(app.pages.marked.len(), 2);
    app.compare(true);
    assert_eq!(app.doc.pages.len(), 5);
    assert_eq!(
        app.doc.pages[4].paths,
        vec![paths[0].clone(), paths[2].clone()]
    );
    let seq = app.seq;
    app.compare(false);
    assert_eq!(app.seq, seq, "display switch must not reprocess signals");
    assert!(!app.doc.pages[4].stack);
    app.activate(3, false, false);
    app.activate(4, false, false);
    assert_eq!(app.doc.selected().count(), 2);
    assert!(!app.doc.stack);
    app.delete_pages();
    assert_eq!(app.doc.list.len(), 4);
    app.reorder(3, 0);
    assert_eq!(app.doc.list[0].path, paths[3]);
    let doc: Document = serde_json::from_slice(&serde_json::to_vec(&app.doc).unwrap()).unwrap();
    assert_eq!(doc.pages.len(), 4);
    assert_eq!(doc.pages[0].paths[0], paths[3]);
}

#[test]
fn series_map_requires_conversion_and_preserves_rows_and_page() {
    let mut app = Viewer::new(&Context::default(), vec![]);
    let paths: Vec<_> = (1..=80)
        .map(|i| PathBuf::from(format!("sample_{i}.h5")))
        .collect();
    app.add_series(&paths, "Sweep".into());
    app.doc.list = paths
        .iter()
        .enumerate()
        .map(|(i, p)| Entry {
            path: p.clone(),
            selected: true,
            x: i as f64,
            thumbnail: vec![],
        })
        .collect();
    let seq = app.seq;
    app.set_matrix(true);
    app.compare(false);
    assert!(app.matrix());
    assert!(app.doc.stack);
    let restored: Document =
        serde_json::from_slice(&serde_json::to_vec(&app.doc).unwrap()).unwrap();
    assert!(restored.pages[0].matrix);
    app.set_matrix(false);
    assert!(!app.matrix() && app.doc.stack);
    app.compare(false);
    assert!(!app.doc.pages[0].stack);
    app.compare(true);
    assert!(app.doc.pages[0].stack);
    assert_eq!(app.seq, seq);
    assert_eq!(app.doc.active, Some(0));
    assert_eq!(app.doc.pages.len(), 1);
    assert_eq!(app.doc.pages[0].paths, paths);
    assert_eq!(app.doc.pages[0].caption(), "Sweep");
}

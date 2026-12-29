use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
pub enum StackMode {
    #[default]
    Stacked,
    Superimposed,
    Active,
    Bitmap,
}

impl StackMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active Spectrum",
            Self::Stacked => "Stacked",
            Self::Superimposed => "Superimposed",
            Self::Bitmap => "Bitmap",
        }
    }
}

// Trace indices always address the worker's original order. Only the renderer
// uses the permutation, so peak assignments and the X axis keep their identity.
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StackView {
    pub intensity: Option<f64>,
    pub style: StackStyle,
    pub mode: Option<StackMode>,
    pub focus: usize,
    pub reversed: bool,
    pub picked: BTreeSet<usize>,
    pub hidden: BTreeSet<usize>,
}

impl StackView {
    pub fn mode(&self, stack: bool) -> StackMode {
        self.mode.unwrap_or(if stack {
            StackMode::Stacked
        } else {
            StackMode::Superimposed
        })
    }
    pub fn order(&self, count: usize, active: usize, solo: bool) -> Vec<usize> {
        if count == 0 {
            return vec![];
        }
        if solo {
            return vec![active.min(count - 1)];
        }
        let mut order: Vec<_> = (0..count).filter(|i| !self.hidden.contains(i)).collect();
        if order.is_empty() {
            order.extend(0..count);
        }
        if self.reversed {
            order.reverse();
        }
        order
    }
}

impl Viewer {
    pub fn stacked_page(&self) -> bool {
        self.pages.marked.len() == 1
            && self
                .doc
                .active
                .and_then(|i| self.doc.pages.get(i))
                .is_some_and(|p| !p.matrix && (p.paths.len() > 1 || self.traces.len() > 1))
    }

    pub fn stack_view(&self) -> StackView {
        if self.stacked_page() {
            return self.doc.pages[self.doc.active.unwrap()].view.clone();
        }
        StackView::default()
    }

    pub fn set_display(&mut self, mode: StackMode) {
        if !self.stacked_page() {
            return;
        }
        let page = &mut self.doc.pages[self.doc.active.unwrap()];
        if matches!(mode, StackMode::Stacked | StackMode::Superimposed) {
            page.stack = mode == StackMode::Stacked;
            self.doc.stack = page.stack;
            page.view.mode = None;
        } else {
            page.view.mode = Some(mode);
        }
        self.expanded = false;
        self.status = format!("{}  ·  {} traces", mode.label(), self.traces.len());
    }

    pub fn select_one(&mut self, i: usize) {
        if !self.stacked_page() || i >= self.traces.len() {
            return;
        }
        self.scope = None;
        self.doc.pages[self.doc.active.unwrap()].view.picked = BTreeSet::from([i]);
        self.focus_trace(i, false, false);
        if self.mode != Mode::View {
            self.measure(false);
        }
    }

    pub fn target_label(&self) -> String {
        let v = self.stack_view();
        if self.stacked_page() && v.picked.len() == 1 {
            "Selected trace only".into()
        } else if self.stacked_page() && v.picked.is_empty() {
            if v.hidden.is_empty() {
                format!("All {} traces", self.traces.len())
            } else {
                format!("{} visible traces", self.target_ids().len())
            }
        } else {
            let n = self.target_ids().len().max(1);
            if n == 1 {
                "1 trace".into()
            } else {
                format!("{n} traces")
            }
        }
    }

    pub fn focus_trace(&mut self, i: usize, toggle: bool, range: bool) {
        if i >= self.traces.len() {
            return;
        }
        if self.stacked_page() {
            let view = &mut self.doc.pages[self.doc.active.unwrap()].view;
            view.hidden.remove(&i);
            if range {
                let range = self.active_trace.min(i)..=self.active_trace.max(i);
                view.picked
                    .extend(range.filter(|j| !view.hidden.contains(j)));
            } else if toggle {
                if !view.picked.insert(i) {
                    view.picked.remove(&i);
                }
            } else if self.tool == "Pointer"
                && view.picked.len() == 1
                && view.picked.contains(&self.active_trace)
            {
                view.picked = BTreeSet::from([i]);
            }
            view.focus = i;
        }
        self.active_trace = i;
        if toggle || range {
            self.scope = None;
        }
        self.sync_focus();
        if (toggle || range) && self.mode != Mode::View {
            self.measure(false);
        }
        self.status = self.traces[i].label.clone();
    }

    pub fn stack_shortcuts(&mut self, ctx: &Context) {
        if !self.stacked_page()
            || self.settings
            || ctx.wants_keyboard_input()
            || ctx.memory(|m| m.any_popup_open())
        {
            return;
        }
        // Read modifiers from the key event. Shift may already have been
        // released by the time the frame is rendered.
        for (key, step) in [(Key::ArrowUp, 1), (Key::ArrowDown, -1)] {
            if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, key)) {
                self.step_trace(step);
            }
        }
    }

    pub fn step_trace(&mut self, d: isize) {
        let v = self.stack_view();
        let order = v.order(self.traces.len(), self.active_trace, false);
        let pos = order
            .iter()
            .position(|&i| i == self.active_trace)
            .unwrap_or(0);
        if let Some(&next) = order.get(pos.saturating_add_signed(d)) {
            self.focus_trace(next, false, false);
        }
    }

    pub fn process_all(&mut self) {
        if !self.stacked_page() {
            return;
        }
        self.scope = None;
        self.trace_action("Clear Selection");
        self.status = format!("Processing all {} visible spectra", self.target_ids().len());
    }

    pub(super) fn trace_action(&mut self, action: &str) {
        if !self.stacked_page() {
            return;
        }
        let n = self.traces.len();
        let active = self.active_trace;
        let v = &mut self.doc.pages[self.doc.active.unwrap()].view;
        match action {
            "Show All" => v.hidden.clear(),
            "Show Active Only" => v.hidden = (0..n).filter(|&i| i != active).collect(),
            "Show Selected" if !v.picked.is_empty() => {
                v.hidden = (0..n).filter(|i| !v.picked.contains(i)).collect()
            }
            "Invert Shown" if !v.hidden.is_empty() => {
                v.hidden = (0..n).filter(|i| !v.hidden.contains(i)).collect()
            }
            "Select All" => v.picked = (0..n).collect(),
            "Select Active Only" => v.picked = BTreeSet::from([active]),
            "Invert Selection" => v.picked = (0..n).filter(|i| !v.picked.contains(i)).collect(),
            "Clear Selection" => v.picked.clear(),
            "Invert Order" => v.reversed = !v.reversed,
            _ => return,
        }
        if v.hidden.len() >= n {
            v.hidden.clear();
        }
        v.picked.retain(|i| !v.hidden.contains(i));
        if v.hidden.contains(&active) {
            v.focus = (0..n).find(|i| !v.hidden.contains(i)).unwrap_or_default();
            self.active_trace = v.focus;
        }
        self.status = format!(
            "{} shown  ·  {} processing targets",
            n.saturating_sub(v.hidden.len()),
            if v.picked.is_empty() {
                n.saturating_sub(v.hidden.len())
            } else {
                v.picked.len()
            }
        );
        let retarget = action != "Invert Order";
        if retarget {
            self.scope = None;
        }
        self.sync_focus();
        if self.mode != Mode::View && retarget {
            self.measure(false);
        }
    }

    pub fn stack_menu(&mut self, ui: &mut Ui) {
        let v = self.stack_view();
        ui.separator();
        if ui.button("Process all visible spectra").clicked() {
            self.process_all();
            ui.close_menu();
        }
        if ui.button("Select same key").clicked() {
            if let Some(key) = self.doc.record(self.active_trace).map(|s| s.key.clone()) {
                let picked = (0..self.traces.len())
                    .filter(|&j| {
                        !v.hidden.contains(&j) && self.doc.record(j).is_some_and(|r| r.key == key)
                    })
                    .collect();
                self.doc.pages[self.doc.active.unwrap()].view.picked = picked;
                self.scope = None;
                self.sync_focus();
                if self.mode != Mode::View {
                    self.measure(false);
                }
            }
            ui.close_menu();
        }
        for action in [
            "Select All",
            "Select Active Only",
            "Invert Selection",
            "Show All",
            "Show Active Only",
            "Show Selected",
            "Invert Shown",
            "Invert Order",
        ] {
            if action == "Show All" {
                ui.separator();
            }
            let enabled = match action {
                "Show Selected" => !v.picked.is_empty(),
                "Show All" | "Invert Shown" => !v.hidden.is_empty(),
                _ => true,
            };
            if ui
                .add_enabled(enabled, Button::new(action).frame(false))
                .clicked()
            {
                self.trace_action(action);
                ui.close_menu();
            }
        }
    }

    pub fn stack_pointer(&self) -> bool {
        self.tool == "Pointer"
            && self.stacked_page()
            && !self.studio.pick
            && self.studio.edit_peak.is_none()
            && self.stack_view().mode(self.doc.stack) != StackMode::Bitmap
    }

    pub fn margin_click(&mut self, mods: Modifiers) {
        if mods.is_none()
            && self.stack_pointer()
            && (!self.stack_view().picked.is_empty() || self.scope.is_some())
        {
            self.process_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_shift_press_steps_trace_without_navigating_pages() {
        let ctx = Context::default();
        let mut app = Viewer::new(&ctx, vec![]);
        app.add_series(&["a.h5".into(), "b.h5".into()], "Sweep".into());
        app.traces = vec![Trace::default(), Trace::default()];
        let input = RawInput {
            events: vec![Event::Key {
                key: Key::ArrowUp,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::SHIFT,
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            app.stack_shortcuts(ctx);
            assert!(!ctx.input(|i| i.key_pressed(Key::ArrowUp)));
        });
        assert_eq!(app.active_trace, 1);
        assert_eq!(app.doc.active, Some(0));
    }

    #[test]
    fn default_processing_and_shift_selection_skip_hidden_spectra() {
        let mut v = Viewer::new(&Context::default(), vec![]);
        v.finish_import(
            json!({"catalog":[
                {"path":"one.h5","key":"X"},{"path":"two.h5","key":"X"},
                {"path":"three.h5","key":"X"},{"path":"four.h5","key":"X"}
            ]}),
            Some("Stack".into()),
            false,
            None,
        );
        v.traces = (0..4).map(|_| Trace::default()).collect();
        v.select_one(0);
        v.focus_trace(2, true, false);
        v.focus_trace(3, true, false);
        v.trace_action("Show Selected");
        v.select_one(0);
        v.focus_trace(2, false, true);
        assert_eq!(v.subset(), vec![0, 2]);
        v.focus_trace(3, false, true);
        assert_eq!(v.subset(), vec![0, 2, 3]);
        v.process_all();
        assert!(v.stack_view().picked.is_empty());
        assert_eq!(v.target_ids().len(), 3);
        assert_eq!(v.subset(), vec![0, 2, 3]);
        v.doc.phase = 55.;
        v.write_phase();
        assert_eq!(v.doc.record(1).unwrap().phase, 0.);
        for i in [0, 2, 3] {
            assert_eq!(v.doc.record(i).unwrap().phase, 55.);
        }
        v.trace_action("Show All");
        assert_eq!(v.target_ids().len(), 4);
    }
    #[test]
    fn display_is_independent_of_measurement_order() {
        let mut app = Viewer::new(&Context::default(), vec![]);
        let paths: Vec<_> = (0..8).map(|i| PathBuf::from(format!("{i}.h5"))).collect();
        app.add_series(&paths, "Series".into());
        app.traces = (0..8).map(|_| Trace::default()).collect();
        app.rows = (0..8).map(|i| json!({"index":i})).collect();
        let before = app.rows.clone();
        let seq = app.seq;
        app.set_matrix(true);
        assert!(!app.stacked_page());
        app.set_display(StackMode::Superimposed);
        assert!(app.matrix());
        app.set_matrix(false);
        assert!(app.stacked_page());
        app.focus_trace(1, true, false);
        app.focus_trace(4, true, false);
        app.trace_action("Show Selected");
        app.trace_action("Invert Order");
        assert_eq!(app.stack_view().order(8, 4, false), vec![4, 1]);
        app.set_display(StackMode::Active);
        app.step_trace(1);
        assert_eq!(app.active_trace, 1);
        app.set_display(StackMode::Superimposed);
        assert!(!app.doc.stack);
        app.set_display(StackMode::Bitmap);
        assert!(!app.matrix());
        let d: Document = serde_json::from_slice(&serde_json::to_vec(&app.doc).unwrap()).unwrap();
        assert_eq!(d.pages[0].view.mode(d.stack), StackMode::Bitmap);
        assert_eq!(d.pages[0].view.order(8, 1, false), vec![4, 1]);
        app.trace_action("Show All");
        app.set_display(StackMode::Stacked);
        assert_eq!(app.stack_view().order(8, 1, false).len(), 8);
        assert_eq!(app.doc.pages.len(), 1);
        assert_eq!(app.doc.pages[0].paths, paths);
        assert_eq!(app.seq, seq);
        assert_eq!(app.rows, before);
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct StackStyle {
    pub top: f32,
    pub bottom: f32,
    pub angle: f32,
    pub clip: bool,
    pub fit_edges: bool,
    pub normalize: bool,
    pub global: bool,
    pub gains: BTreeMap<String, f64>,
    pub secondary: f32,
    pub width: f32,
}
impl Default for StackStyle {
    fn default() -> Self {
        Self {
            top: 5.,
            bottom: 5.,
            angle: 0.,
            clip: false,
            fit_edges: true,
            normalize: false,
            global: false,
            gains: Default::default(),
            secondary: 0.5,
            width: 2.,
        }
    }
}

impl Document {
    pub fn gain_key(&self, i: usize) -> String {
        if let Some(e) = self.selected().nth(i) {
            return e.path.to_string_lossy().to_string();
        }
        format!(
            "{}:{}:{}",
            self.lab.math.kind,
            i / self.nkeys(),
            self.key_name(i)
        )
    }
}
impl StackStyle {
    pub fn gain(&self, key: &str) -> f64 {
        self.gains.get(key).copied().unwrap_or(1.).clamp(0.01, 100.)
    }
    pub fn factor(&self, key: &str, peak: f64, reference: f64) -> f64 {
        let normalization = if self.normalize && peak > 0. && reference > 0. {
            reference / peak
        } else {
            1.
        };
        self.gain(key) * normalization
    }

    // Extrema are measured in row pitches, positive upward from row zero.
    // Keep the requested baseline margins unless a visible peak needs more room.
    pub fn layout(&self, paper: Rect, count: usize, extents: Range) -> StackLayout {
        let last = count.saturating_sub(1).max(1) as f64;
        let h = paper.height() as f64;
        let top = h * self.top.clamp(0., 45.) as f64 / 100.;
        let bottom = h * self.bottom.clamp(0., 45.) as f64 / 100.;
        let mut pitch = (h - top - bottom) / last;
        let mut base = h - bottom;
        if self.fit_edges {
            let below = (-extents[0]).max(0.);
            let above = (extents[1] - last).max(0.);
            let pad = (h * 0.02).clamp(0., 6.);
            // Solve for the largest common pitch satisfying both the baseline
            // margins and both outermost data points, including interior rows.
            pitch = pitch
                .min((h - top - pad) / (last + below))
                .min((h - bottom - pad) / (last + above))
                .min((h - 2. * pad) / (last + above + below));
            let lower = (top + last * pitch).max(pad + (last + above) * pitch);
            let upper = (h - bottom).min(h - pad - below * pitch);
            base = (lower + upper) * 0.5;
        }
        let pitch = pitch as f32;
        let bottom = paper.top() + base as f32;
        let n = count.max(1) as f32;
        let drift = (self.angle.clamp(-45., 45.).to_radians().tan() * pitch * (n - 1.))
            .clamp(-paper.width() * 0.45, paper.width() * 0.45);
        StackLayout {
            left: paper.left() + (-drift).max(0.),
            width: paper.width() - drift.abs(),
            step: drift / last as f32,
            bottom,
            pitch,
        }
    }
}
pub struct StackLayout {
    left: f32,
    width: f32,
    step: f32,
    bottom: f32,
    pitch: f32,
}
impl StackLayout {
    pub fn row(&self, rank: usize) -> Rect {
        Rect::from_min_size(
            pos2(
                self.left + self.step * rank as f32,
                self.bottom - (rank as f32 + 0.5) * self.pitch,
            ),
            vec2(self.width, self.pitch),
        )
    }
}

impl Viewer {
    pub fn stack_dialogs(&mut self, ctx: &Context) {
        if !self.stacked_page()
            || self.expanded
            || (self.export_image.is_some() && self.render_check.is_none())
        {
            return;
        }
        let page = self.doc.active.unwrap();
        if self.pages.options {
            let style = &mut self.doc.pages[page].view.style;
            Window::new("Stack Options").open(&mut self.pages.options)
                .default_pos(pos2(24.,185.)).resizable(false).collapsible(false).show(ctx,|ui|{
                ui.spacing_mut().slider_width=126.;
                ui.strong("Stacked");
                Grid::new("layout").show(ui,|ui|{
                    for (label,v) in [("Top margin",&mut style.top),("Bottom margin",&mut style.bottom)] {
                        ui.label(label);
                        ui.add(Slider::new(v,0.0..=45.).step_by(0.5).suffix("%"));
                        ui.end_row();
                    }
                    ui.label("Stacked angle");
                    ui.add(Slider::new(&mut style.angle,-45.0..=45.).step_by(1.).suffix("°"));
                    ui.end_row();
                });
                ui.checkbox(&mut style.fit_edges,"Auto-fit top and bottom").on_hover_text("Allow more space when peaks extend past the outer margins");
                ui.checkbox(&mut style.clip,"Clipped vertically").on_hover_text("Keep each trace and its fit inside its own row");
                ui.separator();
                ui.strong("Superimposed");
                Grid::new("overlay_layout").show(ui,|ui|{
                    ui.label("Active line width");
                    ui.add(Slider::new(&mut style.width,1.0..=4.).step_by(0.1).suffix("×"));
                    ui.end_row();
                    ui.label("Other traces");
                    ui.add(Slider::new(&mut style.secondary,0.1..=1.).step_by(0.05)).on_hover_text("Opacity of secondary spectra");
                    ui.end_row();
                });
                ui.separator();
                ui.checkbox(&mut style.normalize,"Auto Normalization").on_hover_text("Match the visible peak magnitude of each spectrum before applying individual gains");
                ui.horizontal(|ui|{ui.label("Reference");ui.selectable_value(&mut style.global,false,"Local");ui.selectable_value(&mut style.global,true,"Global");});
                if ui.button("Reset layout").clicked(){
                    *style=StackStyle{normalize:style.normalize,gains:std::mem::take(&mut style.gains),..Default::default()};
                }
            });
        }
        if self.pages.adjust && self.active_trace < self.traces.len() {
            let mut open = true;
            Window::new("Adjust Stacked Items")
                .open(&mut open)
                .default_pos(pos2(24., 210.))
                .resizable(false)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.set_width(270.);
                    ui.horizontal(|ui| {
                        if ui.button("Previous").clicked() {
                            self.step_trace(-1)
                        }
                        ui.strong(format!("{} / {}", self.active_trace + 1, self.traces.len()));
                        if ui.button("Next").clicked() {
                            self.step_trace(1)
                        }
                    });
                    let i = self.active_trace;
                    let label = &self.traces[i].label;
                    ui.add(Label::new(label).truncate()).on_hover_text(label);
                    ui.horizontal(|ui| {
                        ui.strong(format!("Trace {}", i + 1));
                        let phase = ui
                            .button("Phase…")
                            .on_hover_text("Adjust P0 and P1 for this trace only")
                            .clicked();
                        let process = ui
                            .add_enabled(!self.settings, Button::new("Processing…"))
                            .on_hover_text("Process this trace only")
                            .clicked();
                        if phase || process {
                            self.pointer_tool();
                            self.select_one(i);
                            self.pages.adjust = false;
                            if phase {
                                self.phase_panel = false;
                                self.toggle_phase();
                            } else {
                                self.open_settings(0);
                            }
                        }
                    });
                    let key = self.doc.gain_key(i);
                    let saved_gain = self.doc.record(i).and_then(|r| r.gain);
                    let style = &mut self.doc.pages[page].view.style;
                    ui.separator();
                    ui.strong("Display gain");
                    let mut gain = saved_gain.unwrap_or_else(|| style.gain(&key));
                    ui.spacing_mut().slider_width = 180.;
                    ui.add(
                        Slider::new(&mut gain, 0.01..=100.)
                            .logarithmic(true)
                            .suffix("×")
                            .fixed_decimals(2),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("÷ 2").clicked() {
                            gain /= 2.
                        }
                        if ui.button("× 2").clicked() {
                            gain *= 2.
                        }
                        if ui.button("Reset trace").clicked() {
                            gain = 1.
                        }
                    });
                    gain = gain.clamp(0.01, 100.);
                    if gain == 1. {
                        style.gains.remove(&key);
                    } else {
                        style.gains.insert(key, gain);
                    }
                    ui.small(if style.normalize {
                        "Applied after automatic normalization."
                    } else {
                        "Click a trace to adjust its height."
                    });
                    if let Some(r) = self.doc.record_mut(i) {
                        r.gain = Some(gain);
                    }
                    ui.small("Display gain leaves measurements unchanged.");
                    if let Some(r) = self.doc.record(i) {
                        let mut shift = r.shift;
                        let mut factor = r.factor;
                        ui.separator();
                        ui.strong("Quantitative correction");
                        ui.small("Applies to this spectrum and its measurements.");
                        let draft = ui.make_persistent_id(("adjust", self.doc.gain_key(i)));
                        let pending = ui.data(|d| d.get_temp::<(f64, f64)>(draft));
                        if let Some((a, b)) = pending {
                            shift = a;
                            factor = b;
                        }
                        ui.horizontal(|ui| {
                            ui.label("Shift");
                            ui.add(
                                DragValue::new(&mut shift)
                                    .speed(0.0001)
                                    .suffix(" Hz")
                                    .max_decimals(7),
                            );
                        });
                        ui.horizontal(|ui| {
                            ui.label("Intensity");
                            ui.add(
                                DragValue::new(&mut factor)
                                    .speed(0.01)
                                    .range(0.00001..=1e5)
                                    .suffix("×"),
                            );
                        });
                        ui.data_mut(|d| d.insert_temp(draft, (shift, factor)));
                        let mut apply = false;
                        ui.horizontal(|ui| {
                            apply = ui.button("Apply to trace").clicked();
                            if ui.button("Reset both").clicked() {
                                shift = 0.;
                                factor = 1.;
                                apply = true;
                            }
                        });
                        if apply {
                            ui.data_mut(|d| d.remove::<(f64, f64)>(draft));
                            self.snapshot_result();
                            if let Some(r) = self.doc.record_mut(i) {
                                r.shift = shift;
                                r.factor = factor;
                            }
                            self.reload();
                        }
                    }
                });
            self.pages.adjust &= open;
        }
    }
}

#[cfg(test)]
mod display_tests {
    use super::*;
    #[test]
    fn wheel_changes_peak_height_without_moving_rows_or_editing_samples() {
        let ctx = Context::default();
        let mut app = Viewer::new(&ctx, vec![]);
        app.add_series(&["a.h5".into(), "b.h5".into()], "Sweep".into());
        app.doc.tab = "fft_real".into();
        app.doc.stack = true;
        app.traces = (0..2)
            .map(|_| Trace {
                nf: 4,
                df: 1.,
                re: vec![0., 1., 0., 0.],
                im: vec![0.; 4],
                ..Default::default()
            })
            .collect();
        // Fixed-margin mode intentionally keeps the baselines stationary.
        app.doc.pages[0].view.style.fit_edges = false;
        let mut render = |wheel: f32| {
            let mut events = vec![Event::PointerMoved(pos2(320., 220.))];
            if wheel != 0. {
                events.push(Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., wheel),
                    modifiers: Modifiers::NONE,
                });
            }
            let output = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| app.spectrum(ui));
                },
            );
            output
                .shapes
                .into_iter()
                .filter_map(|s| match s.shape {
                    Shape::Path(p) if p.points.len() == 4 => Some((p.points[0].y, p.points[1].y)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let before = render(0.);
        render(100.);
        let after = render(0.);
        assert_eq!(before.len(), 2);
        assert_eq!(after.len(), 2);
        for ((base, peak), (new_base, new_peak)) in before.into_iter().zip(after) {
            assert_eq!(base, new_base);
            assert!((new_peak - base).abs() > (peak - base).abs());
        }
        assert_eq!(app.traces[0].re, vec![0., 1., 0., 0.]);
        assert_eq!(app.active_trace, 0);
    }
    #[test]
    fn auto_fit_handles_signed_peaks_and_respects_fixed_margins() {
        let mut style: StackStyle = serde_json::from_str("{}").unwrap();
        assert!(style.fit_edges);
        let paper = Rect::from_min_size(pos2(40., 27.), vec2(800., 400.));
        for n in [2, 3, 8, 64] {
            for [lo, hi] in [
                [-0.45, n as f64 - 0.55],
                [-3., n as f64 + 5.],
                [0., n as f64 + 0.9],
                [-8., n as f64 - 1.],
            ] {
                let l = style.layout(paper, n, [lo, hi]);
                assert!(l.pitch > 0.);
                assert!(l.bottom - lo as f32 * l.pitch <= paper.bottom() - 5.99);
                assert!(l.bottom - hi as f32 * l.pitch >= paper.top() + 5.99);
                assert!(l.row(0).center().y <= paper.bottom() - 19.99);
                assert!(l.row(n - 1).center().y >= paper.top() + 19.99);
            }
        }
        style.fit_edges = false;
        assert_eq!(style.layout(paper, 2, [-10., 6.]).pitch, 360.);
    }
    #[test]
    fn layout_is_independent_of_gain() {
        let mut s = StackStyle::default();
        let r = Rect::from_min_size(Pos2::ZERO, vec2(800., 400.));
        assert_eq!(s.layout(r, 8, [0., 7.]).row(0).center().y, 380.);
        assert!((s.layout(r, 8, [0., 7.]).row(7).center().y - 20.).abs() < 0.001);
        let before = s.layout(r, 8, [0., 7.]).row(2);
        s.gains.insert("x".into(), 12.);
        s.normalize = true;
        s.clip = true;
        assert_eq!(s.layout(r, 8, [0., 7.]).row(2), before);
        s.angle = -25.;
        assert!(s.layout(r, 8, [0., 7.]).row(0).left() > s.layout(r, 8, [0., 7.]).row(7).left());
        assert_eq!(s.layout(r, 8, [0., 7.]).row(2).y_range(), before.y_range());
    }
    #[test]
    fn factors_normalize_then_apply_individual_gain() {
        let mut view: StackView = serde_json::from_str("{}").unwrap();
        assert_eq!(view.style.factor("a", 2., 8.), 1.);
        view.style.normalize = true;
        view.style.gains.insert("a".into(), 1.5);
        let restored: StackView =
            serde_json::from_str(&serde_json::to_string(&view).unwrap()).unwrap();
        let s = restored.style;
        assert_eq!(s.factor("a", 2., 8.), 6.);
        assert_eq!(s.factor("b", 4., 8.), 2.);
        assert_eq!(s.factor("c", 0., 8.), 1.);
    }
}

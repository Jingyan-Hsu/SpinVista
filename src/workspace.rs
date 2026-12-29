use super::*;
const PROCESS: &[&str] = &[
    "Processing",
    "Windows",
    "P0 / P1",
    "Arithmetic",
    "Templates",
];
const ANALYZE: &[&str] = &[
    "Integral",
    "SNR",
    "Track peaks",
    "Fit",
    "Global fit",
    "",
    "Analysis plot",
    "View",
];
const TABS: [&str; 6] = ["File", "Home", "View", "Process", "Analyze", "Stacked"];
const RAIL: &[&[&str]] = &[
    &["Pointer", "Zoom", "Pan", "Crosshair"],
    &["Zoom out", "Full"],
    &["Increase", "Decrease", "Reset"],
    &["Previous page", "Next page", "Library"],
];
type Group = (&'static str, &'static [&'static str]);
const PROJECT: Group = ("Project", &["Open files", "Save project"]);
const SIGNAL: Group = (
    "Spectrum",
    &["Time", "FFT amplitude", "FFT real", "P0 / P1"],
);
const MEASURE: Group = ("Measure", &["Integral", "SNR", "Track peaks"]);
const OUTPUT: Group = ("Results", &["Analysis plot", "Export CSV"]);
fn groups(tab: &str, stack: bool, matrix: bool) -> &'static [Group] {
    match tab {
        "File" => &[
            (
                "Import",
                &["Open files", "Folder", "Open as series", "2D series"],
            ),
            (
                "Project",
                &["Manage files", "Virtual keys", "Save project", "Select all"],
            ),
            ("Export", &["Export PNG", "Export CSV"]),
        ],
        "View" => &[
            SIGNAL,
            (
                "Range",
                &["Manual zoom", "Previous zoom", "Next zoom", "Full"],
            ),
            ("Panels", &["Library", "Inspector", "Table", "Display"]),
        ],
        "Process" => &[
            SIGNAL,
            ("Preparation", &["Processing", "Windows", "Arithmetic"]),
            ("Presets", &["Templates"]),
        ],
        "Analyze" => &[
            PROJECT,
            SIGNAL,
            MEASURE,
            ("Peak fitting", &["Fit", "Global fit"]),
            OUTPUT,
            ("Mode", &["View"]),
        ],
        "Stacked" if matrix => &[("Series", &["2D to 1D Stack"])],
        "Stacked" if stack => &[
            (
                "Layout",
                &["Stack Options", "Adjust Stacked Items", "2D map"],
            ),
            ("Intensity", &["Auto Normalization", "Reset gains"]),
            (
                "Traces",
                &[
                    "Invert Order",
                    "Show Active Only",
                    "Show All",
                    "Clear Selection",
                ],
            ),
            OUTPUT,
        ],
        "Stacked" => &[(
            "Combine selected spectra",
            &["Stack", "Overlay", "Select all"],
        )],
        _ => &[
            PROJECT,
            SIGNAL,
            MEASURE,
            ("Peak fitting", &["Fit", "Global fit"]),
            OUTPUT,
        ],
    }
}
fn caption(name: &str) -> &str {
    match name {
        "Open files" => "Open",
        "Save project" => "Save",
        "FFT amplitude" => "Magnitude",
        "FFT real" => "Real",
        "P0 / P1" => "Phase",
        "Track peaks" => "Track",
        "Global fit" => "Joint fit",
        "Windows" => "Apodization",
        "Analysis plot" => "Plots",
        "Export CSV" => "CSV",
        "Export PNG" => "PNG",
        "View" => "End",
        "Open as series" => "Series",
        "2D series" => "2D series",
        "Manage files" => "Files",
        "Virtual keys" => "Virtual",
        "Previous zoom" => "Back",
        "Next zoom" => "Forward",
        "Manual zoom" => "Range",
        "Full" => "Fit view",
        "Stack Options" => "Settings",
        "Adjust Stacked Items" => "Adjust",
        "Auto Normalization" => "Normalize",
        "Reset gains" => "Reset",
        "2D to 1D Stack" => "Convert",
        "Processing" => "Prepare",
        "Invert Order" => "Reverse",
        "Show Active Only" => "Isolate",
        "Show All" => "Show all",
        "Clear Selection" => "Deselect",
        "Library" => "Spectra",
        "Table" => "Results",
        _ => name,
    }
}
const ACCENT: Color32 = Color32::from_rgb(25, 92, 205);
const PALE: Color32 = Color32::from_rgb(220, 234, 255);
const BORDER: Color32 = Color32::from_rgb(216, 225, 238);

fn tile(ui: &mut Ui, r: Rect, name: &str, selected: bool, enabled: bool, label: bool) -> bool {
    let hit = ui.interact(
        r,
        ui.id().with(("control", name)),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let mut p = ui.painter().clone();
    if !enabled {
        p.set_opacity(0.42);
    }
    if selected || enabled && hit.hovered() {
        p.rect_filled(
            r,
            7.,
            if selected {
                PALE
            } else {
                Color32::from_rgb(237, 243, 252)
            },
        );
    }
    let center = if label {
        pos2(r.center().x, r.top() + 19.)
    } else {
        r.center()
    };
    icons::draw(&p, center, if label { 25. } else { 19. }, name);
    if label {
        p.text(
            r.center_bottom() - vec2(0., 6.),
            Align2::CENTER_BOTTOM,
            caption(name),
            FontId::proportional(12.),
            if selected { ACCENT } else { NAVY },
        );
    }
    let hint = match name {
        "Time" => "Show the time-domain signal",
        "FFT amplitude" => "Show the magnitude of the complex spectrum",
        "FFT real" => "Show the signed real component after phase correction",
        "Integral" => "Measure the area within a selected region (I)",
        "SNR" => "Mark the signal region, then a separate noise region",
        "Fit" => "Fit Lorentzian peaks independently in each spectrum",
        "Global fit" => "Fit multiple spectra together with shared parameters (global fit)",
        "Track peaks" => "Follow peak positions across a series",
        "Analysis plot" => "Plot measurements or open saved plots",
        "Windows" => "Preview window functions and baseline correction",
        "Auto Normalization" => "Match trace heights without changing measured data",
        "Adjust Stacked Items" => "Adjust an individual trace or apply quantitative corrections",
        "2D map" => "Convert this series to an intensity map",
        "View" => "End analysis",
        "Reset" => "Reset intensity to 1×",
        "Reset gains" => "Reset trace gains and intensity and turn off normalization",
        "Stack Options" => "Adjust stack margins, angle and display style",
        "Increase" => "Increase intensity (+)",
        "Decrease" => "Decrease intensity (−)",
        "Zoom" => "Drag to zoom · Z cycles axes",
        "Full" => "Fit spectrum to view",
        "P0 / P1" => "Phase correction (P)",
        "Library" => "Toggle spectra sidebar",
        "Crosshair" => "Measure separation and ratio (C)",
        "Pointer" => "Select (Esc)",
        "Previous page" => "Previous spectrum",
        "Next page" => "Next spectrum",
        "Table" => "Toggle results drawer",
        "Display" => "Legend and trace color",
        "2D to 1D Stack" => "Convert to spectra",
        "Plots" => "Saved analysis plots",
        "Clear Selection" => "Process all visible spectra",
        _ => name,
    };
    hit.on_hover_text(hint).clicked() && enabled
}
fn command(ui: &mut Ui, name: &str, selected: bool, enabled: bool) -> bool {
    let label = match name {
        "FFT amplitude" => "Magnitude",
        "FFT real" => "Real",
        "View" => "End analysis",
        "Processing" => "Signal preparation",
        "Windows" => "Apodization",
        "Global fit" => "Joint fit",
        "P0 / P1" => "Phase · P0 / P1",
        "Folder" => "Open folder",
        "Increase" => "Increase intensity",
        "Decrease" => "Decrease intensity",
        "Reset" => "Reset intensity",
        "Full" => "Fit view",
        "2D to 1D Stack" => "Convert to spectra",
        "Stack Options" => "Stack settings",
        "Adjust Stacked Items" => "Adjust traces",
        "Fit" => "Lorentzian fit",
        "Track peaks" => "Track peaks",
        "2D map" => "Convert to 2D map",
        _ => name,
    };
    if matches!(name, "Time" | "FFT amplitude" | "FFT real") {
        return ui
            .add(
                Button::new(RichText::new(label).color(if selected { TEAL } else { NAVY }))
                    .stroke(Stroke::NONE)
                    .fill(if selected {
                        Color32::from_rgb(219, 234, 255)
                    } else {
                        Color32::from_rgb(242, 246, 251)
                    })
                    .min_size(vec2(if name == "FFT amplitude" { 90. } else { 59. }, 33.)),
            )
            .clicked();
    }
    let tip = match name {
        "Track peaks" => "Follow peaks across the selected spectra",
        "Fit" => "Fit peaks independently for each spectrum",
        "Global fit" => "Fit multiple spectra with shared constraints",
        "Processing" => "Preview calibration, DC removal and zero filling",
        "Windows" => "Preview apodization and baseline correction",
        "Arithmetic" => "Combine channels, subtract a reference, project or average signals",
        "P0 / P1" => "Adjust the real spectrum live (P)",
        "Stack Options" => "Set margins, angle, clipping and overlay styles",
        "Adjust Stacked Items" => "Adjust individual trace height or quantitative corrections",
        "Virtual keys" => "Define a calculated signal for compatible acquisitions",
        "Open as series" => "Compare matching channels across a folder",
        "View" => "Return to the pointer and exit the active measurement",
        _ => label,
    };
    ui.add_enabled(
        enabled,
        Button::new(label)
            .selected(selected)
            .frame(selected)
            .min_size(vec2(0., 30.)),
    )
    .on_hover_text(tip)
    .clicked()
}
impl Viewer {
    fn commands(&mut self, ui: &mut Ui, names: &[&str]) {
        for &id in names {
            if id.is_empty() {
                ui.separator();
            } else {
                self.action(ui, id);
            }
        }
    }
    pub(super) fn header(&mut self, ui: &mut Ui) {
        let stacked = self.stacked_page();
        let multi = self.pages.marked.len() > 1;
        let matrix = self.matrix();
        let contextual = stacked || multi || matrix;
        if self.tab == "Stacked" && !contextual {
            self.tab = "Home";
        }
        let compact = ui.ctx().screen_rect().height() < 710.;
        let top = if compact { 35. } else { 42. };
        let height = if compact { 81. } else { 93. };
        let (bar, _) = ui.allocate_exact_size(
            vec2(ui.available_width(), top + 34. + height),
            Sense::hover(),
        );
        let p = ui.painter().clone();
        let y = bar.top() + top / 2.;
        let left = bar.left();
        let right = bar.right();
        let quick = |ui: &mut Ui, x, name, active, enabled| {
            tile(
                ui,
                Rect::from_center_size(pos2(x, y), vec2(34., 32.)),
                name,
                active,
                enabled,
                false,
            )
        };
        ui.push_id("title", |ui| {
            if quick(ui, left + 24., "Library", self.navigator, true) {
                self.navigator = !self.navigator;
            }
            p.text(
                pos2(left + 51., y),
                Align2::LEFT_CENTER,
                "SpinVista",
                FontId::proportional(17.),
                NAVY,
            );
            for (id, x, redo) in [("Undo", 151., false), ("Redo", 188., true)] {
                let enabled = if redo {
                    !self.session.redo.is_empty()
                } else {
                    !self.session.undo.is_empty()
                };
                if quick(ui, left + x, id, false, enabled) {
                    self.undo_edit(redo);
                }
            }
            if quick(ui, right - 61., "Plots", self.session.graph.is_some(), true) {
                self.session.graph = Some(0);
            }
            if quick(ui, right - 24., "Inspector", self.panel, true) {
                self.panel = !self.panel;
            }
        });
        let title = self
            .doc
            .active
            .and_then(|i| self.doc.pages.get(i))
            .map(|page| page.caption())
            .unwrap_or_else(|| self.document_name.clone());
        p.with_clip_rect(Rect::from_min_max(
            pos2(left + 218., bar.top()),
            pos2(right - 218., bar.top() + top),
        ))
        .text(
            pos2(bar.center().x, y),
            Align2::CENTER_CENTER,
            title,
            FontId::proportional(14.),
            NAVY,
        );
        let y = bar.top() + top;
        let mut x = left + 7.;
        for tab in TABS {
            if tab == "Stacked" && !contextual {
                continue;
            }
            let w = if tab.len() > 5 { 85. } else { 64. };
            let r = Rect::from_min_size(pos2(x, y), vec2(w, 34.));
            let hit = ui.interact(r, ui.id().with(("tab", tab)), Sense::click());
            if hit.clicked() {
                self.tab = tab;
            }
            let active = self.tab == tab;
            if hit.hovered() {
                p.rect_filled(r.shrink(2.), 6., PALE);
            }
            p.text(
                r.center(),
                Align2::CENTER_CENTER,
                tab,
                FontId::proportional(14.),
                if active { ACCENT } else { NAVY },
            );
            if active {
                p.hline(
                    x + 9.0..=x + w - 9.,
                    r.bottom() - 1.,
                    Stroke::new(2.5_f32, ACCENT),
                );
            }
            x += w;
        }
        let y = y + 34.;
        p.rect_filled(
            Rect::from_min_max(pos2(left, y), bar.max),
            0.,
            Color32::WHITE,
        );
        for at in [y, bar.bottom()] {
            p.hline(bar.x_range(), at, Stroke::new(1.0_f32, BORDER));
        }
        let specs = groups(self.tab, stacked, matrix);
        let nominal = |name: &str| (caption(name).len() as f32 * 6.8 + 15.).max(63.);
        let needed = specs
            .iter()
            .map(|(_, ids)| ids.iter().map(|id| nominal(id)).sum::<f32>() + 16.)
            .sum::<f32>();
        let inline = bar.width() > needed + 288.;
        let ratio = ((bar.width() - 10. - 16. * specs.len() as f32)
            / (needed - 16. * specs.len() as f32))
            .min(1.);
        let mut x = left + 4.;
        for &(group, ids) in specs {
            let start = x;
            x += 8.;
            for &id in ids {
                let w = nominal(id) * ratio;
                let r =
                    Rect::from_min_size(pos2(x + 1., y + (height - 77.) / 2.), vec2(w - 2., 56.));
                let (sel, on) = self.action_state(id);
                if id == "Display" {
                    let response = ui.interact(r, ui.id().with("display_popup"), Sense::hover());
                    let popup = ui.id().with("color_settings");
                    if tile(ui, r, id, sel, on, true) {
                        ui.memory_mut(|m| m.toggle_popup(popup));
                    }
                    eframe::egui::popup_below_widget(
                        ui,
                        popup,
                        &response,
                        eframe::egui::PopupCloseBehavior::CloseOnClickOutside,
                        |ui| self.display_controls(ui),
                    );
                } else if tile(ui, r, id, sel, on, true) {
                    self.execute(ui, id);
                }
                x += w;
            }
            x += 8.;
            p.text(
                pos2((start + x) / 2., bar.bottom() - (height - 77.) / 2. - 9.),
                Align2::CENTER_CENTER,
                group,
                FontId::proportional(11.),
                Color32::from_rgb(93, 112, 139),
            );
            if group != specs.last().unwrap().0 {
                p.vline(
                    x,
                    y + 10.0..=bar.bottom() - 10.,
                    Stroke::new(1.0_f32, BORDER),
                );
            }
        }
        let cy = if inline { y + height / 2. } else { y - 17. };
        let current = self.stack_view().mode(self.doc.stack);
        if matrix {
            let r = Rect::from_center_size(pos2(right - 98., cy), vec2(174., 30.));
            if ui.put(r, Button::new("Convert to spectra")).clicked() {
                self.set_matrix(false);
            }
        } else {
            let mut x = right - if stacked { 274. } else { 212. };
            for (label, m) in [
                ("Single", StackMode::Active),
                ("Overlay", StackMode::Superimposed),
                ("Stack", StackMode::Stacked),
                ("Map", StackMode::Bitmap),
            ] {
                if label == "Map" && !stacked {
                    continue;
                }
                let active = if stacked {
                    current == m
                } else {
                    !multi && label == "Single"
                };
                let enabled = stacked || multi && matches!(label, "Overlay" | "Stack");
                let r = Rect::from_center_size(pos2(x + 32., cy), vec2(63., 29.));
                let hit = ui.interact(r, ui.id().with(("layout", label)), Sense::click());
                p.rect_filled(
                    r,
                    7.,
                    if active || hit.hovered() && enabled {
                        PALE
                    } else {
                        Color32::from_rgb(239, 243, 249)
                    },
                );
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(13.),
                    if active {
                        ACCENT
                    } else if enabled {
                        NAVY
                    } else {
                        Color32::from_gray(138)
                    },
                );
                if enabled && hit.clicked() {
                    if stacked {
                        self.set_display(m)
                    } else {
                        self.compare(label == "Stack")
                    }
                }
                if !enabled && !active {
                    hit.on_hover_text("Select several spectra to compare");
                }
                x += 66.;
            }
        }
    }
    pub(super) fn right_tools(&mut self, ctx: &Context) {
        SidePanel::right("navigation_tools")
            .exact_width(46.)
            .resizable(false)
            .frame(Frame::new().fill(Color32::WHITE))
            .show(ctx, |ui| {
                let area = ui.max_rect();
                let step = ((area.height() - 44.) / 12.).clamp(25., 40.);
                let mut y = area.top() + 6.;
                ui.painter()
                    .vline(area.left(), area.y_range(), Stroke::new(1.0_f32, BORDER));
                for (i, group) in RAIL.iter().enumerate() {
                    if i == 3 {
                        y = area.bottom() - 3. * step - 14.;
                    }
                    if i > 0 {
                        ui.painter().hline(
                            area.left() + 10.0..=area.right() - 10.,
                            y + 5.,
                            Stroke::new(1.0_f32, BORDER),
                        );
                        y += 10.;
                    }
                    for &id in *group {
                        let r = Rect::from_center_size(
                            pos2(area.center().x, y + step / 2.),
                            vec2(37., step - 2.),
                        );
                        let (selected, enabled) = self.action_state(id);
                        if selected {
                            ui.painter().vline(
                                area.left() + 1.,
                                r.center().y - 9.0..=r.center().y + 9.,
                                Stroke::new(2.5_f32, ACCENT),
                            );
                        }
                        if tile(ui, r, id, selected, enabled, false) {
                            self.execute(ui, id);
                        }
                        y += step;
                    }
                }
            });
    }
    pub(super) fn inspector(&mut self, ui: &mut Ui) {
        ui.add_space(7.);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.process_tab, true, "Process");
            ui.selectable_value(&mut self.process_tab, false, "Analyze");
        });
        ui.separator();
        if self.traces.is_empty() {
            ui.weak("Open a spectrum to start.");
            return;
        }
        if self.process_tab {
            ui.label(RichText::new("Signal processing").size(16.).strong());
            ui.weak(self.target_label());
            self.commands(ui, PROCESS);
            ui.separator();
            self.display_controls(ui);
        } else if self.mode == Mode::View {
            ui.label(RichText::new("Measurements").size(16.).strong());
            self.commands(ui, &ANALYZE[..5]);
            ui.separator();
            self.action(ui, "Analysis plot");
        } else {
            self.tools(ui);
        }
    }
    fn display_controls(&mut self, ui: &mut Ui) {
        let w = 143.;
        ui.allocate_ui_with_layout(vec2(w, 68.), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing = vec2(5., 3.);
            ui.spacing_mut().button_padding = vec2(6., 3.);
            ui.add_space(6.);
            ui.checkbox(&mut self.doc.legend, "Legend");
            ui.horizontal(|ui| {
                ui.label("Trace color");
                let i = self.active_trace;
                let [r, g, b, _] = self.doc.ink(i).to_array();
                let mut rgb = [r, g, b];
                if ui.color_edit_button_srgb(&mut rgb).changed() {
                    if let Some(row) = self.doc.record_mut(i) {
                        row.ink = Some(rgb);
                    }
                }
            });
        });
    }

    fn action(&mut self, ui: &mut Ui, name_id: &str) {
        let (selected, enabled) = self.action_state(name_id);
        if command(ui, name_id, selected, enabled) {
            self.execute(ui, name_id);
        }
    }
    fn action_state(&self, name_id: &str) -> (bool, bool) {
        let map = self.matrix();
        let multi = name_id == "2D map" && self.doc.selected().count() > 1;

        let page = self.doc.active.unwrap_or_default();
        match name_id {
            "Library" => (self.navigator, true),
            "Select all" => (false, !self.doc.pages.is_empty()),
            "Inspector" => (self.panel, true),
            "Table" => (self.show_table, true),
            "Stack" | "Overlay" => (
                false,
                self.pages.marked.len() > 1
                    && !self.pages.marked.iter().any(|&i| self.doc.pages[i].matrix),
            ),
            "Invert Order" | "Show Active Only" | "Show All" | "Clear Selection" => {
                (false, self.stacked_page())
            }
            "2D to 1D Stack" => (false, map),
            "2D map" => (map, multi && self.pages.marked.len() == 1),

            "Time" => (self.doc.tab == "time", true),
            "FFT amplitude" => (self.doc.tab == "fft_amp", true),
            "FFT real" => (self.doc.tab == "fft_real", true),
            "P0 / P1" => (
                self.phase_panel && self.doc.tab == "fft_real" && !self.expanded,
                true,
            ),
            "Pages" => (self.navigator, true),
            "Virtual keys" => (self.session.virtual_editor.open, !self.doc.list.is_empty()),
            "Manage files" => (self.pages.manage_files, true),
            "Stack Options" => (self.pages.options, true),
            "Adjust Stacked Items" => (self.pages.adjust, !self.traces.is_empty()),
            "Auto Normalization" => (self.doc.pages[page].view.style.normalize, true),
            "Reset gains" => (false, true),
            "Integral" => (self.mode == Mode::Integral, !map),
            "SNR" => (self.mode == Mode::Snr, !map),
            "Fit" => (self.mode == Mode::Fit && !self.studio.global, !map),
            "Global fit" => (self.mode == Mode::Fit && self.studio.global, !map),
            "Track peaks" => (self.mode == Mode::Track, !map),
            "Processing" => (self.settings && self.studio.section == 0, true),
            "Windows" => (self.settings && self.studio.section == 1, true),
            "Arithmetic" => (self.settings && self.studio.section == 2, true),
            "Templates" => (self.studio.template_dialog, true),

            "View" => (false, self.mode != Mode::View),
            "Export CSV" => (false, !self.rows.is_empty()),
            "Analysis plot" => (self.session.graph.is_some(), !map),
            "Pointer" | "Pan" => (self.tool == name_id, true),
            "Zoom" => (
                matches!(self.tool.as_str(), "Zoom" | "Vertical zoom" | "Box zoom"),
                true,
            ),
            "Crosshair" => (self.tool == "Cursor", true),
            "Previous zoom" => (false, !self.history.is_empty()),
            "Next zoom" => (false, !self.forward.is_empty()),
            "Previous page" => (false, page > 0),
            "Next page" => (false, page + 1 < self.doc.pages.len()),
            _ => (false, true),
        }
    }
    fn execute(&mut self, ui: &mut Ui, name_id: &str) {
        let page = self.doc.active.unwrap_or_default();
        ui.close_menu();
        if matches!(
            name_id,
            "Processing" | "Windows" | "P0 / P1" | "Arithmetic" | "Templates"
        ) {
            self.process_tab = true;
        }
        match name_id {
            "Library" => self.navigator = !self.navigator,
            "Inspector" => self.panel = !self.panel,
            "Table" => {
                self.show_table = !self.show_table;
                self.results_open = true;
            }
            "Stack" | "Overlay" => self.compare(name_id == "Stack"),
            "Invert Order" | "Show Active Only" | "Show All" | "Clear Selection" => {
                self.trace_action(name_id)
            }
            "Open files" => self.open_files(),
            "Folder" | "Open as series" | "2D series" => {
                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                    let title = (name_id != "Folder").then(|| name(&p));
                    let found = files(vec![p.clone()]);
                    if name_id == "2D series" && found.len() == 1 {
                        self.status = "Choose at least two HDF5 files for a series map".into();
                    } else if !found.is_empty() {
                        self.import_with_title(vec![p], title);
                        if name_id != "Folder" {
                            self.set_matrix(name_id == "2D series");
                        }
                    } else {
                        self.status = "No HDF5 signals in this folder".into();
                    }
                }
            }
            "Save project" => self.save(),
            "Export CSV" => self.save_csv(),
            "Export PNG" => {
                self.session.graph = None;
                self.pages.manage_files = false;
                self.studio.template_dialog = false;
                self.settings = false;
                if let Some(rect) = self.session.sheet {
                    self.export_graphic(ui.ctx(), rect);
                }
            }
            "Pages" => self.navigator = true,
            "Virtual keys" => self.open_virtual_keys(),
            "Manage files" => self.pages.manage_files = true,
            "Stack Options" => {
                self.pages.options = !self.pages.options;
                self.pages.adjust = false;
            }
            "Adjust Stacked Items" => {
                self.pages.adjust = !self.pages.adjust;
                self.pages.options = false;
            }
            "Auto Normalization" => {
                let style = &mut self.doc.pages[page].view.style;
                style.normalize = !style.normalize;
            }
            "Reset gains" => {
                let style = &mut self.doc.pages[page].view.style;
                style.normalize = false;
                style.gains.clear();
                for i in 0..self.traces.len() {
                    if let Some(r) = self.doc.record_mut(i) {
                        r.gain = Some(1.);
                    }
                }
                self.zoom = 1.;
                self.pan = 0.;
            }
            "Select all" => self.select_pages(),
            "2D to 1D Stack" | "2D map" => self.set_matrix(name_id == "2D map"),

            "P0 / P1" => self.toggle_phase(),
            "Processing" => self.open_settings(0),
            "Windows" => self.open_settings(1),
            "Arithmetic" => self.open_settings(2),
            "Templates" => self.studio.template_dialog = true,
            "Track peaks" => self.set_mode(Mode::Track),
            "Time" | "FFT amplitude" | "FFT real" => {
                let id = match name_id {
                    "Time" => "time",
                    "FFT real" => "fft_real",
                    _ => "fft_amp",
                };
                self.doc.tab = id.into();
                self.history.clear();
                self.forward.clear();
                self.zoom = 1.;
                self.pan = 0.;
                if id == "time"
                    || (self.mode == Mode::Fit && id != "fft_real")
                    || (self.mode == Mode::Track && id != "fft_amp")
                {
                    self.set_mode(Mode::View)
                } else {
                    self.measure(false)
                }
            }
            "View" => self.set_mode(Mode::View),
            "Integral" => self.set_mode(Mode::Integral),
            "SNR" => self.set_mode(Mode::Snr),
            "Fit" | "Global fit" => {
                self.studio.global = name_id == "Global fit";
                if self.studio.global {
                    self.scope = None;
                }
                self.set_mode(Mode::Fit)
            }
            "Analysis plot" => {
                if self.rows.is_empty() {
                    self.session.graph = Some(0);
                } else {
                    self.save_graph(false)
                }
            }
            "Pointer" => self.pointer_tool(),
            "Zoom" | "Pan" => {
                self.tool = name_id.into();
                self.expanded = false;
            }
            "Manual zoom" => {
                self.manual = Some(self.range());
                self.session.manual_gain = self.zoom;
            }
            "Previous zoom" | "Next zoom" => self.change_zoom(name_id == "Previous zoom"),
            "Full" | "Reset" | "Increase" | "Decrease" | "Zoom out" => {
                self.remember();
                match name_id {
                    "Zoom out" => {
                        let [a, b] = self.range();
                        let pad = (b - a) * 0.25;
                        self.set_range(Some([(a - pad).max(0.), b + pad]));
                    }
                    "Increase" => self.zoom = (self.zoom * 1.5).min(1e6),
                    "Decrease" => self.zoom = (self.zoom / 1.5).max(0.02),
                    _ => {
                        self.zoom = 1.;
                        self.pan = 0.;
                        if name_id == "Full" {
                            self.set_range(None);
                        }
                    }
                }
            }
            "Crosshair" => {
                if self.tool == "Cursor" {
                    self.pointer_tool();
                } else {
                    self.crosshair = true;
                    self.tool = "Cursor".into();
                }
            }
            "Previous page" => self.activate(page.saturating_sub(1), false, false),
            "Next page" => self.activate(page + 1, false, false),
            _ => {}
        }
    }
    pub fn change_zoom(&mut self, prev: bool) {
        let old = (self.current(), self.zoom, self.pan);
        let state = if prev {
            self.history.pop()
        } else {
            self.forward.pop()
        };
        if let Some((r, z, p)) = state {
            if prev {
                self.forward.push(old)
            } else {
                self.history.push(old)
            }
            self.set_range(r);
            self.zoom = z;
            self.pan = p;
        }
    }

    pub(super) fn range(&self) -> Range {
        self.current().unwrap_or_else(|| {
            if self.doc.tab == "time" {
                [
                    0.,
                    self.traces
                        .iter()
                        .map(|t| t.nt.saturating_sub(1) as f64 * t.dt)
                        .fold(1e-10, f64::max),
                ]
            } else {
                self.doc.hz
            }
        })
    }
    pub(super) fn pointer_tool(&mut self) {
        self.tool = "Pointer".into();
        self.crosshair = false;
        self.drag = None;
        self.session.handle = None;
        self.session.cross = None;
        self.session.cursor.clear();
        self.studio.pick = false;
        self.studio.edit_peak = None;
        self.expanded = false;
    }
    pub(super) fn manual_zoom(&mut self, ctx: &Context) {
        if let Some(mut r) = self.manual {
            let mut open = true;
            let mut apply = false;
            Window::new("Manual zoom")
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(if self.doc.tab == "time" {
                            "Time (s)"
                        } else {
                            "Frequency (Hz)"
                        });
                        for v in &mut r {
                            ui.add(DragValue::new(v).speed(0.001).max_decimals(7));
                        }
                    });
                    ui.add(
                        DragValue::new(&mut self.session.manual_gain)
                            .speed(0.05)
                            .range(0.02..=1e6)
                            .prefix("Intensity ")
                            .suffix("×"),
                    );
                    apply = ui
                        .add_enabled(r[0] >= 0. && r[1] - r[0] > 1e-10, Button::new("Apply"))
                        .clicked();
                });
            if apply {
                self.remember();
                self.set_range(Some(r));
                self.zoom = self.session.manual_gain;
                open = false;
            }
            self.manual = open.then_some(r);
        }
    }
    pub(super) fn hint(&self) -> &'static str {
        if self.studio.pick {
            return "Click a frequency to set the phase pivot";
        }
        if self.studio.edit_peak.is_some() {
            return "Click the replacement maximum on the active trace";
        }
        if self.matrix() {
            return "Choose Convert to spectra for 1D analysis";
        }
        match self.tool.as_str() {
            "Pointer" if self.stacked_page() => {
                "Click a row to select   ·   Click a margin for all"
            }
            "Pointer" => "Drag to pan · Z to zoom · Wheel adjusts intensity",
            "Vertical zoom" => "Drag vertically to set intensity · Z for box zoom",
            "Box zoom" => "Drag a box to zoom both axes · Z for horizontal zoom",
            "Zoom" if self.traces.len() > 1 => {
                "Wheel adjusts intensity   ·   Shift + wheel browses traces"
            }
            "Zoom" => "Drag to zoom   ·   Wheel adjusts amplitude   ·   Double-click to reset",
            "Cursor" => "Drag between peaks for separation and ratio · Esc to exit",
            "Pan"
                if self.stack_view().mode(self.doc.stack) == StackMode::Stacked
                    && self.traces.len() > 1 =>
            {
                "Drag horizontally to pan the stack"
            }
            "Pan" => "Drag to pan in both directions",
            "Track" => "Drag across the peaks to track",
            "Peaks" => "Click peak centers in the fit interval",
            "Signal" => "Drag to choose the signal, then noise",
            "Noise" => "Drag to select a separate noise interval",
            "Fit range" => "Drag to set the fit interval",
            _ => "Drag across the spectral region to integrate",
        }
    }
    pub(super) fn sheet(&mut self, ui: &mut Ui) {
        let area = ui.available_rect_before_wrap();
        self.pages.canvas = Some(area);
        let sheet = area.shrink(3.);
        self.session.sheet = Some(sheet);
        // Keep the plot controls outside the margin selection targets.
        if self.stack_pointer() && !self.expanded && !self.traces.is_empty() {
            let inside = sheet.shrink(12.);
            let margins = [
                Rect::from_min_max(area.min, pos2(area.right(), inside.top())),
                Rect::from_min_max(pos2(area.left(), inside.bottom()), area.max),
                Rect::from_min_max(pos2(area.left(), inside.top()), inside.left_bottom()),
                Rect::from_min_max(inside.right_top(), pos2(area.right(), inside.bottom())),
            ];
            for (i, r) in margins.into_iter().enumerate() {
                if r.is_positive()
                    && ui
                        .interact(r, ui.id().with(("paper_margin", i)), Sense::click())
                        .clicked()
                {
                    self.margin_click(ui.input(|i| i.modifiers));
                }
            }
        }
        ui.painter().rect_filled(sheet, 8., Color32::WHITE);
        ui.scope_builder(UiBuilder::new().max_rect(sheet.shrink(12.)), |ui| {
            ui.set_clip_rect(sheet.shrink(1.));
            if self.traces.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.32);
                    ui.heading(if self.busy {
                        "Loading spectra…"
                    } else {
                        "Open a ZULF experiment"
                    });
                    ui.label("Drop HDF5 files or folders here");
                    if ui.button("Choose files").clicked() {
                        self.open_files()
                    }
                    ui.label(&self.status);
                });
            } else if self.expanded {
                self.series(ui, (ui.available_height() - 10.).max(60.));
            } else {
                let pins = self
                    .doc
                    .active
                    .and_then(|i| self.doc.pages.get(i))
                    .map(|p| p.pins.clone())
                    .unwrap_or_default();
                if pins.is_empty() {
                    self.spectrum(ui);
                } else {
                    let mut r = ui.available_rect_before_wrap();
                    r.max.y = r.top() + r.height() * 0.57;
                    ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
                        ui.set_clip_rect(r);
                        self.spectrum(ui);
                    });
                    let left = sheet.left() + 12.;
                    let w = (sheet.width() - 24.) / pins.len() as f32;
                    for (n, i) in pins.into_iter().enumerate() {
                        let Some(g) = self.doc.lib.plots.get(i) else {
                            continue;
                        };
                        let plot = Rect::from_min_max(
                            pos2(left + n as f32 * w, r.bottom() + 3.),
                            pos2(left + (n + 1) as f32 * w, sheet.bottom() - 10.),
                        );
                        g.draw(ui, plot);
                        if ui
                            .interact(plot, Id::new(("pin", i)), Sense::click())
                            .clicked()
                        {
                            self.session.graph = Some(i);
                        }
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(ctx: &Context, app: &mut Viewer, events: Vec<Event>) -> Vec2 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(920., 600.))),
            events,
            ..Default::default()
        };
        let mut size = Vec2::ZERO;
        let _ = ctx.run(input, |ctx| {
            TopBottomPanel::top("header")
                .frame(Frame::NONE)
                .show(ctx, |ui| {
                    app.header(ui);
                    size = ui.min_rect().size();
                });
        });
        size
    }

    fn click(ctx: &Context, app: &mut Viewer, pos: Pos2) {
        render(ctx, app, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            render(
                ctx,
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    }

    #[test]
    fn every_toolbar_symbol_renders_at_small_and_large_sizes() {
        let ctx = Context::default();
        let base = [
            "Library",
            "Undo",
            "Redo",
            "Inspector",
            "Plots",
            "Dock",
            "Float",
            "Pointer",
            "Zoom",
            "Crosshair",
            "Full",
            "Pan",
        ];
        let mut ids = base.to_vec();
        ids.extend(RAIL.iter().flat_map(|g| g.iter().copied()));
        for tab in TABS {
            for (stack, map) in [(true, false), (false, true), (false, false)] {
                for (_, items) in groups(tab, stack, map) {
                    ids.extend_from_slice(items);
                }
            }
        }
        for id in ids {
            for size in [16., 27.] {
                let c = pos2(45., 45.);
                let output = ctx.run(RawInput::default(), |ctx| {
                    icons::draw(&ctx.debug_painter(), c, size, id);
                });
                assert!(!output.shapes.is_empty(), "Missing {id}");
                let frame = Rect::from_center_size(c, Vec2::splat(size + 4.));
                for s in output.shapes {
                    let bounds = s.shape.visual_bounding_rect();
                    assert!(
                        bounds.is_finite() && frame.contains_rect(bounds),
                        "{id} {size} {bounds:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn workspace_switches_views_and_preserves_analysis() {
        let ctx = Context::default();
        let mut app = Viewer::new(&ctx, vec![]);
        app.add_series(&["a.h5".into(), "b.h5".into()], "Series".into());
        app.traces = vec![Trace::default(), Trace::default()];
        app.loaded = true;
        app.set_display(StackMode::Stacked);
        let label = |app: &mut Viewer, name: &str| {
            let mut labels = Vec::new();
            for _ in 0..3 {
                let out = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(920., 600.))),
                        ..Default::default()
                    },
                    |ctx| {
                        TopBottomPanel::top("header")
                            .frame(Frame::NONE)
                            .show(ctx, |ui| app.header(ui));
                    },
                );
                labels = out
                    .shapes
                    .into_iter()
                    .filter_map(|s| {
                        if let Shape::Text(t) = s.shape {
                            Some((
                                t.galley.text().to_owned(),
                                t.visual_bounding_rect().center(),
                            ))
                        } else {
                            None
                        }
                    })
                    .collect();
            }
            labels
                .iter()
                .find(|(t, _)| t == name)
                .unwrap_or_else(|| panic!("Missing {name} in {labels:?}"))
                .1
        };
        let tab = label(&mut app, "Stacked");
        click(&ctx, &mut app, tab);
        assert_eq!(app.tab, "Stacked");
        let options = label(&mut app, "Settings");
        click(&ctx, &mut app, options);
        assert!(app.pages.options);
        let overlay = label(&mut app, "Overlay");
        click(&ctx, &mut app, overlay);
        assert_eq!(
            app.stack_view().mode(app.doc.stack),
            StackMode::Superimposed
        );
        for (text, mode) in [
            ("Single", StackMode::Active),
            ("Stack", StackMode::Stacked),
            ("Map", StackMode::Bitmap),
        ] {
            let pos = label(&mut app, text);
            click(&ctx, &mut app, pos);
            assert_eq!(app.stack_view().mode(app.doc.stack), mode);
        }
        app.mode = Mode::Track;
        app.rows = vec![serde_json::json!({"index":0})];
        app.panel = true;
        for expected in [false, true] {
            let size = render(&ctx, &mut app, vec![]);
            assert!(size.x <= 920. && size.y <= 172., "{size:?}");
            click(&ctx, &mut app, pos2(895., 26.));
            assert_eq!(app.panel, expected);
            assert!(app.mode == Mode::Track && app.rows.len() == 1);
        }
        for (menu, item) in [("Process", "Phase"), ("Analyze", "Integral")] {
            let pos = label(&mut app, menu);
            click(&ctx, &mut app, pos);
            let pos = label(&mut app, item);
            click(&ctx, &mut app, pos);
            if menu == "Process" {
                assert!(app.phase_panel)
            } else {
                assert_eq!(app.mode, Mode::Integral)
            }
        }
    }

    #[test]
    fn contextual_tab_and_navigation_strip() {
        let ctx = Context::default();
        let mut v = Viewer::new(&ctx, vec![]);
        v.tab = "Stacked";
        render(&ctx, &mut v, vec![]);
        assert_eq!(v.tab, "Home");
        v.add_pages(&["a.h5".into(), "b.h5".into()]);
        v.select_pages();
        v.tab = "Stacked";
        render(&ctx, &mut v, vec![]);
        assert_eq!(v.tab, "Stacked");
        let frame = |v: &mut Viewer, events| {
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(920., 600.))),
                    events,
                    ..Default::default()
                },
                |ctx| v.right_tools(ctx),
            );
        };
        frame(&mut v, vec![]);
        for (y, expected) in [
            (66., "Zoom"),
            (106., "Pan"),
            (146., "Cursor"),
            (26., "Pointer"),
        ] {
            let pos = pos2(897., y);
            frame(&mut v, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(
                    &mut v,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
            assert_eq!(v.tool, expected);
        }
    }
}

use super::*;

#[derive(Clone, Copy)]
pub struct Axes {
    pub rect: Rect,
    pub x: Range,
    pub y: Range,
}
fn pinch_range(x: Range, fraction: f64, factor: f64) -> Option<Range> {
    let width = x[1] - x[0];
    if !factor.is_finite() || factor <= 0. || factor == 1. || width <= 0. {
        return None;
    }
    let span = width / factor.clamp(0.25, 4.);
    let left = (x[0] + fraction * (width - span)).max(0.);
    let right = left + span;
    (span >= 1e-10 && right.is_finite() && right > left).then_some([left, right])
}

fn norm(v: f64, r: Range) -> f32 {
    ((v - r[0]) / (r[1] - r[0])) as f32
}
fn label(v: f64, delta: f64) -> String {
    if v != 0. && (v.abs() < 0.0001 || v.abs() >= 100000.) {
        format!("{v:.2e}")
    } else {
        let n = (1. - delta.log10().floor()).clamp(0., 8.) as usize;
        format!("{v:.n$}")
    }
}
fn limits(mut low: f64, mut high: f64) -> Range {
    let span = (high - low).max(1e-12).max(0.01 * high.abs());
    low -= span * 0.08;
    high += span * 0.08;
    [low, high]
}
impl Axes {
    pub fn point(&self, x: f64, y: f64) -> Pos2 {
        pos2(
            self.rect.left() + norm(x, self.x) * self.rect.width(),
            self.rect.bottom() - norm(y, self.y) * self.rect.height(),
        )
    }
    fn coord(&self, x: f32) -> f64 {
        self.x[0]
            + ((x - self.rect.left()) / self.rect.width()).clamp(0., 1.) as f64
                * (self.x[1] - self.x[0])
    }
    pub fn draw(&self, p: &Painter, xname: &str, yname: &str, show_y: bool) {
        let r = self.rect;
        let font = FontId::proportional(11.);
        p.rect_filled(r, 0., Color32::WHITE);
        for horizontal in [true, false] {
            let range = if horizontal { self.x } else { self.y };
            let count = if horizontal {
                (r.width() / 64.).clamp(3., 12.)
            } else {
                (r.height() / 48.).clamp(2., 10.)
            }
            .round() as i32;
            let raw = (range[1] - range[0]) / count as f64;
            let base = 10_f64.powf(raw.log10().floor());
            let step = base
                * [1., 2., 2.5, 5., 10.]
                    .into_iter()
                    .min_by(|a, b| (a * base - raw).abs().total_cmp(&(b * base - raw).abs()))
                    .unwrap();
            let first = (range[0] / step).ceil();
            for i in 0..32 {
                let v = (first + i as f64) * step;
                if v > range[1] + step * 1e-8 {
                    break;
                }
                let t = norm(v, range);
                let text = label(v, step);
                let grid = Stroke::new(0.65_f32, Color32::from_rgb(213, 223, 236));
                if horizontal {
                    let x = r.left() + t * r.width();
                    p.vline(x, r.y_range(), grid);
                    p.vline(
                        x,
                        r.bottom()..=r.bottom() + 4.,
                        Stroke::new(0.85_f32, Color32::from_rgb(132, 153, 181)),
                    );
                    p.text(
                        pos2(x, r.bottom() + 6.),
                        Align2::CENTER_TOP,
                        text,
                        font.clone(),
                        NAVY,
                    );
                } else if show_y {
                    let y = r.bottom() - t * r.height();
                    p.hline(r.x_range(), y, grid);
                    p.text(
                        pos2(r.left() - 5., y),
                        Align2::RIGHT_CENTER,
                        text,
                        font.clone(),
                        NAVY,
                    );
                }
            }
        }
        p.hline(
            r.x_range(),
            r.bottom(),
            Stroke::new(0.85_f32, Color32::from_rgb(132, 153, 181)),
        );
        p.vline(
            r.left(),
            r.y_range(),
            Stroke::new(0.7_f32, Color32::from_rgb(132, 153, 181)),
        );
        p.text(
            r.left_top() - vec2(0., 6.),
            Align2::LEFT_BOTTOM,
            yname,
            FontId::proportional(12.),
            NAVY,
        );
        p.text(
            r.center_bottom() + vec2(0., 24.),
            Align2::CENTER_TOP,
            xname,
            FontId::proportional(12.),
            NAVY,
        );
    }
}
pub fn plot_area(outer: Rect) -> Rect {
    let start = outer.min + vec2(59., 23.);
    Rect::from_min_max(
        start,
        (outer.max - vec2(24., 43.)).max(start + vec2(5., 5.)),
    )
}
fn span(t: &Trace, time: bool, range: Range) -> (usize, usize, f64) {
    let (n, d) = if time { (t.nt, t.dt) } else { (t.nf, t.df) };
    let origin = if time { 0. } else { t.origin };
    let a = ((range[0] - origin) / d).floor() as usize;
    let b = (((range[1] - origin) / d).ceil() as usize).saturating_add(1);
    (a.min(n), b.min(n), d)
}
// The bounds and painted polyline must use the same phase-corrected samples.
fn signal(
    t: &Trace,
    time: bool,
    amp: bool,
    rotation: (f64, f64, f64),
) -> impl Fn(usize) -> f64 + '_ {
    let origin = t.origin;
    let dt = t.df;
    let (p0, delay, pivot) = rotation;
    let (sin, cos) = p0.to_radians().sin_cos();
    move |j: usize| {
        if time {
            t.fid[j]
        } else if amp {
            t.re[j].hypot(t.im[j])
        } else {
            let (sn, cs) = if delay == 0. {
                (sin, cos)
            } else {
                (p0 + 0.36 * delay * (origin + j as f64 * dt - pivot))
                    .to_radians()
                    .sin_cos()
            };
            phase::real(t.re[j], t.im[j], sn, cs)
        }
    }
}
// Superimposed spectra share one plot, so pick the closest displayed
// curve on a click. Stacked spectra use full row rectangles instead.
fn trace_distance(points: &[Pos2], pos: Pos2, radius: f32) -> Option<f32> {
    let mut best = None;
    for pair in points.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if pos.x < a.x - radius || pos.x > b.x + radius {
            continue;
        }
        let line = b - a;
        let t = ((pos - a).dot(line) / line.length_sq().max(f32::EPSILON)).clamp(0., 1.);
        let d = pos.distance(a + t * line);
        if d <= radius && best.is_none_or(|old| d < old) {
            best = Some(d);
        }
    }
    best
}

// Retain both extrema of each pixel column, in acquisition order.
fn envelope(a: usize, b: usize, width: usize, mut value: impl FnMut(usize) -> Pos2) -> Vec<Pos2> {
    let step = (b.saturating_sub(a) / width.max(1)).max(1);
    let mut pts = vec![];
    for start in (a..b).step_by(step) {
        let mut lo = (start, value(start));
        let mut hi = lo;
        for i in start + 1..(start + step).min(b) {
            let v = value(i);
            if v.y < lo.1.y {
                lo = (i, v)
            }
            if v.y > hi.1.y {
                hi = (i, v)
            }
        }
        if lo.0 > hi.0 {
            std::mem::swap(&mut lo, &mut hi)
        }
        pts.push(lo.1);
        if hi.0 != lo.0 {
            pts.push(hi.1)
        }
    }
    pts
}

impl Viewer {
    pub fn spectrum(&mut self, ui: &mut Ui) {
        let time = self.doc.tab == "time";
        let amp = self.doc.tab == "fft_amp";
        let view = self.stack_view();
        let mode = view.mode(self.doc.stack);
        let solo = mode == StackMode::Active;
        let order = view.order(self.traces.len(), self.active_trace, solo);
        let batch = order.len() > 1;
        let matrix = (self.matrix() && batch) || mode == StackMode::Bitmap;
        let stack = mode == StackMode::Stacked && batch && !matrix;
        let mut positions = vec![None; self.traces.len()];
        for (row, &i) in order.iter().enumerate() {
            positions[i] = Some(row);
        }
        let mut title = self
            .doc
            .active
            .and_then(|i| self.doc.pages.get(i))
            .map(|p| p.caption())
            .unwrap_or_default();
        if self.pages.marked.len() > 1 {
            title = format!("{} pages marked  ·  {}", self.pages.marked.len(), title);
        } else if solo {
            title = self.traces[self.active_trace].label.clone();
        } else if order.len() != self.traces.len() {
            title = format!(
                "{} of {} shown  ·  {}",
                order.len(),
                self.traces.len(),
                title
            );
        }
        if self.doc.legend {
            ScrollArea::vertical()
                .id_salt("legend")
                .max_height(90.)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for &i in &order {
                            let t = &self.traces[i];
                            ui.colored_label(self.doc.ink(i), RichText::new(&t.label).size(11.));
                        }
                    });
                });
        }
        let (outer, resp) = ui.allocate_exact_size(
            ui.available_size().max(vec2(90., 95.)),
            Sense::click_and_drag(),
        );
        if self.stacked_page() {
            resp.context_menu(|ui| {
                if ui.button("Properties – Stack Options").clicked() {
                    self.pages.options = true;
                    self.pages.adjust = false;
                    ui.close_menu();
                }
                if ui.button("Adjust Stacked Items").clicked() {
                    self.pages.adjust = true;
                    self.pages.options = false;
                    ui.close_menu();
                }
                self.stack_menu(ui);
            });
        }
        if !matrix && !order.is_empty() {
            self.session.drop_zone = Some((outer.intersect(ui.clip_rect()), ui.layer_id()));
        }
        let rect = plot_area(outer);
        let style = &view.style;
        let mut peaks = vec![0.0_f64; self.traces.len()];
        let x = self.range();
        let mut max: f64 = 0.;
        for &i in &order {
            let t = &self.traces[i];
            let (mut a, mut b, dt) = span(t, time, x);
            if style.normalize && style.global {
                a = 0;
                b = if time { t.nt } else { t.nf };
            }
            for j in a..b {
                if !time && (style.global || x[1] > 0.1) && t.origin + (j as f64) * dt < 0.1 {
                    continue;
                }
                peaks[i] = peaks[i].max(if time {
                    t.fid[j].abs()
                } else {
                    t.re[j].hypot(t.im[j])
                });
            }
        }
        for &i in &order {
            max = max.max(peaks[i]);
        }
        if max == 0. {
            max = 1.;
        }
        let mut scales = vec![1.; self.traces.len()];
        let mut relative = style.normalize;
        for &i in &order {
            let key = self.doc.gain_key(i);
            let gain = style.factor(&key, peaks[i], max)
                * self
                    .doc
                    .record(i)
                    .and_then(|r| r.gain)
                    .map(|g| g / style.gain(&key))
                    .unwrap_or(1.);
            relative |= gain != 1.;
            scales[i] = if stack {
                gain * self.zoom * (if amp { 0.8 } else { 0.45 }) / max
            } else {
                gain
            };
        }
        let y = limits(if amp { 0. } else { -max }, max);
        let center = (y[0] + y[1]) * 0.5 + (y[1] - y[0]) * self.pan;
        let half = (y[1] - y[0]) * 0.5 / self.zoom;
        let ax = Axes {
            rect,
            x,
            y: [center - half, center + half],
        };
        let mut extents = [0., order.len().saturating_sub(1) as f64];
        if stack && style.fit_edges {
            for (rank, &i) in order.iter().enumerate() {
                let t = &self.traces[i];
                let (a, b, _) = span(t, time, x);
                let sample = signal(t, time, amp, self.doc.rotation(i));
                let bounds = if amp { [-0.1, 0.9] } else { [-0.5, 0.5] };
                for j in a..b {
                    let mut v = sample(j) * scales[i];
                    if !v.is_finite() {
                        continue;
                    }
                    if style.clip {
                        v = v.clamp(bounds[0], bounds[1]);
                    }
                    extents[0] = extents[0].min(rank as f64 + v);
                    extents[1] = extents[1].max(rank as f64 + v);
                }
            }
        }
        let layout = style.layout(rect, order.len(), extents);
        let row_axes = |rank: usize| {
            if !stack {
                return ax;
            }
            Axes {
                rect: {
                    let r = layout.row(rank);
                    if amp {
                        r.translate(vec2(0., -0.4 * r.height()))
                    } else {
                        r
                    }
                },
                x,
                y: if amp { [-0.1, 0.9] } else { [-0.5, 0.5] },
            }
        };
        let axis_at = |pos: Pos2| {
            if !stack {
                return ax;
            }
            let first = row_axes(0).rect;
            let rank = ((first.bottom() - pos.y) / first.height()).floor() as usize;
            row_axes(rank.min(order.len() - 1))
        };
        relative |= (0..self.traces.len()).any(|i| {
            self.doc
                .record(i)
                .is_some_and(|r| r.params.rescale_data != self.doc.params.rescale_data)
        });
        let unit = if self.doc.params.rescale_data {
            "pT"
        } else {
            "raw units"
        };
        let yname = if relative {
            "Relative intensity".to_string()
        } else if time {
            format!("Signal ({unit})")
        } else {
            format!("Amplitude ({unit}/Hz)")
        };
        let mut grid = ax;
        grid.rect.min.x = row_axes(0).rect.left();
        grid.rect.max.x = row_axes(0).rect.right();
        ui.painter().rect_filled(rect, 0., Color32::WHITE);
        grid.draw(
            ui.painter(),
            if time { "Time (s)" } else { "Frequency (Hz)" },
            "",
            !matrix && !stack && !relative,
        );
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        let tag = if matrix { "Row" } else { &yname };
        let tag_box = ui.painter().text(
            rect.right_top() - vec2(0., 6.),
            Align2::RIGHT_BOTTOM,
            tag,
            FontId::proportional(12.),
            NAVY,
        );
        let caption = Rect::from_min_max(outer.min, pos2(tag_box.left() - 5., rect.top()));
        ui.painter()
            .with_clip_rect(caption.intersect(ui.clip_rect()))
            .text(
                outer.left_top() + vec2(3., 3.),
                Align2::LEFT_TOP,
                if self.doc.lab.math.kind == "Original" {
                    title
                } else {
                    format!("{}  ·  {}", self.doc.lab.math.kind, title)
                },
                FontId::proportional(12.),
                Color32::BLACK,
            );
        let row_painter = |axis: Axes| {
            let mut area = rect;
            if stack {
                area.min.x = axis.rect.left();
                area.max.x = axis.rect.right();
                if style.clip {
                    area = axis.rect;
                }
            }
            p.with_clip_rect(area.intersect(p.clip_rect()))
        };
        let angled = stack && style.angle != 0.;
        for rank in 0..if angled { order.len() } else { 1 } {
            let ax = row_axes(rank);
            let rect = if angled { ax.rect } else { rect };
            let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
            for (key, c) in [
                ("integral", TEAL),
                ("signal", TEAL),
                ("noise", color(1)),
                ("fit", color(3)),
                ("track", TEAL),
            ] {
                if !self.valid_region(key) {
                    continue;
                }
                if let Some(r) = self.doc.get(key) {
                    let a = ax.point(r[0], 0.).x;
                    let b = ax.point(r[1], 0.).x;
                    p.rect_filled(
                        Rect::from_min_max(pos2(a, rect.top()), pos2(b, rect.bottom())),
                        0.,
                        c.gamma_multiply(0.11),
                    );
                    for s in [a, b] {
                        p.vline(s, rect.y_range(), Stroke::new(1.0_f32, c));
                    }
                }
            }
            if self.mode == Mode::Integral {
                if let Some(list) = self
                    .doc
                    .record(self.targeted())
                    .and_then(|r| r.intervals.get(&self.doc.tab))
                {
                    for (n, b) in list.iter().enumerate() {
                        let l = ax.point(b[0], 0.).x;
                        let r = ax.point(b[1], 0.).x;
                        p.rect_filled(
                            Rect::from_min_max(pos2(l, rect.top()), pos2(r, rect.bottom())),
                            0.,
                            color(n + 1).gamma_multiply(0.11),
                        );
                        p.text(
                            pos2((l + r) * 0.5, rect.top() + 6.),
                            Align2::CENTER_TOP,
                            format!("I{}", n + 1),
                            FontId::proportional(11.),
                            color(n + 1),
                        );
                    }
                }
            }
            if !time && !amp && self.phase_panel {
                let x = ax.point(self.doc.lab.pivot, 0.).x;
                p.vline(x, rect.y_range(), Stroke::new(1.0_f32, color(1)));
                p.text(
                    pos2(x + 4., rect.top() + 4.),
                    Align2::LEFT_TOP,
                    "Pivot",
                    FontId::proportional(11.),
                    color(1),
                );
            }
            if !matrix && self.mode == Mode::Fit {
                for g in &self.doc.guesses {
                    p.circle_filled(pos2(ax.point(g.f0, 0.).x, rect.top() + 12.), 4.5, color(3));
                    p.vline(
                        ax.point(g.f0, 0.).x,
                        rect.y_range(),
                        Stroke::new(1.0_f32, color(3)),
                    );
                }
            }
        }

        let pointer = resp.hover_pos().filter(|v| rect.contains(*v));
        let mut near = None;
        let mut hit = None;
        let mut curve_hit: Option<(f32, usize)> = None;
        let pointer_mode = self.stack_pointer();
        let click = resp.interact_pointer_pos().filter(|_| resp.clicked());
        let row_mode = mode == StackMode::Stacked && self.stacked_page();
        let show_selection = self.export_image.is_none() || self.render_check.is_some();
        for (rank, &i) in order.iter().enumerate() {
            let t = &self.traces[i];
            let (a, b, dt) = span(t, time, x);
            let ax = row_axes(rank);
            let p = row_painter(ax);
            let scale = scales[i];
            let origin = if time { 0. } else { t.origin };
            let sample = signal(t, time, amp, self.doc.rotation(i));
            let point = |j: usize| ax.point(origin + j as f64 * dt, sample(j) * scale);
            if matrix {
                let height = rect.height() / order.len() as f32;
                let top = rect.bottom() - (rank + 1) as f32 * height;
                if !self.matrix() && pointer.is_some_and(|p| p.y >= top && p.y < top + height) {
                    hit = Some(i);
                }
                let step = (b - a).div_ceil(rect.width() as usize).max(1);
                for j in (a..b).step_by(step) {
                    let end = (j + step).min(b);
                    let value = (j..end)
                        .map(&sample)
                        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
                        .unwrap_or(0.);
                    let col = if value >= 0. {
                        Color32::from_rgb(186, 11, 26)
                    } else {
                        color(0)
                    };
                    let l = ax.point(origin + j as f64 * dt, 0.).x;
                    let r = ax.point(origin + end as f64 * dt, 0.).x;
                    let intensity = (value.abs() * scale * self.zoom / max).min(1.).sqrt() as f32;
                    p.rect_filled(
                        Rect::from_min_max(pos2(l, top), pos2(r + 0.25, top + height)),
                        0.,
                        col.gamma_multiply(intensity),
                    );
                }
                if height > 10. || i % ((12. / height).ceil() as usize).max(1) == 0 {
                    ui.painter().text(
                        pos2(rect.left() - 6., top + height / 2.),
                        Align2::RIGHT_CENTER,
                        (i + 1).to_string(),
                        FontId::proportional(11.),
                        NAVY,
                    );
                }
                p.hline(
                    rect.x_range(),
                    top,
                    Stroke::new(0.5_f32, Color32::LIGHT_GRAY),
                );
                continue;
            }
            if stack {
                let row = ax.rect;
                p.hline(
                    row.x_range(),
                    ax.point(x[0], 0.).y,
                    Stroke::new(0.55_f32, Color32::from_gray(209)),
                );
            }
            if row_mode {
                // Use exactly the highlighted band, including whitespace within it.
                let band = ax.rect.intersect(rect);
                if click.is_some_and(|pt| band.contains(pt)) {
                    hit = Some(i);
                }
                if show_selection && view.picked.contains(&i) {
                    p.rect_filled(band, 0., Color32::from_rgba_unmultiplied(57, 142, 234, 37));
                }
            }
            let pts = envelope(a, b, rect.width() as usize, point);
            if pts.len() > 1 {
                if pointer_mode && !row_mode {
                    if let Some(pos) = click.filter(|pos| p.clip_rect().contains(*pos)) {
                        let radius = 6.;
                        if let Some(d) = trace_distance(&pts, pos, radius) {
                            if curve_hit.is_none_or(|(prev, _)| d < prev) {
                                curve_hit = Some((d, i));
                            }
                        }
                    }
                }
                let overlay = batch && !stack;
                let active = self.active_trace == i || view.picked.contains(&i);
                let width = if overlay && active {
                    1.25 * style.width.clamp(1., 4.)
                } else {
                    1.25
                };
                let ink = if overlay && !active {
                    self.doc
                        .ink(i)
                        .gamma_multiply(style.secondary.clamp(0.1, 1.))
                } else {
                    self.doc.ink(i)
                };
                p.add(Shape::line(pts, Stroke::new(width, ink)));
            }
            if let Some(pos) = pointer.filter(|pt| p.clip_rect().contains(*pt)) {
                let j = ((ax.coord(pos.x) - origin) / dt).round() as usize;
                if j < b && j >= a {
                    let d = (point(j).y - pos.y).abs();
                    if near.is_none_or(|(distance, _, _)| d < distance) {
                        near = Some((d, i, sample(j)))
                    }
                }
            }
        }
        if let Some(pos) = click.filter(|_| {
            matches!(self.tool.as_str(), "Pointer" | "Zoom")
                && !self.studio.pick
                && self.studio.edit_peak.is_none()
                && self.stacked_page()
        }) {
            let mods = ui.input(|i| i.modifiers);
            let toggle = mods.command || mods.ctrl;
            if pointer_mode {
                if !row_mode {
                    hit = curve_hit.map(|(_, i)| i);
                }
                if !rect.contains(pos) || (row_mode && hit.is_none()) {
                    self.margin_click(mods);
                    hit = None;
                }
            } else if !matrix && !row_mode {
                hit = near.map(|(_, i, _)| i);
            }
            if let Some(i) = hit {
                if self.tool == "Pointer" && !toggle && !mods.shift {
                    self.select_one(i);
                    if resp.double_clicked() {
                        self.pages.options = false;
                        self.pages.adjust = true;
                    }
                } else {
                    self.focus_trace(i, toggle, mods.shift);
                }
            }
        }
        let transform = |row: &Value| {
            let i = row["index"].as_u64()? as usize;
            let rank = (*positions.get(i)?)?;
            let ax = row_axes(rank);
            Some((ax, scales[i], row_painter(ax)))
        };
        if !matrix && self.mode == Mode::Track {
            for row in &self.rows {
                let Some((ax, scale, p)) = transform(row) else {
                    continue;
                };
                for (j, c) in row["components"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    if let (Some(f), Some(h)) = (c["f0"].as_f64(), c["height"].as_f64()) {
                        let pt = ax.point(f, h * scale);
                        p.circle(pt, 4., color(j), Stroke::new(1.0_f32, Color32::WHITE));
                        if !batch || row["index"].as_u64() == Some(self.active_trace as u64) {
                            p.text(
                                pt - vec2(0., 6.),
                                Align2::CENTER_BOTTOM,
                                format!("P{}", j + 1),
                                FontId::proportional(11.),
                                color(j),
                            );
                        }
                    }
                }
            }
        }
        if !matrix && self.mode == Mode::Fit {
            for row in &self.rows {
                let Some((ax, scale, p)) = transform(row) else {
                    continue;
                };
                if self.studio.components {
                    for (j, c) in row["components"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .enumerate()
                    {
                        let pts: Vec<_> = curve(c).map(|[a, b]| ax.point(a, b * scale)).collect();
                        if pts.len() > 1 {
                            p.add(Shape::line(pts, Stroke::new(0.9_f32, color(j + 2))));
                        }
                    }
                }
                let pts = curve(row)
                    .map(|[a, b]| ax.point(a, b * scale))
                    .collect::<Vec<_>>();
                if pts.len() > 1 {
                    p.add(Shape::line(
                        pts,
                        Stroke::new(2.0_f32, Color32::from_rgb(222, 47, 83)),
                    ));
                }
            }
        }
        if let Some(pos) = pointer {
            let ax = axis_at(pos);
            if self.crosshair {
                p.vline(pos.x, rect.y_range(), Stroke::new(0.7_f32, Color32::GRAY));
                p.hline(rect.x_range(), pos.y, Stroke::new(0.5_f32, Color32::GRAY));
            }
            if let Some((_, i, v)) = near.filter(|_| !self.stacked_page() || self.tool == "Cursor")
            {
                let unit = if self
                    .doc
                    .record(i)
                    .map(|r| r.params.rescale_data)
                    .unwrap_or(self.doc.params.rescale_data)
                {
                    "pT"
                } else {
                    "raw units"
                };
                p.text(
                    rect.right_top() + vec2(-6., 6.),
                    Align2::RIGHT_TOP,
                    format!(
                        "#{}   {:.5} {}   ·   {:.5} {}",
                        i + 1,
                        row_axes(positions[i].unwrap_or_default()).coord(pos.x),
                        if time { "s" } else { "Hz" },
                        v,
                        if time {
                            unit
                        } else if unit == "pT" {
                            "pT/Hz"
                        } else {
                            "raw/Hz"
                        }
                    ),
                    FontId::monospace(11.),
                    NAVY,
                );
            }
            let (factor, now) = ui.input(|i| {
                let mut factor = 1.0_f64;
                for e in &i.events {
                    if let Event::Zoom(z) = e {
                        factor *= *z as f64;
                    }
                }
                (factor, i.time)
            });
            let fraction = ((pos.x - ax.rect.left()) / ax.rect.width()).clamp(0., 1.);
            if let Some(range) = pinch_range(x, fraction as f64, factor) {
                let id = resp.id.with("pinch_time");
                let previous = ui.data_mut(|d| {
                    let old = d.get_temp::<f64>(id);
                    d.insert_temp(id, now);
                    old
                });
                if previous.is_none_or(|t| now - t > 0.35) {
                    self.remember();
                }
                self.set_range(Some(range));
                ui.ctx().request_repaint();
            }
            let wheel = ui.input(|i| {
                if stack {
                    i.raw_scroll_delta.y
                } else {
                    i.smooth_scroll_delta.y
                }
            });
            if self.stacked_page() && ui.input(|i| i.modifiers.shift) {
                let delta = ui.input(|i| i.raw_scroll_delta.y + i.raw_scroll_delta.x);
                if delta != 0. {
                    self.step_trace(if delta > 0. { 1 } else { -1 });
                }
            } else if wheel != 0. {
                self.zoom = (self.zoom
                    * (wheel as f64
                        * if ui.input(|i| i.modifiers.command) {
                            0.0005
                        } else {
                            0.005
                        })
                    .exp())
                .clamp(0.02, 1e6)
            }
            if resp.double_clicked() && self.tool == "Zoom" {
                if self.stacked_page() {
                    self.pages.options = true;
                    self.pages.adjust = false;
                } else {
                    self.reset()
                }
            }
            if resp.clicked() && self.studio.pick {
                self.doc.lab.pivot = ax.coord(pos.x);
                self.write_phase();
                self.studio.pick = false;
                self.studio.dirty = true;
                self.measure(false);
            } else if resp.clicked() && self.studio.edit_peak.is_some() && self.mode == Mode::Track
            {
                let f = ax.coord(pos.x);
                if self
                    .doc
                    .get("track")
                    .is_some_and(|r| r[0] <= f && f <= r[1])
                {
                    self.assign_peak(self.studio.edit_peak.unwrap(), Some(f));
                } else {
                    self.status = "Choose a peak inside the tracking interval".into();
                }
            } else if resp.clicked() && self.tool == "Peaks" {
                let f0 = ax.coord(pos.x);
                if !self
                    .doc
                    .guesses
                    .iter()
                    .any(|g| (ax.point(g.f0, 0.).x - pos.x).abs() < 6.)
                    && self
                        .doc
                        .get("fit")
                        .is_some_and(|r| r[0] <= f0 && f0 <= r[1])
                {
                    self.doc.guesses.push(Guess {
                        f0,
                        ..Default::default()
                    });
                    self.store_regions();
                    self.measure(false)
                } else {
                    self.status = "Choose a fit range, then click inside it.".into()
                }
            }
        }
        // The default single-spectrum pointer pans without altering measurement regions.
        let direct_pan =
            self.tool == "Pointer" && self.mode == Mode::View && !self.stacked_page() && !matrix;
        if direct_pan && resp.double_clicked() {
            self.remember();
            self.set_range(None);
            self.zoom = 1.;
            self.pan = 0.;
            return;
        }
        if self.tool == "Pointer" && !direct_pan {
            return;
        }
        if self.tool == "Cursor" && ui.input(|i| i.pointer.primary_pressed()) {
            if let (Some((_, i, v)), Some(pos)) = (near, pointer) {
                self.session.cross =
                    Some((row_axes(positions[i].unwrap_or_default()).coord(pos.x), v));
            }
        }
        if self.tool == "Cursor" {
            if let Some((_, i, v)) = near {
                if let Some(pos) = resp.interact_pointer_pos().or(pointer) {
                    let f = row_axes(positions[i].unwrap_or_default()).coord(pos.x);

                    if resp.dragged() {
                        if let Some((f0, v0)) = self.session.cross {
                            let ratio = if v0.abs() > 1e-18 {
                                format!("{:.5}", v / v0)
                            } else {
                                "undefined".into()
                            };
                            self.session.cursor = format!(
                                "Δ {:.6} {}    Ratio {}",
                                (f - f0).abs(),
                                if time { "s" } else { "Hz" },
                                ratio
                            );
                            p.vline(
                                ax.point(f0, 0.).x,
                                rect.y_range(),
                                Stroke::new(1.0_f32, TEAL),
                            );
                        }
                    }
                }
            }
            p.text(
                rect.left_top() + vec2(6., 22.),
                Align2::LEFT_TOP,
                &self.session.cursor,
                FontId::monospace(12.),
                TEAL,
            );
            return;
        }
        if resp.drag_started() {
            if let Some(pt) = ui.input(|i| i.pointer.press_origin()) {
                let axis = axis_at(pt);
                let close = |f: f64| (axis.point(f, 0.).x - pt.x).abs() < 7.;
                self.session.handle = None;
                if self.mode == Mode::Track {
                    for row in &self.rows {
                        let Some(i) = row["index"].as_u64().map(|n| n as usize) else {
                            continue;
                        };
                        let Some(rank) = positions.get(i).copied().flatten() else {
                            continue;
                        };
                        let a = row_axes(rank);
                        for (j, p) in row["components"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .enumerate()
                        {
                            if let (Some(f), Some(h)) = (p["f0"].as_f64(), p["height"].as_f64()) {
                                if a.point(f, h * scales[i]).distance(pt) < 9. {
                                    self.active_trace = i;
                                    self.session.handle = Some(("assignment".into(), j));
                                }
                            }
                        }
                    }
                }
                if self.phase_panel && close(self.doc.lab.pivot) {
                    self.session.handle = Some(("pivot".into(), 0));
                } else if self.mode == Mode::Fit && self.tool == "Peaks" {
                    if let Some(j) = self.doc.guesses.iter().position(|g| close(g.f0)) {
                        self.session.handle = Some(("peak".into(), j));
                    }
                }
                if !direct_pan
                    && self.session.handle.is_none()
                    && !matches!(self.tool.as_str(), "Pan" | "Zoom")
                {
                    for k in ["fit", "integral", "track", "noise", "signal"] {
                        if self.valid_region(k) {
                            if let Some(b) = self.doc.get(k) {
                                if let Some(j) = b.iter().position(|&x| close(x)) {
                                    self.session.handle = Some((k.into(), j));
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some((key, j)) = self.session.handle.clone() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let f = axis_at(pos).coord(pos.x);
                if key == "assignment" {
                    if self
                        .doc
                        .get("track")
                        .is_some_and(|b| b[0] <= f && f <= b[1])
                    {
                        self.assign_peak(j, Some(f));
                    }
                    if resp.drag_stopped() || !ui.input(|s| s.pointer.any_down()) {
                        self.session.handle = None;
                        self.drag = None;
                    }
                    return;
                }
                if key == "pivot" {
                    self.doc.lab.pivot = f;
                    self.write_phase();
                } else if key == "peak" {
                    if self.doc.get("fit").is_some_and(|b| b[0] < f && f < b[1]) {
                        if let Some(g) = self.doc.guesses.get_mut(j) {
                            g.f0 = f;
                        }
                    }
                } else if let Some(mut b) = self.doc.get(&key) {
                    b[j] = f;
                    if b[0] < b[1] {
                        self.doc.set(&key, b);
                    }
                }
                self.rows.clear();
                self.studio.trend = Value::Null;
            }
            if resp.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                if key == "assignment" {
                    self.session.handle = None;
                    return;
                }
                if key != "pivot" {
                    self.store_regions();
                }
                self.session.handle = None;
                self.drag = None;
                self.measure(false);
            }
            return;
        }
        if resp.drag_started() {
            if let Some(start) = ui
                .input(|i| i.pointer.press_origin())
                .filter(|v| rect.contains(*v))
            {
                self.drag = Some((start, x, self.pan));
                if direct_pan
                    || matches!(
                        self.tool.as_str(),
                        "Pan" | "Zoom" | "Vertical zoom" | "Box zoom"
                    )
                {
                    self.remember()
                }
            }
        }
        if let (Some((start, original, pan)), Some(end)) = (self.drag, resp.interact_pointer_pos())
        {
            let ax = axis_at(start);
            if direct_pan || self.tool == "Pan" {
                let delta =
                    (end.x - start.x) as f64 / ax.rect.width() as f64 * (original[1] - original[0]);
                let left = (original[0] - delta).max(0.);
                self.set_range(Some([left, left + original[1] - original[0]]));
                if !stack {
                    self.pan = pan + (end.y - start.y) as f64 / rect.height() as f64 / self.zoom;
                }
            } else if matches!(self.tool.as_str(), "Vertical zoom" | "Box zoom") {
                let mut area = Rect::from_two_pos(start, end).intersect(rect);
                if self.tool == "Vertical zoom" {
                    area.min.x = rect.left();
                    area.max.x = rect.right();
                }
                p.rect_filled(area, 0., Color32::from_rgba_unmultiplied(23, 116, 176, 44));
                if resp.drag_stopped() && area.height() > 4. && area.width() > 4. {
                    if self.tool == "Box zoom" {
                        let range = [ax.coord(area.left()), ax.coord(area.right())];
                        if range[1] > range[0] {
                            self.set_range(Some(range));
                        }
                    }
                    if !stack {
                        self.pan += ((rect.center().y - area.center().y) / rect.height()) as f64
                            / self.zoom;
                    }
                    self.zoom =
                        (self.zoom * (rect.height() / area.height()) as f64).clamp(0.02, 1e6);
                }
            } else if self.tool != "Peaks" {
                let (a, b) = (start.x.min(end.x), start.x.max(end.x));
                p.rect_filled(
                    Rect::from_min_max(pos2(a, rect.top()), pos2(b, rect.bottom())),
                    0.,
                    Color32::from_rgba_unmultiplied(23, 116, 176, 44),
                );
                if resp.drag_stopped() && b - a > 3. {
                    let range = [ax.coord(a), ax.coord(b)];
                    if range[1] - range[0] > 1e-10 {
                        match self.tool.as_str() {
                            "Zoom" => {
                                self.set_range(Some(range));
                                self.pan = 0.;
                                if !stack {
                                    self.zoom = 1.
                                }
                            }
                            "Fit range" => {
                                self.doc.set("fit", range);
                                self.doc.guesses.clear();
                                self.store_regions();
                                self.measure(false);
                                self.tool = "Peaks".into();
                            }
                            _ => {
                                let key = self.tool.to_lowercase();
                                self.doc.set(&key, range);
                                self.store_regions();
                                if key == "signal" {
                                    self.tool = "Noise".into()
                                } else if key == "noise" {
                                    self.tool = "Zoom".into()
                                }
                                self.measure(false)
                            }
                        }
                    }
                }
            }
        }
        if resp.drag_stopped() {
            self.drag = None
        }
    }

    pub fn series(&mut self, ui: &mut Ui, h: f32) {
        let groups = self.plot_groups();
        let cumulative = self.mode == Mode::Integral && self.cumulative;
        let (outer, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        self.session.chart = Some(outer);
        let rect = plot_area(outer);
        let painter = ui.painter();
        painter.rect_filled(outer, 0., Color32::WHITE);
        if groups.values().all(Vec::is_empty) {
            painter.text(
                outer.center(),
                Align2::CENTER_CENTER,
                if self.busy {
                    "Calculating…"
                } else if self.rows.is_empty() {
                    "Select a region on the spectrum"
                } else {
                    "No complete values"
                },
                FontId::proportional(12.),
                NAVY,
            );
            return;
        }
        let mut x = [f64::INFINITY, f64::NEG_INFINITY];
        let mut y = x;
        let fitted: Vec<_> = if cumulative {
            vec![]
        } else {
            curve(&self.studio.trend).collect()
        };
        for [a, b] in groups
            .values()
            .flatten()
            .map(|q| [q.0, q.1])
            .chain(fitted.iter().copied())
        {
            x = [x[0].min(a), x[1].max(a)];
            y = [y[0].min(b), y[1].max(b)];
        }
        let range = |[a, b]: Range| {
            if a == b {
                [a - 0.5, b + 0.5]
            } else {
                limits(a, b)
            }
        };
        let ax = Axes {
            rect,
            x: range(x),
            y: range(y),
        };
        ax.draw(
            painter,
            if cumulative {
                "Frequency (Hz)"
            } else {
                &self.doc.axis
            },
            &self.metric_name(),
            true,
        );
        let p = painter.with_clip_rect(rect.intersect(ui.clip_rect()));
        let mut nearest = None;
        for (&k, points) in &groups {
            let line: Vec<_> = points.iter().map(|&(x, y, _)| ax.point(x, y)).collect();
            if line.len() > 1 {
                if self.mode == Mode::Track {
                    for (pt, pair) in line.windows(2).zip(points.windows(2)) {
                        if (pair[0].2.min(pair[1].2) + 1..pair[0].2.max(pair[1].2))
                            .all(|i| self.doc.channel(i) != self.doc.channel(pair[0].2))
                        {
                            p.line_segment([pt[0], pt[1]], Stroke::new(1.35_f32, color(k)));
                        }
                    }
                } else {
                    p.add(Shape::line(line.clone(), Stroke::new(1.35_f32, color(k))));
                }
            }
            if cumulative {
                continue;
            }
            for (pos, &(x, y, i)) in line.iter().zip(points) {
                p.circle_filled(*pos, 3.8, color(k));
                if i == self.active_trace {
                    p.circle_stroke(*pos, 6., Stroke::new(1.2_f32, NAVY));
                }
                if let Some(q) = resp.hover_pos() {
                    let d = pos.distance(q);
                    if d < 12. && nearest.is_none_or(|(dist, _, _, _, _)| d < dist) {
                        nearest = Some((d, i, k, x, y));
                    }
                }
            }
        }
        if !fitted.is_empty() {
            p.add(Shape::line(
                fitted.iter().map(|q| ax.point(q[0], q[1])).collect(),
                Stroke::new(2.0_f32, Color32::from_rgb(180, 20, 48)),
            ));
        }
        if let Some((_, i, k, x, y)) = nearest {
            if resp.clicked() {
                self.focus_trace(i, false, false);
                self.expanded = false;
                self.step_trace(0);
            }
            resp.on_hover_text(format!(
                "#{}   {}    X {:.5}    Y {:.6}",
                i + 1,
                self.line_name(k),
                x,
                y
            ));
        }
    }
}
fn curve(row: &Value) -> impl Iterator<Item = [f64; 2]> + '_ {
    row["curve"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some([p[0].as_f64()?, p[1].as_f64()?]))
}

#[test]
fn display_reduction_retains_narrow_extrema() {
    let points = envelope(0, 10000, 100, |i| {
        pos2(
            i as f32,
            match i {
                35 => -10.,
                46 => 8.,
                _ => 0.,
            },
        )
    });
    assert!(points.contains(&pos2(35., -10.)) && points.contains(&pos2(46., 8.)));
    assert!(points.windows(2).all(|p| p[0].x < p[1].x));
}

#[test]
fn superimposed_click_uses_drawn_segments() {
    let line = [pos2(5., 100.), pos2(6., 0.), pos2(20., 100.)];
    assert!(trace_distance(&line, pos2(5.5, 50.), 4.).unwrap() < 0.01);
    assert!(trace_distance(&line, pos2(19., 8.), 4.).is_none());
    assert!(trace_distance(&line, pos2(23., 100.), 4.).is_some());
}

#[test]
fn pinch_keeps_frequency_under_fingers() {
    let x = pinch_range([0., 100.], 0.25, 2.).unwrap();
    assert_eq!(x, [12.5, 62.5]);
    assert_eq!(pinch_range(x, 0.25, 0.5), Some([0., 100.]));
    assert_eq!(pinch_range([0., 10.], 0.5, 0.5), Some([0., 20.]));
    for z in [0., 1., f64::NAN, f64::INFINITY] {
        assert!(pinch_range(x, 0.5, z).is_none());
    }
}

#[test]
fn single_pointer_pans_without_creating_a_region() {
    let ctx = Context::default();
    let mut v = Viewer::new(&ctx, vec![]);
    v.add_pages(&["example.h5".into()]);
    v.traces = vec![Trace {
        nf: 5,
        df: 1.,
        re: vec![0., 1., 0., 1., 0.],
        im: vec![0.; 5],
        ..Default::default()
    }];
    v.freq = Some([1., 3.]);
    v.doc.tab = "fft_real".into();
    let mut frame = |events| {
        let _ = ctx.run(
            RawInput {
                events,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(740., 520.))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| v.spectrum(ui));
            },
        );
    };
    let a = pos2(360., 240.);
    let b = pos2(290., 240.);
    let press = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(vec![]);
    frame(vec![Event::PointerMoved(a), press(a, true)]);
    frame(vec![Event::PointerMoved(b)]);
    frame(vec![press(b, false)]);
    assert!(v.range()[0] > 1.);
    assert_eq!(v.mode, Mode::View);
    assert!(v.rows.is_empty());
    v.change_zoom(true);
    assert_eq!(v.range(), [1., 3.]);
}

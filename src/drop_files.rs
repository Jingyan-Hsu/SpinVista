use super::*;
use std::collections::BTreeSet;

pub struct PendingImport {
    pub seq: u64,
    pub title: Option<String>,
    pub map: bool,
    pub target: Option<DropTarget>,
}

// A catalog reply may arrive after the user has selected or moved another page.
pub struct DropTarget {
    index: usize,
    members: Vec<PathBuf>,
}

// Native file drags can suppress normal pointer events. egui's inner_rect
// and the returned screen position must both be in egui points.
#[cfg(target_os = "windows")]
fn screen_pointer(ctx: &Context) -> Option<Pos2> {
    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetCursorPos(point: *mut Point) -> i32;
    }
    let mut p = Point { x: 0, y: 0 };
    // SAFETY: p is writable for the duration of this synchronous call.
    (unsafe { GetCursorPos(&mut p) } != 0)
        .then(|| pos2(p.x as f32, p.y as f32) / ctx.pixels_per_point())
}

#[cfg(target_os = "macos")]
fn screen_pointer(ctx: &Context) -> Option<Pos2> {
    use std::ffi::c_void;
    #[repr(C)]
    struct Point {
        x: f64,
        y: f64,
    }
    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn CGEventCreate(source: *const c_void) -> *const c_void;
        fn CGEventGetLocation(event: *const c_void) -> Point;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(value: *const c_void);
    }
    // SAFETY: a null source requests the current system state. Release the
    // owned event once after reading its position in logical display points.
    unsafe {
        let event = CGEventCreate(std::ptr::null());
        if event.is_null() {
            return None;
        }
        let p = CGEventGetLocation(event);
        CFRelease(event);
        Some(pos2(p.x as f32, p.y as f32) / ctx.zoom_factor())
    }
}

fn drop_position(ctx: &Context) -> Option<Pos2> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    if let Some(window) = ctx.input(|i| i.viewport().inner_rect) {
        return screen_pointer(ctx).map(|p| p - window.min.to_vec2());
    }
    ctx.input(|i| i.pointer.hover_pos())
}

impl Viewer {
    fn drop_hit(&self, ctx: &Context) -> Option<(Rect, usize)> {
        let (rect, layer) = self.session.drop_zone?;
        let pos = drop_position(ctx)?;
        let index = self.doc.active?;
        let page = self.doc.pages.get(index)?;
        if !rect.contains(pos)
            || page.matrix
            || page.paths.is_empty()
            || ctx.layer_id_at(pos).is_some_and(|id| id != layer)
        {
            return None;
        }
        Some((rect, index))
    }

    pub fn handle_file_drop(&mut self, ctx: &Context) {
        let (hovering, dropped) = ctx.input_mut(|i| {
            let hovering = i.raw.hovered_files.iter().any(|f| {
                !f.path
                    .as_ref()
                    .is_some_and(|p| p.extension().is_some_and(|e| e == "json"))
            });
            (hovering, std::mem::take(&mut i.raw.dropped_files))
        });
        if !hovering && dropped.is_empty() {
            return;
        }
        let hit = self.drop_hit(ctx);
        if dropped.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
            if let Some((rect, _)) = hit {
                let p = ctx
                    .layer_painter(LayerId::new(Order::Tooltip, Id::new("stack-drop")))
                    .with_clip_rect(rect);
                p.rect_stroke(rect, 3., Stroke::new(2.0_f32, TEAL), StrokeKind::Inside);
                let label =
                    Rect::from_center_size(rect.center_top() + vec2(0., 24.), vec2(132., 30.));
                p.rect_filled(label, 5., TEAL);
                p.text(
                    label.center(),
                    Align2::CENTER_CENTER,
                    "Drop to stack",
                    FontId::proportional(15.),
                    Color32::WHITE,
                );
            }
            return;
        }
        let paths: Vec<_> = dropped.into_iter().filter_map(|f| f.path).collect();
        if !paths.is_empty() {
            let target = hit.map(|(_, index)| DropTarget {
                index,
                members: self.doc.pages[index].paths.clone(),
            });
            self.import_at(paths, None, target);
        }
    }

    pub fn stack_import(
        &mut self,
        target: DropTarget,
        groups: &BTreeMap<String, Vec<PathBuf>>,
    ) -> bool {
        let DropTarget { index, members } = target;
        let matches = |p: &pages::Page| !p.matrix && p.paths == members;
        let index = if self.doc.pages.get(index).is_some_and(matches) {
            index
        } else if let Some(i) = self.doc.pages.iter().position(matches) {
            i
        } else {
            return false;
        };

        // An X acquisition dropped on X contributes only X. If a file has
        // no matching key, include its available signals. Mixed stacks accept all.
        let records = &self.doc.lib.items;
        let key = members
            .first()
            .and_then(|id| records.get(id))
            .map(|r| r.group_key())
            .filter(|key| {
                members
                    .iter()
                    .all(|id| records.get(id).is_some_and(|r| r.group_key() == *key))
            });
        let virtual_only =
            key.is_some() && members.iter().all(|id| records[id].math.kind == "Virtual");
        let matched: BTreeSet<_> = key
            .as_ref()
            .and_then(|k| groups.get(k))
            .into_iter()
            .flatten()
            .map(|id| &records[id].files[0])
            .collect();
        let mut wanted: BTreeSet<_> = members.iter().collect();
        for (k, ids) in groups {
            for id in ids {
                if Some(k) == key.as_ref()
                    || (!virtual_only && !matched.contains(&records[id].files[0]))
                {
                    wanted.insert(id);
                }
            }
        }
        // The worker returns traces in document order, including for previously imported files.
        let merged: Vec<_> = self
            .doc
            .list
            .iter()
            .filter(|e| wanted.contains(&e.path))
            .map(|e| e.path.clone())
            .collect();
        if merged.len() == members.len() {
            self.status = if virtual_only && matched.is_empty() {
                "No matching virtual key in the imported files"
            } else {
                "These spectra are already on this page"
            }
            .into();
            return true;
        }
        if self.mode != Mode::View {
            self.set_mode(Mode::View);
        }
        let active = if members.len() == 1 {
            if let Some(i) = self
                .doc
                .pages
                .iter()
                .position(|p| !p.matrix && p.paths == merged)
            {
                i
            } else {
                let mut page = self.doc.pages[index].clone();
                page.title = None;
                page.paths = merged;
                page.remap(&members);
                self.doc.pages.push(page);
                self.doc.pages.len() - 1
            }
        } else {
            let page = &mut self.doc.pages[index];
            page.paths = merged;
            page.remap(&members);
            index
        };
        self.session.collapsed.remove("stack");
        self.navigator = true;
        self.search.clear();
        self.activate(active, false, false);
        self.set_display(StackMode::Stacked);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn catalog(v: &mut Viewer, rows: Value, index: Option<usize>) {
        let target = index.map(|index| DropTarget {
            index,
            members: v.doc.pages[index].paths.clone(),
        });
        v.finish_import(json!({"catalog":rows}), None, false, target)
    }
    #[test]
    fn drop_uses_original_page_and_preserves_focus_when_adding_earlier_spectra() {
        let mut v = Viewer::new(&Context::default(), vec![]);
        catalog(
            &mut v,
            json!([{"path":"one.h5","key":"X"},{"path":"two.h5","key":"X"},{"path":"two.h5","key":"Z"}]),
            None,
        );
        // An import onto page 2 can complete while page 1 is active.
        catalog(
            &mut v,
            json!([{"path":"three.h5","key":"X"},{"path":"three.h5","key":"Z"}]),
            Some(1),
        );
        let i = v.doc.active.unwrap();
        assert_eq!(
            v.doc.pages[i].paths,
            vec![v.doc.list[1].path.clone(), v.doc.list[3].path.clone()]
        );
        assert_eq!(v.doc.pages.len(), 6);
        let view = &mut v.doc.pages[i].view;
        view.focus = 1;
        view.hidden.insert(0);
        view.picked.insert(1);
        catalog(&mut v, json!([{"path":"one.h5","key":"X"}]), Some(i));
        assert_eq!(v.doc.active, Some(i));
        assert_eq!(v.doc.pages.len(), 6);
        let view = &v.doc.pages[i].view;
        assert_eq!(view.focus, 2);
        assert!(view.hidden.contains(&1));
        assert!(view.picked.contains(&2));
        catalog(&mut v, json!([{"path":"one.h5","key":"X"}]), Some(i));
        assert_eq!(v.doc.pages[i].paths.len(), 3);
    }

    #[test]
    fn drop_keeps_unmatched_files_and_skips_removed_target() {
        let mut v = Viewer::new(&Context::default(), vec![]);
        catalog(&mut v, json!([{"path":"a.h5","key":"X"}]), None);
        catalog(
            &mut v,
            json!([{"path":"b.h5","key":"X"},{"path":"b.h5","key":"Z"},{"path":"c.h5","key":"Z"}]),
            Some(0),
        );
        let i = v.doc.active.unwrap();
        assert_eq!(v.doc.pages[i].paths.len(), 3);
        assert_eq!(v.doc.list.len(), 4);
        let target = DropTarget {
            index: i,
            members: v.doc.pages.remove(i).paths,
        };
        v.activate(0, false, false);
        v.finish_import(
            json!({"catalog":[{"path":"d.h5","key":"X"}]}),
            None,
            false,
            Some(target),
        );
        assert!(v.doc.pages.iter().all(|p| p.paths.len() == 1));
    }
}

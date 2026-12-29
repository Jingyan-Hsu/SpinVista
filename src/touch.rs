use eframe::egui::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;

thread_local! {
    static INPUT: RefCell<(Option<Context>, Vec<Event>)> = const { RefCell::new((None,Vec::new())) };
}
extern "C" {
    fn zulf_install(view: *mut std::ffi::c_void);
}
pub fn install(cc: &eframe::CreationContext<'_>) {
    if let Ok(handle) = cc.window_handle() {
        if let RawWindowHandle::AppKit(h) = handle.as_raw() {
            INPUT.with(|q| q.borrow_mut().0 = Some(cc.egui_ctx.clone()));
            // The creation callback and AppKit recognizers run on the main thread.
            unsafe { zulf_install(h.ns_view.as_ptr()) }
        }
    }
}

#[no_mangle]
extern "C" fn zulf_input(kind: i32, x: f64, y: f64, dx: f64, dy: f64) {
    INPUT.with(|q| {
        let Some(ctx) = q.borrow().0.clone() else {
            return;
        };
        let scale = ctx.zoom_factor();
        let p = pos2(x as f32, y as f32) / scale;
        let delta = vec2(dx as f32, dy as f32) / scale;
        enqueue(&mut q.borrow_mut().1, kind, p, delta, dx as f32);
        ctx.request_repaint();
    });
}

fn enqueue(out: &mut Vec<Event>, kind: i32, p: Pos2, d: Vec2, factor: f32) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    match kind {
        0 => out.extend([Event::PointerMoved(p), button(p, true), button(p, false)]),
        1 => out.extend([
            Event::PointerMoved(p - d),
            button(p - d, true),
            Event::PointerMoved(p),
        ]),
        2 => out.push(Event::PointerMoved(p)),
        3 | 5 => out.extend([Event::PointerMoved(p), button(p, false), Event::PointerGone]),
        4 => out.extend([
            Event::PointerMoved(p),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: d,
                modifiers: Modifiers::NONE,
            },
        ]),
        6 => out.extend([Event::PointerMoved(p), Event::Zoom(factor)]),
        _ => (),
    }
}
pub fn drain(raw: &mut RawInput) {
    INPUT.with(|q| raw.events.append(&mut q.borrow_mut().1));
}

#[test]
fn tap_activates_button_once_without_prior_hover() {
    let ctx = Context::default();
    let mut p = Pos2::ZERO;
    let mut clicks = 0;
    for frame in 0..3 {
        let mut input = RawInput::default();
        if frame == 1 {
            enqueue(&mut input.events, 0, p, Vec2::ZERO, 0.);
        }
        let _ = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                let r = ui.button("Open");
                p = r.rect.center();
                if r.clicked() {
                    clicks += 1;
                }
            });
        });
    }
    assert_eq!(clicks, 1);
}

#[test]
fn drag_scroll_and_pinch_have_distinct_events() {
    let mut events = vec![];
    let p = pos2(30., 40.);
    let d = vec2(4., 8.);
    for kind in [1, 2, 3, 4, 6] {
        enqueue(&mut events, kind, p, d, 1.5);
    }
    assert!(matches!(events[1],Event::PointerButton{pressed:true,pos,..} if pos==p-d));
    assert!(matches!(
        events[5],
        Event::PointerButton { pressed: false, .. }
    ));
    assert!(matches!(events[8],Event::MouseWheel{delta,..} if delta==d));
    assert!(matches!(events[10], Event::Zoom(1.5)));
}

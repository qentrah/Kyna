//! Rust widget and event runtime used by compiled Kyna GUI applications.
#[cfg(target_os = "android")]
mod android_loop;
mod render;
use eframe::egui;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    time::{Duration, Instant},
};

#[cfg(target_os = "android")]
pub use android_activity::AndroidApp;
#[cfg(target_os = "android")]
pub use android_loop::set_android_app;

#[cfg(target_os = "android")]
fn android_log(text: &std::ffi::CStr) {
    use std::ffi::{c_char, c_int};
    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }
    // liblog borrows both NUL-terminated strings for the duration of this call.
    unsafe {
        __android_log_write(4, c"Kyna".as_ptr(), text.as_ptr());
    }
}

/// Run the compiled program on Android's NativeActivity thread.
#[cfg(target_os = "android")]
pub fn android_entry(app: AndroidApp, program: impl FnOnce()) {
    set_android_app(app);
    android_log(c"KYNA_ANDROID_STARTED");
    program();
    android_log(c"KYNA_ANDROID_SMOKE_OK");
}

enum Widget {
    Window(String, [f32; 2]),
    Row,
    Column,
    Panel,
    Label(String),
    Input(String),
    Checkbox(String, bool, Rc<dyn Fn()>),
    Button(String, Rc<dyn Fn()>),
    Drawing(Vec<egui::Pos2>, egui::Color32),
}
struct Node {
    widget: Widget,
    children: Vec<i64>,
}
type Lifecycle = Rc<dyn Fn(&str)>;
enum Subscription {
    Timer(Instant, Rc<dyn Fn()>),
    Lifecycle(Lifecycle),
}
#[derive(Default)]
struct State {
    next: i64,
    nodes: BTreeMap<i64, Node>,
    windows: Vec<i64>,
    subscriptions: BTreeMap<i64, Subscription>,
    running: bool,
    close: bool,
    icon: Option<egui::IconData>,
}
// Compiled applications use the thread's default state. Embedders activate the
// state of their own session while evaluating GUI operations and callbacks.
#[derive(Default, Clone)]
pub struct GuiSession(Rc<RefCell<State>>);

thread_local! { static ACTIVE: RefCell<GuiSession> = RefCell::default(); }

impl GuiSession {
    pub fn activate(&self) -> ActiveSession {
        ActiveSession(ACTIVE.replace(self.clone()))
    }
}

#[must_use]
pub struct ActiveSession(GuiSession);
impl Drop for ActiveSession {
    fn drop(&mut self) {
        ACTIVE.replace(self.0.clone());
    }
}

fn current() -> Rc<RefCell<State>> {
    ACTIVE.with_borrow(|session| session.0.clone())
}

fn with_state<T>(f: impl FnOnce(&State) -> T) -> T {
    f(&current().borrow())
}
fn with_state_mut<T>(f: impl FnOnce(&mut State) -> T) -> T {
    f(&mut current().borrow_mut())
}

type GuiResult<T> = Result<T, String>;
fn insert(parent: Option<i64>, widget: Widget) -> GuiResult<i64> {
    with_state_mut(|s| {
        let id = s.next.checked_add(1).ok_or("GUI handle space exhausted")?;
        if let Some(parent) = parent {
            let node = s.nodes.get_mut(&parent).ok_or("unknown GUI parent")?;
            if !matches!(
                node.widget,
                Widget::Window(..) | Widget::Row | Widget::Column | Widget::Panel
            ) {
                return Err("GUI parent must be a window or layout".into());
            }
            node.children.push(id);
        } else {
            s.windows.push(id);
        }
        s.next = id;
        s.nodes.insert(
            id,
            Node {
                widget,
                children: vec![],
            },
        );
        Ok(id)
    })
}

pub fn window(title: &str, width: i64, height: i64) -> GuiResult<i64> {
    if ![width, height]
        .iter()
        .all(|n| (1..=i32::MAX as i64).contains(n))
    {
        return Err("window dimensions must be positive 32-bit integers".into());
    }
    insert(
        None,
        Widget::Window(title.into(), [width as f32, height as f32]),
    )
}
pub fn row(parent: i64) -> GuiResult<i64> {
    insert(Some(parent), Widget::Row)
}
pub fn panel(parent: i64) -> GuiResult<i64> {
    insert(Some(parent), Widget::Panel)
}
pub fn column(parent: i64) -> GuiResult<i64> {
    insert(Some(parent), Widget::Column)
}
pub fn input(parent: i64, value: &str) -> GuiResult<i64> {
    insert(Some(parent), Widget::Input(value.into()))
}
pub fn text(parent: i64, value: &str) -> GuiResult<i64> {
    insert(Some(parent), Widget::Label(value.into()))
}
pub fn checkbox(parent: i64, label: &str, callback: impl Fn() + 'static) -> GuiResult<i64> {
    insert(
        Some(parent),
        Widget::Checkbox(label.into(), false, Rc::new(callback)),
    )
}
pub fn set_checked(handle: i64, value: bool) -> GuiResult<()> {
    with_state_mut(
        |s| match &mut s.nodes.get_mut(&handle).ok_or("unknown GUI item")?.widget {
            Widget::Checkbox(_, checked, _) => {
                *checked = value;
                Ok(())
            }
            _ => Err("GUI item is not a checkbox".into()),
        },
    )
}
pub fn button(parent: i64, label: &str, callback: impl Fn() + 'static) -> GuiResult<i64> {
    insert(
        Some(parent),
        Widget::Button(label.into(), Rc::new(callback)),
    )
}
pub fn set_text(handle: i64, value: &str) -> GuiResult<()> {
    with_state_mut(
        |s| match &mut s.nodes.get_mut(&handle).ok_or("unknown GUI item")?.widget {
            Widget::Input(text)
            | Widget::Label(text)
            | Widget::Checkbox(text, _, _)
            | Widget::Button(text, _) => {
                value.clone_into(text);
                Ok(())
            }
            _ => Err("GUI item does not contain text".into()),
        },
    )
}
pub fn read(handle: i64) -> GuiResult<String> {
    with_state(
        |s| match &s.nodes.get(&handle).ok_or("unknown GUI item")?.widget {
            Widget::Input(s)
            | Widget::Label(s)
            | Widget::Checkbox(s, _, _)
            | Widget::Button(s, _) => Ok(s.clone()),
            _ => Ok(String::new()),
        },
    )
}
pub fn draw(parent: i64, points: &[[f64; 2]], color: &str) -> GuiResult<i64> {
    let color =
        egui::Color32::from_hex(color).map_err(|_| format!("invalid drawing color {color:?}"))?;
    let mut vertices = Vec::with_capacity(points.len());
    for &[x, y] in points {
        let point = egui::pos2(x as f32, y as f32);
        if !point.is_finite() {
            return Err("drawing coordinates must be finite".into());
        }
        vertices.push(point);
    }
    insert(Some(parent), Widget::Drawing(vertices, color))
}
fn subscribe(event: Subscription) -> GuiResult<i64> {
    with_state_mut(|s| {
        s.next = s.next.checked_add(1).ok_or("GUI handle space exhausted")?;
        s.subscriptions.insert(s.next, event);
        Ok(s.next)
    })
}
pub fn after(ms: i64, callback: impl Fn() + 'static) -> GuiResult<i64> {
    if !(0..=i32::MAX as i64).contains(&ms) {
        return Err("timer duration is out of range".into());
    }
    subscribe(Subscription::Timer(
        Instant::now() + Duration::from_millis(ms as u64),
        Rc::new(callback),
    ))
}
pub fn unsubscribe(id: i64) -> GuiResult<()> {
    with_state_mut(|s| {
        s.subscriptions
            .remove(&id)
            .map(drop)
            .ok_or_else(|| "unknown event subscription".into())
    })
}
pub fn on_lifecycle(callback: impl Fn(&str) + 'static) -> GuiResult<i64> {
    subscribe(Subscription::Lifecycle(Rc::new(callback)))
}
pub fn icon(path: &str) -> GuiResult<()> {
    let img = image::open(path)
        .map_err(|e| format!("expected a readable local image: {e}"))?
        .into_rgba8();
    let (width, height) = img.dimensions();
    with_state_mut(|s| {
        s.icon = Some(egui::IconData {
            rgba: img.into_raw(),
            width,
            height,
        })
    });
    Ok(())
}
pub fn quit() {
    with_state_mut(|s| s.close = true);
}
pub fn run() -> GuiResult<()> {
    struct Running;
    impl Drop for Running {
        fn drop(&mut self) {
            with_state_mut(|s| s.running = false);
        }
    }
    with_state_mut(|s| {
        if s.running {
            return Err("GUI event loop is already running".to_owned());
        }
        s.running = true;
        s.close = false;
        Ok(())
    })?;
    let _running = Running;
    // Timers can be registered before a window exists. A callback can open
    // the first window, at which point the platform event loop takes over.
    let root = loop {
        if with_state(|s| s.close) {
            return Ok(());
        }
        if let Some(id) = with_state(|s| s.windows.first().copied()) {
            break id;
        }
        let next = with_state(|s| {
            s.subscriptions
                .iter()
                .filter_map(|(&id, sub)| match sub {
                    Subscription::Timer(at, _) => Some((*at, id)),
                    _ => None,
                })
                .min()
        });
        let Some((at, id)) = next else {
            return Ok(());
        };
        std::thread::sleep(at.saturating_duration_since(Instant::now()));
        let timer = with_state_mut(|s| s.subscriptions.remove(&id));
        if let Some(Subscription::Timer(_, callback)) = timer {
            callback();
        }
    };
    let (title, viewport) = with_state(|s| {
        let Widget::Window(title, size) = &s.nodes[&root].widget else {
            unreachable!()
        };
        let mut viewport = egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(*size);
        if let Some(icon) = &s.icon {
            viewport = viewport.with_icon(icon.clone());
        }
        (title.clone(), viewport)
    });
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    #[cfg(target_os = "android")]
    return android_loop::run(&title, options, root);

    #[cfg(not(target_os = "android"))]
    let layout_start = std::env::var_os("KYNA_GUI_MEASURE_LAYOUT").map(|_| Instant::now());
    #[cfg(not(target_os = "android"))]
    eframe::run_native(
        &title,
        options,
        Box::new(move |_| {
            Ok(Box::new(
                render::App::new(root).with_layout_timing(layout_start),
            ))
        }),
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_handles_and_event_lifetimes() {
        let win = window("test", 640, 480).unwrap();
        let layout = column(win).unwrap();
        let field = input(layout, "Kyna").unwrap();
        assert_eq!(read(field).unwrap(), "Kyna");
        assert!(input(field, "invalid parent").is_err());
        assert!(window("bad", -1, 100).is_err());
        let callback = Rc::new(());
        let captured = callback.clone();
        let timer = after(10, move || {
            let _ = &captured;
        })
        .unwrap();
        assert_eq!(Rc::strong_count(&callback), 2);
        unsubscribe(timer).unwrap();
        assert_eq!(Rc::strong_count(&callback), 1);
        assert!(unsubscribe(timer).is_err());
    }
}

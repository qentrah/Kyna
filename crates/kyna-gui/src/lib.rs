//! Rust widget and event runtime used by compiled Kyna GUI applications.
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
thread_local! {static ANDROID:RefCell<Option<AndroidApp>>=const{RefCell::new(None)};}
#[cfg(target_os = "android")]
pub fn set_android_app(app: AndroidApp) {
    ANDROID.with(|slot| slot.replace(Some(app)));
}

/// Run the compiled program on Android's NativeActivity thread.
#[cfg(target_os = "android")]
pub fn android_entry(app: AndroidApp, program: impl FnOnce()) {
    use std::ffi::{c_char, c_int, CStr};
    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }
    fn marker(text: &CStr) {
        // liblog only borrows these NUL-terminated strings during this call.
        unsafe {
            __android_log_write(4, c"Kyna".as_ptr(), text.as_ptr());
        }
    }
    set_android_app(app);
    marker(c"KYNA_ANDROID_STARTED");
    program();
    marker(c"KYNA_ANDROID_SMOKE_OK");
}

enum Widget {
    Window(String, [f32; 2]),
    Row,
    Column,
    Label(String),
    Input(String),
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
thread_local! {static STATE:RefCell<State>=RefCell::default();}
type GuiResult<T> = Result<T, String>;
fn insert(parent: Option<i64>, widget: Widget) -> GuiResult<i64> {
    STATE.with_borrow_mut(|s| {
        let id = s.next.checked_add(1).ok_or("GUI handle space exhausted")?;
        if let Some(parent) = parent {
            let node = s.nodes.get_mut(&parent).ok_or("unknown GUI parent")?;
            if !matches!(
                node.widget,
                Widget::Window(..) | Widget::Row | Widget::Column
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
pub fn column(parent: i64) -> GuiResult<i64> {
    insert(Some(parent), Widget::Column)
}
pub fn input(parent: i64, value: &str) -> GuiResult<i64> {
    insert(Some(parent), Widget::Input(value.into()))
}
pub fn text(parent: i64, value: &str) -> GuiResult<i64> {
    insert(Some(parent), Widget::Label(value.into()))
}
pub fn button(parent: i64, label: &str, callback: impl Fn() + 'static) -> GuiResult<i64> {
    insert(
        Some(parent),
        Widget::Button(label.into(), Rc::new(callback)),
    )
}
pub fn read(handle: i64) -> GuiResult<String> {
    STATE.with_borrow(
        |s| match &s.nodes.get(&handle).ok_or("unknown GUI item")?.widget {
            Widget::Input(s) | Widget::Label(s) | Widget::Button(s, _) => Ok(s.clone()),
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
    STATE.with_borrow_mut(|s| {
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
    STATE.with_borrow_mut(|s| {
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
    let img = image::open(path).map_err(|e| e.to_string())?.into_rgba8();
    let (width, height) = img.dimensions();
    STATE.with_borrow_mut(|s| {
        s.icon = Some(egui::IconData {
            rgba: img.into_raw(),
            width,
            height,
        })
    });
    Ok(())
}
pub fn quit() {
    STATE.with_borrow_mut(|s| s.close = true);
}
pub fn run() -> GuiResult<()> {
    let (root, title, viewport) = STATE.with_borrow_mut(|s| -> GuiResult<_> {
        if s.running {
            return Err("GUI event loop is already running".into());
        }
        let root = *s
            .windows
            .first()
            .ok_or("create a GUI window before calling guiRun")?;
        let Widget::Window(title, size) = &s.nodes[&root].widget else {
            unreachable!()
        };
        let mut viewport = egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(*size);
        if let Some(icon) = &s.icon {
            viewport = viewport.with_icon(icon.clone());
        }
        s.running = true;
        s.close = false;
        Ok((root, title.clone(), viewport))
    })?;
    let options = eframe::NativeOptions {
        viewport,
        #[cfg(target_os = "android")]
        android_app: ANDROID.with_borrow(Clone::clone),
        ..Default::default()
    };
    let result = eframe::run_native(
        &title,
        options,
        Box::new(move |_| Ok(Box::new(render::App::new(root)))),
    );
    STATE.with_borrow_mut(|s| s.running = false);
    result.map_err(|e| e.to_string())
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

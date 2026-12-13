use super::{as_float, fail, function_arity, native_callback, Array, Globals, Null, Text, Value};

fn gui_result<T>(r: Result<T, String>) -> T {
    r.unwrap_or_else(|m| fail("KNATIVE1003", &m))
}
pub fn gui_window(title: Text, w: i64, h: i64) -> i64 {
    gui_result(kyna_gui::window(&title, w, h))
}
pub fn gui_row(parent: i64) -> i64 {
    gui_result(kyna_gui::row(parent))
}
pub fn gui_column(parent: i64) -> i64 {
    gui_result(kyna_gui::column(parent))
}
pub fn gui_input(parent: i64, text: Text) -> i64 {
    gui_result(kyna_gui::input(parent, &text))
}
pub fn gui_text(parent: i64, text: Text) -> i64 {
    gui_result(kyna_gui::text(parent, &text))
}
pub fn gui_panel(parent: i64) -> i64 {
    gui_result(kyna_gui::panel(parent))
}
pub fn gui_set_text(item: i64, text: Text) -> Null {
    gui_result(kyna_gui::set_text(item, &text));
    Null
}
pub fn gui_read(item: i64) -> Text {
    gui_result(kyna_gui::read(item)).into()
}
pub fn gui_icon(path: Text) -> Null {
    gui_result(kyna_gui::icon(&path));
    Null
}
fn gui_callback(
    globals: &Globals,
    depth: usize,
    callback: Value,
    arity: usize,
) -> impl Fn(Vec<Value>) {
    if !matches!(
        &callback,
        Value::Function(..) | Value::Closure(..) | Value::Bound(..)
    ) || function_arity(&callback) != arity
    {
        fail("KNATIVE1003", "GUI callback has an incompatible signature");
    }
    let globals = globals.clone();
    move |args| {
        let result = native_callback(&globals, callback.clone(), depth + 1, args);
        if !matches!(result, Value::Null(_)) {
            fail("KNATIVE1004", "GUI callback must return void");
        }
    }
}
pub fn gui_after(g: &Globals, depth: usize, ms: i64, f: Value) -> i64 {
    let callback = gui_callback(g, depth, f, 0);
    gui_result(kyna_gui::after(ms, move || callback(vec![])))
}
pub fn gui_set_checked(item: i64, value: bool) -> Null {
    gui_result(kyna_gui::set_checked(item, value));
    Null
}
pub fn gui_checkbox(g: &Globals, depth: usize, parent: i64, text: Text, f: Value) -> i64 {
    let callback = gui_callback(g, depth, f, 0);
    gui_result(kyna_gui::checkbox(parent, &text, move || callback(vec![])))
}
pub fn gui_button(g: &Globals, depth: usize, parent: i64, text: Text, f: Value) -> i64 {
    let callback = gui_callback(g, depth, f, 0);
    gui_result(kyna_gui::button(parent, &text, move || callback(vec![])))
}
pub fn gui_on_lifecycle(g: &Globals, depth: usize, f: Value) -> i64 {
    let callback = gui_callback(g, depth, f, 1);
    gui_result(kyna_gui::on_lifecycle(move |s| {
        callback(vec![Value::Text(s.into())])
    }))
}
pub fn gui_unsubscribe(id: i64) -> Null {
    gui_result(kyna_gui::unsubscribe(id));
    Null
}
pub fn gui_draw(parent: i64, points: Array, color: Text) -> i64 {
    let mut out = Vec::new();
    for pair in points.0.borrow().iter() {
        let Value::Array(coords) = pair else {
            fail("KNATIVE1003", "drawing points require two coordinates")
        };
        let coords = coords.0.borrow();
        if coords.len() != 2 {
            fail("KNATIVE1003", "drawing points require two coordinates")
        }
        out.push([as_float(&coords[0]).0, as_float(&coords[1]).0]);
    }
    gui_result(kyna_gui::draw(parent, &out, &color))
}
pub fn gui_run() -> Null {
    gui_result(kyna_gui::run());
    Null
}
pub fn gui_quit() -> Null {
    kyna_gui::quit();
    Null
}

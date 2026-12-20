use super::{array, as_float, fail, Array, Float, FromValue, Null, RefCell, Text, Value};

fn science_result<T>(r: Result<T, String>) -> T {
    r.unwrap_or_else(|s| fail("KNATIVE1003", &s))
}
fn scientific_coordinate(v: &Value) -> f64 {
    let n = as_float(v).0;
    if !n.is_finite() {
        fail("KNATIVE1003", "expected finite coordinates");
    }
    n
}
fn scientific_row(a: Array) -> Vec<f64> {
    a.0.borrow().iter().map(scientific_coordinate).collect()
}
fn scientific_matrix(a: Array) -> Vec<Vec<f64>> {
    a.0.borrow()
        .iter()
        .map(|v| scientific_row(Array::from_value(v.clone())))
        .collect()
}
fn point(a: Array) -> [f64; 2] {
    let values = a.0.borrow();
    if values.len() != 2 {
        fail("KNATIVE1003", "expected 2 coordinates");
    }
    [
        scientific_coordinate(&values[0]),
        scientific_coordinate(&values[1]),
    ]
}
fn real_array(values: impl IntoIterator<Item = f64>) -> Array {
    array(values.into_iter().map(|n| Value::Float(Float(n))).collect())
}
fn point_array(p: Vec<[f64; 2]>) -> Array {
    array(p.into_iter().map(|v| Value::Array(real_array(v))).collect())
}
pub fn geometry_orientation(a: Array, b: Array, c: Array) -> i64 {
    kyna_science::orientation(point(a), point(b), point(c))
}
pub fn geometry_distance(a: Array, b: Array) -> Float {
    Float(kyna_science::distance(point(a), point(b)))
}
pub fn geometry_intersection(a: Array, b: Array, c: Array, d: Array) -> Array {
    point_array(kyna_science::intersection(
        point(a),
        point(b),
        point(c),
        point(d),
    ))
}
pub fn geometry_hull(a: Array) -> Array {
    point_array(kyna_science::hull(
        a.0.borrow()
            .iter()
            .map(|v| point(Array::from_value(v.clone())))
            .collect(),
    ))
}

enum ScientificResource {
    Mesh(kyna_science::Mesh),
    Model(kyna_science::Regression),
}
thread_local! {static SCIENCE:RefCell<Vec<Option<ScientificResource>>>=const {RefCell::new(Vec::new())};}
fn store_resource(r: ScientificResource) -> i64 {
    SCIENCE.with_borrow_mut(|s| {
        s.push(Some(r));
        s.len() as i64
    })
}
fn resource<T>(id: i64, action: impl FnOnce(&ScientificResource) -> T) -> T {
    SCIENCE.with_borrow(|s| {
        match usize::try_from(id)
            .ok()
            .and_then(|i| i.checked_sub(1))
            .and_then(|i| s.get(i))
            .and_then(Option::as_ref)
        {
            Some(r) => action(r),
            None => fail("KNATIVE1003", "unknown or disposed resource"),
        }
    })
}
pub fn geometry_load_mesh(path: Text) -> i64 {
    store_resource(ScientificResource::Mesh(science_result(
        kyna_science::Mesh::load(&path),
    )))
}
pub fn geometry_inspect_mesh(id: i64) -> Array {
    resource(id, |r| match r {
        ScientificResource::Mesh(m) => real_array(m.inspect()),
        _ => fail("KNATIVE1003", "expected triangle mesh"),
    })
}
pub fn geometry_volume(id: i64) -> Float {
    resource(id, |r| match r {
        ScientificResource::Mesh(m) => Float(science_result(m.volume())),
        _ => fail("KNATIVE1003", "expected triangle mesh"),
    })
}
pub fn ml_train(x: Array, y: Array) -> i64 {
    store_resource(ScientificResource::Model(science_result(
        kyna_science::Regression::train(&scientific_matrix(x), &scientific_row(y)),
    )))
}
pub fn ml_predict(id: i64, x: Array) -> Array {
    resource(id, |r| match r {
        ScientificResource::Model(m) => {
            real_array(science_result(m.predict(&scientific_matrix(x))))
        }
        _ => fail("KNATIVE1003", "expected regression model"),
    })
}
pub fn ml_dispose(id: i64) -> Null {
    resource(id, |r| {
        if !matches!(r, ScientificResource::Model(_)) {
            fail("KNATIVE1003", "expected regression model")
        }
    });
    SCIENCE.with_borrow_mut(|s| {
        s[id as usize - 1] = None;
    });
    Null
}

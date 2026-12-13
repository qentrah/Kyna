// Determine external roots by subtracting incoming heap edges from Rc strong counts.
use std::collections::HashMap;
use std::rc::Weak;

enum WeakNode {
    Array(Weak<ArrayData>),
    Capture(Weak<dyn TraceCapture>),
    Closure(Weak<Closure>),
    Object(Weak<RefCell<BTreeMap<Text, Value>>>, bool),
    Bound(Weak<BoundMethod>),
}
type NodeId = usize;
impl WeakNode {
    fn id(&self) -> NodeId {
        match self {
            Self::Capture(w) => w.as_ptr() as *const () as usize,
            Self::Closure(w) => w.as_ptr() as usize,
            Self::Array(w) => w.as_ptr() as usize,
            Self::Object(w, _) => w.as_ptr() as usize,
            Self::Bound(w) => w.as_ptr() as usize,
        }
    }
    fn strong(&self) -> usize {
        match self {
            Self::Capture(w) => w.strong_count(),
            Self::Closure(w) => w.strong_count(),
            Self::Array(w) => w.strong_count(),
            Self::Object(w, _) => w.strong_count(),
            Self::Bound(w) => w.strong_count(),
        }
    }
    fn edges(&self, mut visit: impl FnMut(NodeId)) {
        let mut inspect = |v: &Value| match v {
            Value::Bound(m) => visit(Rc::as_ptr(m) as usize),
            Value::Object(o) => visit(Rc::as_ptr(&o.0) as usize),
            Value::Closure(c) => visit(Rc::as_ptr(c) as usize),
            Value::Array(a) => visit(Rc::as_ptr(&a.0) as usize),
            _ => {}
        };
        match self {
            Self::Bound(w) => {
                if let Some(m) = w.upgrade() {
                    if let Value::Closure(c) = &m.target {
                        visit(Rc::as_ptr(c) as usize);
                    }
                    visit(Rc::as_ptr(&m.object.0) as usize);
                }
            }
            Self::Capture(w) => {
                if let Some(c) = w.upgrade() {
                    c.visit_values(&mut inspect);
                }
            }
            Self::Closure(w) => {
                if let Some(c) = w.upgrade() {
                    c.captured.iter().copied().for_each(visit);
                }
            }

            Self::Array(w) => {
                if let Some(a) = w.upgrade() {
                    a.borrow().iter().for_each(&mut inspect);
                }
            }
            Self::Object(w, _) => {
                if let Some(o) = w.upgrade() {
                    o.borrow().values().for_each(inspect);
                }
            }
        }
    }
    fn clear(&self) {
        match self {
            Self::Capture(w) => {
                if let Some(c) = w.upgrade() {
                    c.clear();
                }
            }
            Self::Closure(_) | Self::Bound(_) => {}

            Self::Array(w) => {
                if let Some(a) = w.upgrade() {
                    a.borrow_mut().clear();
                }
            }
            Self::Object(w, _) => {
                if let Some(o) = w.upgrade() {
                    o.borrow_mut().clear();
                }
            }
        }
    }
}
struct Heap {
    nodes: Vec<WeakNode>,
    next: usize,
    allocated: u64,
    collections: u64,
}
thread_local! {static HEAP:RefCell<Heap>=const{RefCell::new(Heap{nodes:Vec::new(),next:1024,allocated:0,collections:0})};}
fn track_node(node: WeakNode) {
    let collect = HEAP.with_borrow_mut(|h| {
        h.allocated += 1;
        h.nodes.push(node);
        h.nodes.len() >= h.next
    });
    if collect {
        collect_garbage();
    }
}
pub fn gc_stats() -> Text {
    HEAP.with_borrow(|h| {
        let (mut objects,mut arrays,mut captures,mut closures,mut bound,mut errors)=(0u64,0u64,0u64,0u64,0u64,0u64);
        for n in h.nodes.iter().filter(|n| n.strong() != 0) {
            let count = match n {
                WeakNode::Array(_) => &mut arrays, WeakNode::Object(_,false) => &mut objects, WeakNode::Object(_,true) => &mut errors, WeakNode::Capture(_) => &mut captures, WeakNode::Closure(_) => &mut closures, WeakNode::Bound(_) => &mut bound,
            };
            *count += 1;
        }
        let live=objects+arrays+captures+closures+bound+errors;
        let reclaimed=h.allocated-live;
        format!("heap: live={live} allocated={} reclaimed={reclaimed} collections={} objects={objects} arrays={arrays} captures={captures} closures={closures} bound-methods={bound} errors={errors}",h.allocated,h.collections).into()
    })
}
pub fn collect_garbage() -> Null {
    HEAP.with_borrow_mut(|h| {
        h.collections += 1;
        h.nodes.retain(|n| n.strong() > 0);
        let index: HashMap<_, _> = h
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id(), i))
            .collect();
        let mut roots: Vec<_> = h.nodes.iter().map(WeakNode::strong).collect();
        for n in &h.nodes {
            n.edges(|edge| {
                if let Some(&i) = index.get(&edge) {
                    roots[i] = roots[i].saturating_sub(1);
                }
            });
        }
        // Reuse the remaining root counts as marks. Mark on enqueue so repeated
        // references to one object only put it on the worklist once.
        let mut stack: Vec<_> = roots
            .iter()
            .enumerate()
            .filter_map(|(i, &count)| (count != 0).then_some(i))
            .collect();
        while let Some(i) = stack.pop() {
            h.nodes[i].edges(|edge| {
                if let Some(&child) = index.get(&edge) {
                    if roots[child] == 0 {
                        roots[child] = 1;
                        stack.push(child);
                    }
                }
            });
        }
        for (n, mark) in h.nodes.iter().zip(roots) {
            if mark == 0 {
                n.clear();
            }
        }
        h.nodes.retain(|n| n.strong() > 0);
        h.next = 1024.max(h.nodes.len().saturating_mul(2));
    });
    Null
}
#[cfg(test)]
mod heap_tests {
    use super::*;
    #[test]
    fn repeated_edges_retain_a_reachable_cycle_until_the_last_root_drops() {
        let child = array(vec![]);
        let witness = Rc::downgrade(&child.0);
        push(child.clone(), child.clone().into());
        let root = array(vec![Value::Array(child); 4096]);
        collect_garbage();
        assert_eq!(witness.upgrade().unwrap().borrow().len(), 1);
        drop(root);
        collect_garbage();
        assert!(witness.upgrade().is_none());
    }

    #[cfg(feature = "interactive")]
    #[test]
    fn server_cycles_are_collected_while_retained_methods_keep_handlers_alive() {
        let globals = Globals::default();
        let register = || {
            let app = service_server();
            let witness = Rc::downgrade(&app.0);
            let get = member(app.clone().into(), "get");
            let slot = capture(app);
            let handler = closure(1, vec![slot.id()], move |_, _, _, _| slot.get().into());
            invoke(
                &globals,
                get.clone(),
                0,
                vec![Value::Text("/".into()), handler],
            );
            (get, witness)
        };
        let (get, live) = register();
        let (_, dropped) = register();
        for _ in 0..100 {
            register();
        }
        // Cross the automatic threshold with one registration method rooted.
        assert!(dropped.upgrade().is_none());
        collect_garbage();
        assert!(live.upgrade().unwrap().borrow().contains_key("listen"));
        drop(get);
        collect_garbage();
        assert!(live.upgrade().is_none());
        assert!(gc_stats().contains("live=0 "));
    }

    #[cfg(feature = "interactive")]
    #[test]
    fn route_snapshots_keep_handlers_alive_across_registration() {
        use super::dispatch::{ServiceHandler, ServiceRoute};

        let routes = Rc::new(RefCell::new(Rc::new(Vec::<ServiceRoute>::new())));
        let id = track_capture(&routes);
        let witness = Rc::downgrade(&routes);
        let owner = routes.clone();
        let handler = closure(1, vec![id], move |_, _, _, _| {
            Value::Int(owner.borrow().len() as i64)
        });
        Rc::make_mut(&mut *routes.borrow_mut()).push(ServiceRoute::Handler(ServiceHandler {
            method: "GET",
            pattern: "/".into(),
            handler,
        }));
        let snapshot = routes.borrow().clone();
        drop(routes);
        collect_garbage();
        let routes = witness.upgrade().unwrap();
        assert_eq!(routes.borrow().len(), 1);
        Rc::make_mut(&mut *routes.borrow_mut()).push(snapshot[0].clone());
        drop(routes);
        collect_garbage();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(witness.upgrade().unwrap().borrow().len(), 2);
        drop(snapshot);
        collect_garbage();
        assert!(witness.upgrade().is_none());
    }

    #[test]
    fn collects_cycles_through_captured_closures_and_bound_methods() {
        let list = array(Vec::new());
        let slot = capture(list.clone());
        let c = closure(0, vec![slot.id()], move |_, _, _, _| slot.get().into());
        let witness = Rc::downgrade(&list.0);
        push(list.clone(), c);
        drop(list);
        collect_garbage();
        assert!(witness.upgrade().is_none());

        let object = instance(
            "C",
            vec![("field".into(), Null.into())],
            vec![("method", Value::Function(3, 1, |_, _, _| Null.into()))],
        );
        let bound = member(object.clone().into(), "method");
        assert!(bound == bound.clone());
        let w = Rc::downgrade(&object.0);
        set_member(object.clone().into(), "field", bound);
        drop(object);
        collect_garbage();
        assert!(w.upgrade().is_none());
        let report = gc_stats();
        assert!(report.contains("live=0 "));
        assert!(report.contains("bound-methods=0 "));
    }
    #[test]
    fn collects_cycles_and_preserves_external_roots() {
        let a = array(vec![]);
        push(a.clone(), a.clone().into());
        let witness = Rc::downgrade(&a.0);
        collect_garbage();
        assert!(witness.upgrade().is_some());
        assert_eq!(a.to_string(), "[<cycle>]");
        drop(a);
        collect_garbage();
        assert!(witness.upgrade().is_none());
    }
}

trait TraceCapture {
    fn visit_values(&self, visit: &mut dyn FnMut(&Value));
    fn clear(&self);
}
impl<T: Clone + Into<Value>> TraceCapture for RefCell<Option<T>> {
    fn visit_values(&self, visit: &mut dyn FnMut(&Value)) {
        if let Some(value) = self.borrow().clone() {
            visit(&value.into());
        }
    }
    fn clear(&self) {
        self.replace(None);
    }
}
fn track_capture<T: TraceCapture + 'static>(cell: &Rc<T>) -> NodeId {
    let erased: Rc<dyn TraceCapture> = cell.clone();
    track_node(WeakNode::Capture(Rc::downgrade(&erased)));
    Rc::as_ptr(cell) as NodeId
}
#[derive(Clone)]
pub struct Capture<T>(Rc<RefCell<Option<T>>>);
pub fn capture<T: 'static + Clone + Into<Value>>(v: T) -> Capture<T> {
    let cell = Rc::new(RefCell::new(Some(v)));
    track_capture(&cell);
    Capture(cell)
}
impl<T: Clone> Capture<T> {
    pub fn id(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
    pub fn get(&self) -> T {
        self.0.borrow().as_ref().unwrap().clone()
    }
    pub fn set(&self, v: T) {
        self.0.replace(Some(v));
    }
}

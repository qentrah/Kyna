// Determine external roots by subtracting incoming heap edges from Rc strong counts.
use std::collections::HashMap;
use std::rc::Weak;

enum WeakNode {
    Array(Weak<RefCell<Vec<Value>>>),
    Capture(Weak<dyn TraceCapture>),
    Closure(Weak<Closure>),
    Object(Weak<RefCell<BTreeMap<Text, Value>>>),
}
type NodeId = usize;
impl WeakNode {
    fn id(&self) -> NodeId {
        match self {
            Self::Capture(w) => w.as_ptr() as *const () as usize,
            Self::Closure(w) => w.as_ptr() as usize,
            Self::Array(w) => w.as_ptr() as usize,
            Self::Object(w) => w.as_ptr() as usize,
        }
    }
    fn strong(&self) -> usize {
        match self {
            Self::Capture(w) => w.strong_count(),
            Self::Closure(w) => w.strong_count(),
            Self::Array(w) => w.strong_count(),
            Self::Object(w) => w.strong_count(),
        }
    }
    fn edges(&self, mut visit: impl FnMut(NodeId)) {
        let mut inspect = |v: &Value| match v {
            Value::Object(o) | Value::Bound(o, ..) => visit(Rc::as_ptr(&o.0) as usize),
            Value::Closure(c) => visit(Rc::as_ptr(c) as usize),
            Value::Array(a) => visit(Rc::as_ptr(&a.0) as usize),
            _ => {}
        };
        match self {
            Self::Capture(w) => {
                if let Some(c) = w.upgrade() {
                    if let Some(v) = c.value() {
                        inspect(&v);
                    }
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
            Self::Object(w) => {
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
            Self::Closure(_) => {}

            Self::Array(w) => {
                if let Some(a) = w.upgrade() {
                    a.borrow_mut().clear();
                }
            }
            Self::Object(w) => {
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
}
thread_local! {static HEAP:RefCell<Heap>=const{RefCell::new(Heap{nodes:Vec::new(),next:1024})};}
fn track_node(node: WeakNode) {
    let collect = HEAP.with_borrow_mut(|h| {
        h.nodes.push(node);
        h.nodes.len() >= h.next
    });
    if collect {
        collect_garbage();
    }
}
pub fn collect_garbage() -> Null {
    HEAP.with_borrow_mut(|h| {
        h.nodes.retain(|n| n.strong() > 0);
        let mut inbound = HashMap::<NodeId, usize>::new();
        for n in &h.nodes {
            n.edges(|i| *inbound.entry(i).or_default() += 1);
        }
        let nodes: HashMap<_, _> = h.nodes.iter().map(|n| (n.id(), n)).collect();
        let mut stack: Vec<_> = h
            .nodes
            .iter()
            .filter(|n| n.strong() > *inbound.get(&n.id()).unwrap_or(&0))
            .map(WeakNode::id)
            .collect();
        let mut live = HashSet::new();
        while let Some(id) = stack.pop() {
            if live.insert(id) {
                if let Some(n) = nodes.get(&id) {
                    n.edges(|edge| stack.push(edge));
                }
            }
        }
        for n in &h.nodes {
            if !live.contains(&n.id()) {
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
    fn value(&self) -> Option<Value>;
    fn clear(&self);
}
impl<T: Clone + Into<Value>> TraceCapture for RefCell<Option<T>> {
    fn value(&self) -> Option<Value> {
        self.borrow().clone().map(Into::into)
    }
    fn clear(&self) {
        self.replace(None);
    }
}
#[derive(Clone)]
pub struct Capture<T>(Rc<RefCell<Option<T>>>);
pub fn capture<T: 'static + Clone + Into<Value>>(v: T) -> Capture<T> {
    let cell = Rc::new(RefCell::new(Some(v)));
    let erased: Rc<dyn TraceCapture> = cell.clone();
    track_node(WeakNode::Capture(Rc::downgrade(&erased)));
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

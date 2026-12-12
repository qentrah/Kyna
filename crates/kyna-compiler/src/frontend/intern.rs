//! Stable IDs for immutable type descriptions in a single check.
use std::{collections::HashMap, hash::Hash, ops::Index, rc::Rc};

const INDEX_AT: usize = 16;

pub(super) struct TypeTable<T> {
    entries: Vec<Rc<T>>,
    first: HashMap<Rc<T>, usize>,
}

impl<T> Default for TypeTable<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            first: HashMap::new(),
        }
    }
}

impl<T> Index<usize> for TypeTable<T> {
    type Output = T;
    fn index(&self, id: usize) -> &T {
        &self.entries[id]
    }
}

impl<T: Eq + Hash> TypeTable<T> {
    // Named interfaces need distinct IDs, even for identical shapes.
    pub fn register(&mut self, item: T) -> usize {
        let id = self.entries.len();
        let value = Rc::new(item);
        if !self.first.is_empty() {
            self.first.entry(Rc::clone(&value)).or_insert(id);
        }
        self.entries.push(value);
        id
    }

    pub fn intern(&mut self, item: T) -> usize {
        // Skip the index for small programs and for tables that are never
        // searched. Preserve the original first-match rule across promotion.
        let existing = if self.entries.len() < INDEX_AT {
            self.entries.iter().position(|r| r.as_ref() == &item)
        } else {
            if self.first.is_empty() {
                self.first.reserve(self.entries.len());
                for (id, entry) in self.entries.iter().enumerate() {
                    self.first.entry(Rc::clone(entry)).or_insert(id);
                }
            }
            self.first.get(&item).copied()
        };
        existing.unwrap_or_else(|| self.register(item))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(PartialEq, Eq)]
    struct Collision(usize);
    impl Hash for Collision {
        fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
            h.write_u8(0);
        }
    }
    #[test]
    fn equal_names_keep_distinct_ids_and_collisions_compare_full_keys() {
        let mut table = TypeTable::default();
        assert_eq!(table.register(Collision(0)), 0);
        assert_eq!(table.register(Collision(0)), 1);
        for n in 1..=2 * INDEX_AT {
            let id = table.intern(Collision(n));
            assert_eq!(id, n + 1);
            assert_eq!(table[id].0, n);
            assert_eq!(table.intern(Collision(0)), 0);
        }
        assert_eq!(table.register(Collision(1)), 2 * INDEX_AT + 2);
        assert_eq!(table.intern(Collision(1)), 2);
    }
}

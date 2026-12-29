use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::selection::Selection;

#[derive(Clone, Debug)]
pub struct DraggedItems(Weak<RefCell<Selection>>);

impl DraggedItems {
    pub fn selection(&self) -> Selection {
        self.0
            .upgrade()
            .map_or_else(Selection::none, |items| items.borrow().clone())
    }
}

pub(super) struct Drag {
    items: Rc<RefCell<Selection>>,
    generation: usize,
}

impl Drag {
    pub fn new(selection: Selection, generation: usize) -> Self {
        Self {
            items: Rc::new(RefCell::new(selection)),
            generation,
        }
    }

    pub fn items(&self) -> DraggedItems {
        DraggedItems(Rc::downgrade(&self.items))
    }

    pub fn follow(&self, selection: &Selection, generation: usize) {
        if generation != self.generation {
            self.items.replace(selection.clone());
        }
    }
}

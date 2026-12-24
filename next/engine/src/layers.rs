//! Which layers are on, and for whom.

use alloc::vec;
use alloc::vec::Vec;

use crate::LayerId;

#[derive(Clone, Copy, Debug, Default)]
struct Layer {
    /// Keys that hold it now.
    holders: u16,
    toggled: bool,
}

impl Layer {
    fn is_on(self) -> bool {
        self.holders > 0 || self.toggled
    }
}

/// Counts who holds each layer, so that it stays on until the last key lets
/// go, and as long as it is toggled on.
#[derive(Clone, Debug)]
pub struct Layers(Vec<Layer>);

impl Layers {
    pub fn new(count: usize) -> Self {
        Self(vec![Layer::default(); count])
    }

    pub fn is_on(&self, id: LayerId) -> bool {
        self.0.get(usize::from(id.0)).is_some_and(|l| l.is_on())
    }

    pub fn on(&self) -> impl Iterator<Item = LayerId> + '_ {
        (0..)
            .zip(&self.0)
            .filter_map(|(id, layer)| layer.is_on().then_some(LayerId(id)))
    }

    pub fn toggled(&self) -> impl Iterator<Item = LayerId> + '_ {
        (0..)
            .zip(&self.0)
            .filter_map(|(id, layer)| layer.toggled.then_some(LayerId(id)))
    }

    /// One more key holds it; `true` if that switches it on.
    pub fn hold(&mut self, id: LayerId) -> bool {
        self.change(id, |l| l.holders = l.holders.saturating_add(1))
    }

    /// One key less holds it; `true` if that switches it off.
    pub fn let_go(&mut self, id: LayerId) -> bool {
        self.change(id, |l| l.holders = l.holders.saturating_sub(1))
    }

    /// `true` if that switches it on or off: not while a key holds it.
    pub fn toggle(&mut self, id: LayerId) -> bool {
        self.change(id, |l| l.toggled = !l.toggled)
    }

    fn change(&mut self, id: LayerId, how: impl FnOnce(&mut Layer)) -> bool {
        let Some(layer) = self.0.get_mut(usize::from(id.0)) else {
            return false;
        };
        let before = layer.is_on();
        how(layer);
        layer.is_on() != before
    }
}

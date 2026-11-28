//! Measured native list anchors belong to each pane, never to the shared pivot.
use ferroui_controls::ListBox;
use ferroui_view::prelude::*;
use phone_controls::GroupedListState;
use phone_domain::Id;
use std::{cell::Cell, rc::Rc};

pub(crate) struct ListPosition {
    pub node: NodeRef<ListBox>,
    pub scroll: Rc<GroupedListState>,
}

impl Default for ListPosition {
    fn default() -> Self {
        Self {
            node: NodeRef::new(),
            // No sticky groups are supplied. The shared adapter restores the
            // first visible native row and its measured inset after resizing.
            // This value never estimates photo row positions.
            scroll: GroupedListState::new(1.0),
        }
    }
}

#[derive(Default)]
pub(crate) struct State {
    epoch: Cell<Option<u64>>,
    album_id: Cell<Option<Id>>,
    pub all: ListPosition,
    pub albums: ListPosition,
    pub favorites: ListPosition,
    pub album: ListPosition,
    pub selection: ListPosition,
}

impl State {
    pub fn reset(&self) {
        self.epoch.set(None);
        self.album_id.set(None);
        for list in [
            &self.all,
            &self.albums,
            &self.favorites,
            &self.album,
            &self.selection,
        ] {
            list.scroll.reset();
        }
    }

    pub fn reconcile(&self, epoch: u64, album: Option<Id>) {
        if self.epoch.get() != Some(epoch) {
            self.reset();
            self.epoch.set(Some(epoch));
        }
        // Keep only the most recently opened album's anchor. Returning from a
        // photo or picker retains it; another album starts at its own top.
        if let Some(album) = album {
            if self.album_id.get() != Some(album) {
                self.album.scroll.reset();
                self.selection.scroll.reset();
                self.album_id.set(Some(album));
            }
        }
    }
}

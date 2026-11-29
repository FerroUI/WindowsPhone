//! Retained native photo viewport. A zoom changes geometry and scroll offset;
//! it never replaces the ScrollViewer underneath an active pointer sequence.
use crate::PhotosSession;
use ferroui_base::input::InputElement;
use ferroui_base::input::gesture_recognizers::ScrollGestureRecognizer;
use ferroui_base::reactive::Subscription;
use ferroui_base::{Point, Ref, Size, Vector, WeakRef};
use ferroui_controls::{Border, Grid, ScrollViewer, primitives::ScrollBarVisibility};
use ferroui_view::prelude::*;
use phone_domain::{AppId, Photo, Route};
use phone_sdk::{images, session::Session};
use phone_state::PhoneViewModel;
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

mod geometry;
mod input;
#[cfg(test)]
mod tests;

pub(super) fn image(vm: Rc<PhoneViewModel>, ui: Rc<Session>, photo: &Photo) -> Element {
    let id = photo.id;
    let source = photo.source.clone();
    let key = format!("photo-viewer-{}-{id}-{source}", vm.document_epoch());
    grid()
        .key(key)
        .name("PhotosViewerImage")
        .class("phone-native-input")
        .background("Black")
        .clip_to_bounds(true)
        .child(
            scroll_viewer()
                .name("PhotosZoomScroll")
                .horizontal_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                .vertical_scroll_bar_visibility(ScrollBarVisibility::Disabled)
                .child(
                    border()
                        .name("PhotosZoomContent")
                        .width(0.0)
                        .height(0.0)
                        .child(images::photo_fit(&source)),
                ),
        )
        .with(move |root| {
            let state = Viewport::attach(root, vm.clone(), ui.clone(), id, source.clone());
            let watched = state.clone();
            let zoom = ui.state::<PhotosSession>().zoom;
            effect(move || watched.external_zoom(zoom.get()));
            let watched = state.clone();
            let observed = ui.clone();
            effect(move || {
                let covered = !observed.host_visible.get()
                    || observed.locked.get()
                    || observed.notification_open.get()
                    || observed.notification_peek.get()
                    || observed.switcher_open.get()
                    || observed.menu.get()
                    || observed.dialog.get().is_some();
                if covered {
                    watched.cancel_input();
                }
            });
            on_cleanup(move || state.detach());
        })
        .into()
}

struct Viewport {
    root: WeakRef<Grid>,
    scroll: RefCell<Option<WeakRef<ScrollViewer>>>,
    content: RefCell<Option<WeakRef<Border>>>,
    vm: Weak<PhoneViewModel>,
    ui: Weak<Session>,
    id: u64,
    source: String,
    epoch: u64,
    aperture: Cell<Size>,
    scale: Cell<f64>,
    pending_offset: Cell<Option<Vector>>,
    updating: Cell<bool>,
    detached: Cell<bool>,
    gesture: RefCell<Option<Ref<input::PhotoGesture>>>,
    subscriptions: RefCell<Vec<Subscription>>,
}

impl Viewport {
    fn attach(
        root: &Ref<Grid>,
        vm: Rc<PhoneViewModel>,
        ui: Rc<Session>,
        id: u64,
        source: String,
    ) -> Rc<Self> {
        let state = Rc::new(Self {
            root: root.downgrade(),
            scroll: RefCell::new(None),
            content: RefCell::new(None),
            vm: Rc::downgrade(&vm),
            ui: Rc::downgrade(&ui),
            id,
            source,
            epoch: vm.document_epoch(),
            aperture: Cell::new(Size::default()),
            scale: Cell::new(geometry::zoom(
                ui.state::<PhotosSession>().zoom.get_untracked(),
            )),
            pending_offset: Cell::new(None),
            updating: Cell::new(false),
            detached: Cell::new(false),
            gesture: RefCell::new(None),
            subscriptions: RefCell::new(Vec::new()),
        });
        let gesture = input::PhotoGesture::new(Rc::downgrade(&state));
        root.gesture_recognizers().add(gesture.clone());
        *state.gesture.borrow_mut() = Some(gesture);
        let weak = Rc::downgrade(&state);
        let layout = root.layout_updated(move || {
            if let Some(s) = weak.upgrade() {
                s.layout();
            }
        });
        let weak = Rc::downgrade(&state);
        let hidden = root.is_effectively_visible_changed(move || {
            if let Some(s) = weak.upgrade() {
                if !s.input_allowed() {
                    s.cancel_input();
                }
            }
        });
        let weak = Rc::downgrade(&state);
        let detached = root.detached_from_visual_tree(move |_| {
            if let Some(s) = weak.upgrade() {
                s.cancel_input();
            }
        });
        state
            .subscriptions
            .borrow_mut()
            .extend([layout, hidden, detached]);
        state.layout();
        state
    }

    // Mount hooks run before all templated descendants enter the visual tree.
    // Resolve weak owners on layout, then retain their native identities.
    fn scroll(&self) -> Option<Ref<ScrollViewer>> {
        if let Some(scroll) = self.scroll.borrow().as_ref().and_then(WeakRef::upgrade) {
            return Some(scroll);
        }
        let scroll = self
            .root
            .upgrade()?
            .find_descendant_of_type_where::<ScrollViewer>(false, |c| {
                c.has_name("PhotosZoomScroll")
            })?;
        *self.scroll.borrow_mut() = Some(scroll.downgrade());
        Some(scroll)
    }

    fn content(&self) -> Option<Ref<Border>> {
        if let Some(content) = self.content.borrow().as_ref().and_then(WeakRef::upgrade) {
            return Some(content);
        }
        let content = self
            .root
            .upgrade()?
            .find_descendant_of_type_where::<Border>(false, |c| c.has_name("PhotosZoomContent"))?;
        *self.content.borrow_mut() = Some(content.downgrade());
        Some(content)
    }

    fn lifetime(&self) -> Option<(Rc<PhoneViewModel>, Rc<Session>)> {
        if self.detached.get() {
            return None;
        }
        let (vm, ui) = (self.vm.upgrade()?, self.ui.upgrade()?);
        if vm.document_epoch() != self.epoch
            || vm.route() != Route::App(AppId::Photos)
            || ui.selected.get_untracked() != Some(self.id)
            || ui.state::<PhotosSession>().choosing_album.get_untracked()
            || !vm
                .data()
                .photos
                .iter()
                .any(|p| p.id == self.id && p.source == self.source)
        {
            return None;
        }
        Some((vm, ui))
    }

    fn input_allowed(&self) -> bool {
        let Some((_, ui)) = self.lifetime() else {
            return false;
        };
        ui.host_visible.get_untracked()
            && !ui.locked.get_untracked()
            && !ui.notification_open.get_untracked()
            && !ui.notification_peek.get_untracked()
            && !ui.switcher_open.get_untracked()
            && !ui.menu.get_untracked()
            && ui.dialog.get_untracked().is_none()
            && self
                .root
                .upgrade()
                .is_some_and(|r| r.is_effectively_visible() && r.is_effectively_enabled())
    }

    fn offset(&self) -> Vector {
        self.pending_offset
            .get()
            .unwrap_or_else(|| self.scroll().map_or(Vector::default(), |s| s.offset()))
    }

    fn external_zoom(&self, value: f64) {
        let Some((_, ui)) = self.lifetime() else {
            return;
        };
        let value = geometry::zoom(value);
        if (value - self.scale.get()).abs() >= 1e-9 {
            let anchor = geometry::center(self.aperture.get());
            let image = geometry::image_point(self.offset(), anchor, self.scale.get());
            self.set_zoom(value, image, anchor);
        }
        if ui.state::<PhotosSession>().zoom.get_untracked() != value {
            ui.state::<PhotosSession>().zoom.set(value);
        }
    }

    fn set_zoom(&self, value: f64, image: Point, anchor: Point) {
        let Some((_, ui)) = self.lifetime() else {
            return;
        };
        let value = geometry::zoom(value);
        self.scale.set(value);
        self.pending_offset.set(Some(geometry::anchored_offset(
            image,
            anchor,
            value,
            self.aperture.get(),
        )));
        self.apply_extent();
        if ui.state::<PhotosSession>().zoom.get_untracked() != value {
            ui.state::<PhotosSession>().zoom.set(value);
        }
    }

    fn double_tap(&self, anchor: Point) {
        if !self.input_allowed() {
            return;
        }
        self.stop_scroll();
        let image = geometry::image_point(self.offset(), anchor, self.scale.get());
        self.set_zoom(
            if self.scale.get() > 1.001 { 1.0 } else { 2.0 },
            image,
            anchor,
        );
    }

    fn page(&self, delta: f64) {
        if !self.input_allowed() || self.scale.get() > 1.001 {
            return;
        }
        if let Some((vm, ui)) = self.lifetime() {
            crate::registration::swipe(&vm, &ui, delta);
        }
    }

    fn apply_extent(&self) {
        let size = self.aperture.get();
        if !geometry::valid(size) {
            return;
        }
        if let Some(content) = self.content() {
            content.set_width(size.width * self.scale.get());
            content.set_height(size.height * self.scale.get());
        }
        if let Some(scroll) = self.scroll() {
            let bars = if self.scale.get() > 1.001 {
                ScrollBarVisibility::Hidden
            } else {
                ScrollBarVisibility::Disabled
            };
            scroll.set_horizontal_scroll_bar_visibility(bars);
            scroll.set_vertical_scroll_bar_visibility(bars);
        }
    }

    fn layout(&self) {
        if self.updating.replace(true) {
            return;
        }
        struct Guard<'a>(&'a Cell<bool>);
        impl Drop for Guard<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        let _guard = Guard(&self.updating);
        let (Some(root), Some(scroll)) = (self.root.upgrade(), self.scroll()) else {
            return;
        };
        let size = root.bounds().size();
        if !geometry::valid(size) {
            return;
        }
        // A replacement document can mount the same photo identity before
        // app reset and route admission finish. Synchronize the retained
        // controller once it becomes current, even when the zoom signal was
        // reset while that temporary route was inactive.
        if let Some((_, ui)) = self.lifetime() {
            self.external_zoom(ui.state::<PhotosSession>().zoom.get_untracked());
        }
        if self.aperture.get() != size {
            let offset = geometry::resized_offset(
                self.offset(),
                self.aperture.get(),
                size,
                self.scale.get(),
            );
            self.cancel_input();
            self.aperture.set(size);
            self.pending_offset.set(Some(offset));
            self.apply_extent();
        }
        let expected = Size::new(
            size.width * self.scale.get(),
            size.height * self.scale.get(),
        );
        if (scroll.extent().width - expected.width).abs() <= 1.0
            && (scroll.extent().height - expected.height).abs() <= 1.0
        {
            if let Some(offset) = self.pending_offset.take() {
                scroll.set_offset(offset);
            }
        }
    }

    fn stop_scroll(&self) {
        if let Some(root) = self.root.upgrade() {
            for visual in root.get_visual_descendants() {
                if let Some(input) = visual.cast::<InputElement>() {
                    for gesture in input.gesture_recognizers().to_vec() {
                        if let Some(scroll) = gesture.cast::<ScrollGestureRecognizer>() {
                            scroll.cancel();
                        }
                    }
                }
            }
        }
    }

    fn cancel_input(&self) {
        if let Some(gesture) = self.gesture.borrow().as_ref() {
            gesture.cancel();
        }
        self.stop_scroll();
    }

    fn detach(&self) {
        if self.detached.replace(true) {
            return;
        }
        self.cancel_input();
        self.subscriptions.borrow_mut().clear();
        if let Some(gesture) = self.gesture.borrow_mut().take() {
            gesture.detach();
            if let Some(root) = self.root.upgrade() {
                root.gesture_recognizers().remove(&gesture);
            }
        }
    }
}

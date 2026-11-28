//! Native gesture ownership during a shell display transaction.
use super::*;
use ferroui_base::Vector;
use ferroui_base::data::BindingPriority;
use ferroui_controls::presenters::ScrollContentPresenter;
use ferroui_controls::{Carousel, Pivot, ScrollViewer};

pub(super) struct NativeContact {
    pub pointer: Weak<dyn IPointer>,
    pivot: Option<PivotContact>,
}

struct PivotContact {
    owner: WeakRef<Pivot>,
    presenter: WeakRef<ScrollContentPresenter>,
    selected_index: i32,
    offset: Vector,
}

impl NativeContact {
    pub fn new(pointer: &Rc<dyn IPointer>, ancestors: &[Ref<Control>]) -> Self {
        let pivot = ancestors.iter().find_map(|control| {
            let owner = control.cast::<Pivot>()?;
            let viewer = owner
                .get_template_descendants()
                .into_iter()
                .find(|part| part.has_name("PART_ScrollViewer"))?
                .cast::<ScrollViewer>()?;
            let presenter = viewer
                .get_template_descendants()
                .into_iter()
                .find_map(|part| part.cast::<ScrollContentPresenter>())?;
            Some(PivotContact {
                selected_index: owner.selected_index(),
                offset: presenter.offset(),
                owner: owner.downgrade(),
                presenter: presenter.downgrade(),
            })
        });
        Self {
            pointer: Rc::downgrade(pointer),
            pivot,
        }
    }

    fn restore_held_pivot(&self) {
        let Some(contact) = &self.pivot else {
            return;
        };
        let (Some(pointer), Some(owner), Some(presenter)) = (
            self.pointer.upgrade(),
            contact.owner.upgrade(),
            contact.presenter.upgrade(),
        ) else {
            return;
        };
        let target = pointer
            .as_any()
            .downcast_ref::<Pointer>()
            .and_then(Pointer::captured_gesture_recognizer)
            .and_then(|recognizer| recognizer.target());
        // A vertical list inside the pivot owns a different recognizer. Only
        // roll back this still-held horizontal manipulation, and never rewind
        // a selection that the application changed independently.
        if target == Some(presenter.clone().upcast::<InputElement>())
            && owner.selected_index() == contact.selected_index
        {
            presenter.set_current_value(ScrollContentPresenter::offset_property(), contact.offset);
        }
    }
}

impl Controller {
    pub fn cancel_for_display_change(&self) {
        let Some(root) = self.root.upgrade() else {
            self.cancel();
            return;
        };

        // Native recognizers receive input directly after taking capture, so
        // routed release is not guaranteed to reach the shell. Keep weak press
        // records and consider only pointers that still own a live capture.
        let native = self.native.take();
        let mut pointers = BTreeMap::<i32, Rc<dyn IPointer>>::new();
        for pointer in self
            .pointers
            .borrow()
            .iter()
            .chain(self.aborted.borrow().values())
            .filter_map(Weak::upgrade)
            .chain(
                native
                    .values()
                    .filter_map(|contact| contact.pointer.upgrade()),
            )
        {
            let has_capture = pointer.captured().is_some()
                || pointer
                    .as_any()
                    .downcast_ref::<Pointer>()
                    .is_some_and(|pointer| pointer.captured_gesture_recognizer().is_some());
            if has_capture {
                pointers.insert(pointer.id(), pointer);
            }
        }

        // Native Carousel teardown retires both a held swipe and a released
        // completion animation. A disposable priority lease preserves the
        // caller's binding/local value, including a concurrent policy change.
        let leases = root
            .get_visual_descendants()
            .filter_map(|visual| visual.cast::<Carousel>())
            .filter(|carousel| carousel.is_swiping())
            .filter_map(|carousel| {
                carousel.set_value_with_priority(
                    Carousel::is_swipe_enabled_property(),
                    false,
                    BindingPriority::Animation,
                )
            })
            .collect::<Vec<_>>();
        for contact in native.values() {
            contact.restore_held_pivot();
        }

        self.cancel();
        for pointer in pointers.into_values() {
            // Transfer to the shell instead of releasing into a new visual
            // under the same finger. Capture loss ends the native recognizer;
            // the canceled move/release cannot restart it or click a neighbor.
            self.aborted
                .borrow_mut()
                .insert(pointer.id(), Rc::downgrade(&pointer));
            self.capture(&pointer);
        }
        for lease in leases {
            lease.dispose();
        }

        // FerroUI's current Pivot/ScrollGestureRecognizer has no public abort
        // for inertia after release. Do not forge input or overwrite a native
        // template to pretend that already-released inertia was canceled.
    }
}

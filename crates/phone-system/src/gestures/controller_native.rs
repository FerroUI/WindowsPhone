//! Native gesture ownership during a shell display transaction.
use super::*;
use ferroui_base::input::gesture_recognizers::ScrollGestureRecognizer;
use ferroui_controls::{Carousel, Pivot};

pub(super) struct NativeContact {
    pub pointer: Weak<dyn IPointer>,
}

impl NativeContact {
    pub fn new(pointer: &Rc<dyn IPointer>) -> Self {
        Self {
            pointer: Rc::downgrade(pointer),
        }
    }
}

impl Controller {
    pub(super) fn cancel_native_controls(&self) {
        let Some(root) = self.root.upgrade() else { return };
        // Retire control-owned completion state before releasing pointers.
        // A plain capture loss would otherwise turn the final swipe distance
        // or scroll inertia into a new selection. These native APIs preserve
        // the controls, selected pages, property values and caller bindings.
        for visual in root.get_visual_descendants() {
            if let Some(carousel) = visual.cast::<Carousel>() {
                if carousel.is_swiping() {
                    carousel.cancel_swipe();
                }
            }
            if let Some(pivot) = visual.cast::<Pivot>() {
                pivot.cancel_manipulation();
            }
        }
        // Nested lists and picker wheels own independent scroll recognizers.
        // Cancel released inertia as well as currently captured contacts.
        for visual in root.get_visual_descendants() {
            if let Some(input) = visual.cast::<InputElement>() {
                for recognizer in input.gesture_recognizers().to_vec() {
                    if let Some(scroll) = recognizer.cast::<ScrollGestureRecognizer>() {
                        if scroll.is_active() {
                            scroll.cancel();
                        }
                    }
                }
            }
        }
    }

    pub fn cancel_for_display_change(&self) {
        if self.root.upgrade().is_none() {
            self.cancel();
            return;
        }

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

        self.cancel();
        for pointer in pointers.into_values() {
            // Transfer to the shell instead of releasing into a new visual
            // under the same finger. The canceled move/release cannot restart
            // a recognizer or click a neighbor in the new coordinate space.
            self.aborted
                .borrow_mut()
                .insert(pointer.id(), Rc::downgrade(&pointer));
            self.capture(&pointer);
        }
    }
}

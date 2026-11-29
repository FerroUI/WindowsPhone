//! A downward card drag competes with the native horizontal scroller. Only a
//! completed release closes an application; capture loss always restores it.
use crate::gestures::motion::{Axis, Motion};
use ferroui_base::input::gesture_recognizers::{GestureRecognizer, GestureRecognizerImpl};
use ferroui_base::input::{
    IPointer, PointerEventArgs, PointerPressedEventArgs, PointerReleasedEventArgs, PointerType,
};
use ferroui_base::{
    ferro_class, ferro_impl_classes, instantiate, FerroObjectImpl, Ref, StyledElementImpl,
    Vector3D, Visual, WeakRef,
};
use ferroui_controls::Control;
use ferroui_view::on_cleanup;
use std::{cell::RefCell, rc::Rc};

struct Drag {
    pointer: Rc<dyn IPointer>,
    coordinates: WeakRef<Visual>,
    motion: Motion,
    translation: Vector3D,
    owned: bool,
}

#[repr(C)]
pub(super) struct CardDismissGesture {
    base: GestureRecognizer,
    drag: RefCell<Option<Drag>>,
    close: Option<Rc<dyn Fn()>>,
}

ferro_class!(CardDismissGesture: GestureRecognizer);
ferro_impl_classes!(CardDismissGesture: FerroObjectImpl, StyledElementImpl);

impl CardDismissGesture {
    fn new(close: Option<Rc<dyn Fn()>>) -> Ref<Self> {
        instantiate(Self {
            base: GestureRecognizer::construct(),
            drag: RefCell::new(None),
            close,
        })
    }

    fn restore(&self, drag: &Drag, animate: bool) {
        if !drag.owned {
            return;
        }
        if let Some(target) = self.target().and_then(|target| target.cast::<Control>()) {
            let displacement = target.translation().y - drag.translation.y;
            target.set_translation(drag.translation);
            if animate && displacement.abs() > 0.01 {
                phone_controls::settle(&target, 0.0, displacement);
            }
        }
    }

    fn cancel(&self) {
        if let Some(drag) = self.drag.borrow_mut().take() {
            self.restore(&drag, false);
        }
    }

    fn update(&self, event: &PointerEventArgs) -> bool {
        let mut state = self.drag.borrow_mut();
        let Some(drag) = state.as_mut() else {
            return false;
        };
        if !Rc::ptr_eq(&drag.pointer, event.pointer()) {
            return false;
        }
        let Some(coordinates) = drag.coordinates.upgrade() else {
            return false;
        };
        let point = event.get_position(Some(&coordinates));
        drag.motion.update(point.x, point.y, event.timestamp());
        if drag.motion.axis == Axis::Horizontal {
            // Permanently yield this sequence, even if it bends downward.
            state.take();
            return false;
        }
        if !drag.owned && drag.motion.axis == Axis::Vertical {
            drag.owned = true;
            // GestureRecognizer owns capture, preserving the framework's
            // native cancellation and coordinate-transform contracts.
            self.capture(event.pointer());
        }
        if drag.owned {
            if let Some(target) = self.target() {
                let dy = if self.close.is_none() || drag.motion.axis == Axis::Invalid {
                    0.0
                } else {
                    drag.motion.delta().1.max(0.0)
                };
                target.set_translation(Vector3D::new(
                    drag.translation.x,
                    drag.translation.y + dy,
                    drag.translation.z,
                ));
            }
            event.set_handled(true);
        }
        drag.owned
    }
}

impl GestureRecognizerImpl for CardDismissGesture {
    fn pointer_pressed(this: &Self, event: &PointerPressedEventArgs) {
        if !matches!(
            event.pointer().type_(),
            PointerType::Touch | PointerType::Pen
        ) || !event.properties().is_left_button_pressed
        {
            return;
        }
        if this.drag.borrow().is_some() {
            this.cancel();
            return;
        }
        let Some(target) = this.target() else {
            return;
        };
        let Some(coordinates) = target.visual_parent() else {
            return;
        };
        let point = event.get_position(Some(&coordinates));
        *this.drag.borrow_mut() = Some(Drag {
            pointer: event.pointer().clone(),
            coordinates: coordinates.downgrade(),
            motion: Motion::new(point.x, point.y, event.timestamp()),
            translation: target.translation(),
            owned: false,
        });
    }

    fn pointer_moved(this: &Self, event: &PointerEventArgs) {
        this.update(event);
    }

    fn pointer_released(this: &Self, event: &PointerReleasedEventArgs) {
        this.update(event);
        let matching = this
            .drag
            .borrow()
            .as_ref()
            .is_some_and(|drag| Rc::ptr_eq(&drag.pointer, event.pointer()));
        if !matching {
            return;
        }
        let Some(drag) = this.drag.borrow_mut().take() else {
            return;
        };
        if !drag.owned {
            return;
        }
        event.set_handled(true);
        let commit = this.close.is_some()
            && drag.motion.swipe(Axis::Vertical)
            && drag.motion.delta().1 > 0.0;
        this.restore(&drag, !commit);
        if commit {
            if let Some(close) = &this.close {
                close();
            }
        }
    }

    fn pointer_capture_lost(this: &Self, pointer: &Rc<dyn IPointer>) {
        if this
            .drag
            .borrow()
            .as_ref()
            .is_some_and(|drag| Rc::ptr_eq(&drag.pointer, pointer))
        {
            this.cancel();
        }
    }
}

/// Start has no closing action, but still rejects vertical strokes as taps.
pub(super) fn attach(card: &Ref<Control>, close: Option<Rc<dyn Fn()>>) {
    let gesture = CardDismissGesture::new(close);
    card.gesture_recognizers().add(gesture.clone());
    let unloaded = gesture.clone();
    let handler = card.add_handler(Control::unloaded_event(), move |_, _| unloaded.cancel());
    let weak = card.downgrade();
    on_cleanup(move || {
        gesture.cancel();
        if let Some(card) = weak.upgrade() {
            card.remove_handler(Control::unloaded_event(), handler);
            card.gesture_recognizers().remove(&gesture);
        }
    });
}

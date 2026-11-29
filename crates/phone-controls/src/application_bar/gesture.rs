//! Portrait upward reveal from the WP7 design guide, printed pp.30–37
//! (PDF spreads16–19). Recognition distances below are host interaction policy,
//! not measured original-device constants. Landscape remains ellipsis-driven.
use super::ExpansionController;
use ferroui_base::input::gesture_recognizers::{GestureRecognizer, GestureRecognizerImpl};
use ferroui_base::input::{
    IPointer, InputElement, PointerEventArgs, PointerPressedEventArgs, PointerReleasedEventArgs,
    PointerType,
};
use ferroui_base::interactivity::{RoutedEventHandlerToken, RoutingStrategies};
use ferroui_base::{
    FerroObjectImpl, Point, Ref, StyledElementImpl, Visual, WeakRef, ferro_class,
    ferro_impl_classes, instantiate,
};
use ferroui_controls::Control;
use ferroui_view::on_cleanup;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::{Rc, Weak},
};

const TAP_SLOP: f64 = 8.0;
const REVEAL_DISTANCE: f64 = 40.0;
const AXIS_BIAS: f64 = 1.4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Intent {
    Pending,
    Upward,
    Rejected,
}

struct Contact {
    pointer: Weak<dyn IPointer>,
    coordinates: WeakRef<Visual>,
    origin: Point,
    position: Point,
    timestamp: u64,
    intent: Intent,
    owned: bool,
}

#[repr(C)]
struct RevealGesture {
    base: GestureRecognizer,
    contacts: RefCell<BTreeMap<i32, Contact>>,
    host: ExpansionController,
    root_watch: RefCell<Option<(WeakRef<Control>, RoutedEventHandlerToken)>>,
}

ferro_class!(RevealGesture: GestureRecognizer);
ferro_impl_classes!(RevealGesture: FerroObjectImpl, StyledElementImpl);

ferroui_base::ferro_thread_local! {
    static ACTIVE: RefCell<Vec<WeakRef<RevealGesture>>> = const { RefCell::new(Vec::new()) };
}

/// Retire pending bar input before a route/privacy/host transition. Capture
/// consumes each contact's remaining tail; this never opens or closes a menu.
pub fn cancel_application_bar_gestures() {
    let gestures = ACTIVE.with(|active| {
        let mut active = active.borrow_mut();
        active.retain(|gesture| gesture.upgrade().is_some());
        active
            .iter()
            .filter_map(WeakRef::upgrade)
            .collect::<Vec<_>>()
    });
    for gesture in gestures {
        gesture.cancel();
    }
}

impl RevealGesture {
    fn new(host: ExpansionController) -> Ref<Self> {
        instantiate(Self {
            base: GestureRecognizer::construct(),
            contacts: RefCell::new(BTreeMap::new()),
            host,
            root_watch: RefCell::new(None),
        })
    }

    fn eligible(&self) -> bool {
        self.target().is_some_and(|target| {
            target.is_attached_to_visual_tree()
                && target.is_effectively_visible()
                && target.is_effectively_enabled()
                && target.is_hit_test_visible()
                && target.classes().contains("portrait")
                && target.classes().contains("collapsed")
                && !(self.host.read)()
        })
    }

    fn cancel(&self) {
        let pointers = {
            let mut contacts = self.contacts.borrow_mut();
            contacts
                .values_mut()
                .filter_map(|contact| {
                    contact.intent = Intent::Rejected;
                    contact.owned = true;
                    contact.pointer.upgrade()
                })
                .collect::<Vec<_>>()
        };
        // Capturing raises native cancellation. Never hold a RefCell borrow
        // across that reentrant input boundary.
        for pointer in pointers {
            self.capture(&pointer);
        }
    }

    fn update(&self, event: &PointerEventArgs) {
        let eligible = self.eligible();
        let capture = {
            let mut contacts = self.contacts.borrow_mut();
            let Some(contact) = contacts.get_mut(&event.pointer().id()) else {
                return;
            };
            let point = contact
                .coordinates
                .upgrade()
                .map(|root| event.get_position(Some(&root)));
            if !eligible || point.is_none() || event.timestamp() < contact.timestamp {
                contact.intent = Intent::Rejected;
            }
            contact.timestamp = event.timestamp();
            if let Some(point) = point {
                if !point.x.is_finite() || !point.y.is_finite() {
                    contact.intent = Intent::Rejected;
                } else {
                    contact.position = point;
                    let dx = point.x - contact.origin.x;
                    let dy = point.y - contact.origin.y;
                    if contact.intent == Intent::Pending && dx.hypot(dy) >= TAP_SLOP {
                        contact.intent = if -dy >= TAP_SLOP && -dy >= dx.abs() * AXIS_BIAS {
                            Intent::Upward
                        } else {
                            Intent::Rejected
                        };
                    }
                }
            }
            let capture = !contact.owned && contact.intent != Intent::Pending;
            contact.owned |= capture;
            if contact.owned {
                event.set_handled(true);
            }
            capture
        };
        if capture {
            self.capture(event.pointer());
        }
    }

    fn release(&self, event: &PointerReleasedEventArgs) {
        self.update(event);
        let Some(contact) = self.contacts.borrow_mut().remove(&event.pointer().id()) else {
            return;
        };
        if !contact.owned {
            return;
        }
        event.set_handled(true);
        let dx = contact.position.x - contact.origin.x;
        let up = contact.origin.y - contact.position.y;
        if contact.intent == Intent::Upward
            && up >= REVEAL_DISTANCE
            && up >= dx.abs() * AXIS_BIAS
            && self.eligible()
        {
            (self.host.write)(true);
        }
    }

    fn unwatch(&self) {
        if let Some((root, token)) = self.root_watch.borrow_mut().take() {
            if let Some(root) = root.upgrade() {
                root.remove_handler(InputElement::pointer_pressed_event(), token);
            }
        }
    }

    fn watch_root(&self) {
        self.unwatch();
        let Some(root) = self
            .target()
            .and_then(|target| target.visual_root())
            .and_then(|root| root.cast::<Control>())
        else {
            return;
        };
        let weak = self.to_ref().downgrade();
        let token = root.add_handler_with(
            InputElement::pointer_pressed_event(),
            move |_, event| {
                if !matches!(
                    event.pointer().type_(),
                    PointerType::Touch | PointerType::Pen
                ) {
                    return;
                }
                let Some(gesture) = weak.upgrade() else {
                    return;
                };
                // A second contact anywhere on the same native surface retires
                // the first. The unrelated control keeps its own input semantics.
                let overlapping = gesture
                    .contacts
                    .borrow()
                    .keys()
                    .any(|id| *id != event.pointer().id());
                if overlapping {
                    gesture.cancel();
                }
            },
            RoutingStrategies::TUNNEL,
            true,
        );
        *self.root_watch.borrow_mut() = Some((root.downgrade(), token));
    }
}

impl GestureRecognizerImpl for RevealGesture {
    fn pointer_pressed(this: &Self, event: &PointerPressedEventArgs) {
        if !matches!(
            event.pointer().type_(),
            PointerType::Touch | PointerType::Pen
        ) || !event.properties().is_left_button_pressed
            || !this.eligible()
        {
            return;
        }
        let Some(root) = this.target().and_then(|target| target.visual_root()) else {
            return;
        };
        let origin = event.get_position(Some(&root));
        if !origin.x.is_finite() || !origin.y.is_finite() {
            return;
        }
        let reject = {
            let mut contacts = this.contacts.borrow_mut();
            contacts.retain(|_, contact| contact.pointer.upgrade().is_some());
            if contacts.contains_key(&event.pointer().id()) {
                return;
            }
            let reject = !contacts.is_empty() || !event.pointer().is_primary();
            contacts.insert(
                event.pointer().id(),
                Contact {
                    pointer: Rc::downgrade(event.pointer()),
                    coordinates: root.downgrade(),
                    origin,
                    position: origin,
                    timestamp: event.timestamp(),
                    intent: Intent::Pending,
                    owned: false,
                },
            );
            reject
        };
        if reject {
            this.cancel();
            event.set_handled(true);
        }
    }

    fn pointer_moved(this: &Self, event: &PointerEventArgs) {
        this.update(event);
    }

    fn pointer_released(this: &Self, event: &PointerReleasedEventArgs) {
        this.release(event);
    }

    fn pointer_capture_lost(this: &Self, pointer: &Rc<dyn IPointer>) {
        this.contacts.borrow_mut().remove(&pointer.id());
    }
}

pub(super) fn attach(bar: &Ref<Control>, host: ExpansionController) {
    let gesture = RevealGesture::new(host);
    ACTIVE.with(|active| {
        let mut active = active.borrow_mut();
        active.retain(|gesture| gesture.upgrade().is_some());
        active.push(gesture.downgrade());
    });
    bar.gesture_recognizers().add(gesture.clone());
    let loaded = gesture.clone();
    let load = bar.add_handler(Control::loaded_event(), move |_, _| loaded.watch_root());
    gesture.watch_root();
    let unloaded = gesture.clone();
    let unload = bar.add_handler(Control::unloaded_event(), move |_, _| {
        unloaded.cancel();
        unloaded.unwatch();
    });
    // A coalesced release can contain movement without a preceding move event.
    // Observe it before the Button, whose native release would otherwise click.
    let released = gesture.clone();
    let release = bar.add_handler_with(
        InputElement::pointer_released_event(),
        move |_, event| released.release(event),
        RoutingStrategies::TUNNEL,
        true,
    );
    let changed = gesture.downgrade();
    let properties = bar.property_changed(move |event| {
        if event.property() == Visual::bounds_property().as_property()
            || event.property() == InputElement::is_effectively_enabled_property().as_property()
            || event.property() == InputElement::is_hit_test_visible_property().as_property()
        {
            if let Some(gesture) = changed.upgrade() {
                gesture.cancel();
            }
        }
    });
    let visible = gesture.downgrade();
    let visibility = bar.is_effectively_visible_changed(move || {
        if let Some(gesture) = visible.upgrade() {
            gesture.cancel();
        }
    });
    let weak = bar.downgrade();
    on_cleanup(move || {
        gesture.cancel();
        gesture.unwatch();
        properties.dispose();
        visibility.dispose();
        if let Some(bar) = weak.upgrade() {
            bar.remove_handler(Control::loaded_event(), load);
            bar.remove_handler(Control::unloaded_event(), unload);
            bar.remove_handler(InputElement::pointer_released_event(), release);
            bar.gesture_recognizers().remove(&gesture);
        }
    });
}

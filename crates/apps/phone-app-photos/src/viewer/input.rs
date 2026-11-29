//! Native pointer ownership for photo paging, release-based double tap and
//! midpoint-anchored pinch. One-finger zoomed panning remains a ScrollViewer
//! gesture, including its native inertia. Raw input is observed (never handled)
//! only to keep the first contact current while that native recognizer owns it.
use super::{Viewport, geometry};
use ferroui_base::input::gesture_recognizers::{
    GestureRecognizer, GestureRecognizerImpl, ScrollGestureRecognizer,
};
use ferroui_base::input::raw::{RawPointerEventArgs, RawPointerEventType as RawKind};
use ferroui_base::input::{
    IPointer, InputManager, Pointer, PointerEventArgs, PointerPressedEventArgs,
    PointerReleasedEventArgs, PointerType,
};
use ferroui_base::reactive::{ObservableExt, Subscription};
use ferroui_base::{
    FerroObjectImpl, Point, Ref, Size, StyledElementImpl, ferro_class, ferro_impl_classes,
    instantiate,
};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

struct Contact {
    pointer: Weak<dyn IPointer>,
    id: i32,
    kind: PointerType,
    origin: Point,
    point: Point,
    started: u64,
    updated: u64,
    velocity_x: f64,
    tolerance: Size,
    double_size: Size,
    double_ms: u64,
    moved: bool,
}

impl Contact {
    fn update(&mut self, point: Point, time: u64) {
        if point == self.point && time == self.updated {
            return;
        }
        if point != self.point && time > self.updated {
            self.velocity_x = (point.x - self.point.x) / (time - self.updated) as f64;
            self.updated = time;
        } else if time.saturating_sub(self.updated) > 100 {
            self.velocity_x = 0.0;
            self.updated = time;
        }
        self.point = point;
        self.moved |= (point.x - self.origin.x).abs() > self.tolerance.width
            || (point.y - self.origin.y).abs() > self.tolerance.height;
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Idle,
    Single {
        owned: bool,
        horizontal: Option<bool>,
    },
    Pinch {
        distance: f64,
        scale: f64,
        image: Point,
    },
    Consumed,
}

#[derive(Clone, Copy)]
struct Tap {
    point: Point,
    time: u64,
    kind: PointerType,
}

struct State {
    contacts: Vec<Contact>,
    mode: Mode,
    tap: Option<Tap>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            contacts: Vec::new(),
            mode: Mode::Idle,
            tap: None,
        }
    }
}

#[repr(C)]
pub(super) struct PhotoGesture {
    base: GestureRecognizer,
    viewport: Weak<Viewport>,
    state: RefCell<State>,
    transferring: Cell<bool>,
    raw: RefCell<Option<Subscription>>,
}

ferro_class!(PhotoGesture: GestureRecognizer);
ferro_impl_classes!(PhotoGesture: FerroObjectImpl, StyledElementImpl);

impl PhotoGesture {
    pub(super) fn new(viewport: Weak<Viewport>) -> Ref<Self> {
        let this = instantiate(Self {
            base: GestureRecognizer::construct(),
            viewport,
            state: RefCell::new(State::default()),
            transferring: Cell::new(false),
            raw: RefCell::new(None),
        });
        if let Some(manager) = InputManager::instance() {
            let weak = this.downgrade();
            *this.raw.borrow_mut() = Some(manager.pre_process().subscribe_fn_guard(move |event| {
                if let (Some(this), Some(pointer)) =
                    (weak.upgrade(), event.downcast_ref::<RawPointerEventArgs>())
                {
                    this.observe_raw(pointer);
                }
            }));
        }
        this
    }

    pub(super) fn cancel(&self) {
        let mut state = self.state.borrow_mut();
        state.tap = None;
        state.mode = if state.contacts.is_empty() {
            Mode::Idle
        } else {
            Mode::Consumed
        };
    }

    pub(super) fn detach(&self) {
        self.cancel();
        self.raw.borrow_mut().take();
    }

    fn owned(&self, pointer: &dyn IPointer) -> bool {
        pointer
            .as_any()
            .downcast_ref::<Pointer>()
            .and_then(Pointer::captured_gesture_recognizer)
            .is_some_and(|r| std::ptr::eq::<GestureRecognizer>(&*r, &self.base))
    }

    fn remove(&self, id: i32) {
        let mut state = self.state.borrow_mut();
        state.contacts.retain(|c| c.id != id);
        if state.contacts.is_empty() {
            state.mode = Mode::Idle;
        } else {
            state.mode = Mode::Consumed;
            state.tap = None;
        }
    }

    fn observe_raw(&self, event: &RawPointerEventArgs) {
        let Some(target) = self.target() else {
            return;
        };
        let Some(root) = event.root().try_root_element() else {
            return;
        };
        if !root.is_visual_ancestor_of(&target) {
            return;
        }
        if event.type_() == RawKind::TouchBegin && !self.state.borrow().contacts.is_empty() {
            if event
                .input_hit_test_result()
                .1
                .is_some_and(|hit| !target.is_visual_ancestor_of(&hit) && hit != target)
            {
                self.cancel();
            }
        }
        if !matches!(
            event.type_(),
            RawKind::TouchUpdate | RawKind::TouchEnd | RawKind::TouchCancel
        ) {
            return;
        }
        let Some(pointer) = event
            .device()
            .as_pointer_device()
            .and_then(|d| d.try_get_pointer(event))
        else {
            return;
        };
        let Some(point) = root.translate_point(event.position(), &target) else {
            return;
        };
        if !point.x.is_finite() || !point.y.is_finite() {
            self.cancel();
            return;
        }
        {
            let mut state = self.state.borrow_mut();
            let Some(contact) = state.contacts.iter_mut().find(|c| c.id == pointer.id()) else {
                return;
            };
            contact.update(point, event.timestamp());
            if contact.moved {
                state.tap = None;
            }
        }
        if event.type_() == RawKind::TouchCancel {
            self.cancel();
            self.remove(pointer.id());
        } else if event.type_() == RawKind::TouchEnd && !self.owned(&*pointer) {
            // A native ScrollViewer owns this release and will not route it
            // back to us. A stationary implicit capture still routes normally.
            if matches!(self.state.borrow().mode, Mode::Consumed)
                || pointer
                    .as_any()
                    .downcast_ref::<Pointer>()
                    .is_some_and(|p| p.captured_gesture_recognizer().is_some())
            {
                self.remove(pointer.id());
            }
        }
    }

    fn capture_contacts(&self, viewport: &Viewport) {
        let pointers = self
            .state
            .borrow()
            .contacts
            .iter()
            .filter_map(|c| c.pointer.upgrade())
            .collect::<Vec<_>>();
        self.transferring.set(true);
        viewport.stop_scroll();
        for pointer in pointers {
            self.capture(&pointer);
        }
        self.transferring.set(false);
    }
}

impl GestureRecognizerImpl for PhotoGesture {
    fn pointer_pressed(this: &Self, event: &PointerPressedEventArgs) {
        if !event.properties().is_left_button_pressed {
            return;
        }
        let (Some(viewport), Some(target)) = (this.viewport.upgrade(), this.target()) else {
            return;
        };
        if !viewport.input_allowed() {
            this.cancel();
            return;
        }
        let point = event.get_position(Some(&target));
        if !point.x.is_finite() || !point.y.is_finite() {
            this.cancel();
            return;
        }
        let settings = target.get_platform_settings();
        let kind = event.pointer().type_();
        let mut state = this.state.borrow_mut();
        state.contacts.retain(|c| {
            // A live touch remains held even after a covering surface cancels
            // native capture. Weak ownership distinguishes that contact from
            // one whose TouchDevice has ended/disposed it, without rearming a
            // second finger while the retired first finger is still down.
            c.id != event.pointer().id()
                && c.pointer.upgrade().is_some_and(|pointer| {
                    c.kind == PointerType::Touch
                        || pointer.captured().is_some()
                        || pointer
                            .as_any()
                            .downcast_ref::<Pointer>()
                            .is_some_and(|p| p.captured_gesture_recognizer().is_some())
                })
        });
        if state.contacts.is_empty() {
            state.mode = Mode::Single {
                owned: false,
                horizontal: None,
            };
        }
        state.contacts.push(Contact {
            pointer: Rc::downgrade(event.pointer()),
            id: event.pointer().id(),
            kind,
            origin: point,
            point,
            started: event.timestamp(),
            updated: event.timestamp(),
            velocity_x: 0.0,
            tolerance: settings
                .as_ref()
                .map_or(Size::new(6.0, 6.0), |s| s.get_tap_size(kind)),
            double_size: settings
                .as_ref()
                .map_or(Size::new(16.0, 16.0), |s| s.get_double_tap_size(kind)),
            double_ms: settings
                .as_ref()
                .map_or(500, |s| s.get_double_tap_time(kind).as_millis() as u64),
            moved: false,
        });
        let count = state.contacts.len();
        if count == 1 {
            return;
        }
        state.tap = None;
        if count == 2
            && state.contacts.iter().all(|c| c.kind == PointerType::Touch)
            && !matches!(state.mode, Mode::Consumed)
        {
            let a = state.contacts[0].point;
            let b = state.contacts[1].point;
            let distance = (b.x - a.x).hypot(b.y - a.y);
            let middle = Point::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
            state.mode = if distance >= 4.0 {
                Mode::Pinch {
                    distance,
                    scale: viewport.scale.get(),
                    image: geometry::image_point(viewport.offset(), middle, viewport.scale.get()),
                }
            } else {
                Mode::Consumed
            };
        } else {
            state.mode = Mode::Consumed;
        }
        drop(state);
        this.capture_contacts(&viewport);
        event.set_handled(true);
        event.prevent_gesture_recognition();
    }

    fn pointer_moved(this: &Self, event: &PointerEventArgs) {
        let (Some(viewport), Some(target)) = (this.viewport.upgrade(), this.target()) else {
            return;
        };
        if !viewport.input_allowed() {
            this.cancel();
            event.set_handled(true);
            return;
        }
        let point = event.get_position(Some(&target));
        if !point.x.is_finite() || !point.y.is_finite() {
            this.cancel();
            return;
        }
        let mut state = this.state.borrow_mut();
        let Some(index) = state
            .contacts
            .iter()
            .position(|c| c.id == event.pointer().id())
        else {
            return;
        };
        state.contacts[index].update(point, event.timestamp());
        if state.contacts[index].moved {
            state.tap = None;
        }
        match state.mode {
            Mode::Pinch {
                distance,
                scale,
                image,
            } if state.contacts.len() == 2 => {
                let (a, b) = (state.contacts[0].point, state.contacts[1].point);
                let next = scale * (b.x - a.x).hypot(b.y - a.y) / distance;
                let middle = Point::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5);
                drop(state);
                viewport.set_zoom(next, image, middle);
                event.set_handled(true);
                event.prevent_gesture_recognition();
            }
            Mode::Single {
                mut owned,
                mut horizontal,
            } => {
                if viewport.scale.get() > 1.001 {
                    return;
                } // native pan/inertia
                let contact = &state.contacts[index];
                let (dx, dy) = (point.x - contact.origin.x, point.y - contact.origin.y);
                if horizontal.is_none() && dx.abs().max(dy.abs()) >= 8.0 {
                    horizontal = Some(dx.abs() > dy.abs() * 1.15);
                }
                if horizontal.is_some() && event.pointer().type_() != PointerType::Mouse {
                    owned = true;
                }
                state.mode = Mode::Single { owned, horizontal };
                drop(state);
                if owned {
                    this.capture(event.pointer());
                    event.set_handled(true);
                }
            }
            Mode::Consumed => {
                event.set_handled(true);
                event.prevent_gesture_recognition();
            }
            _ => {}
        }
    }

    fn pointer_released(this: &Self, event: &PointerReleasedEventArgs) {
        let (Some(viewport), Some(target)) = (this.viewport.upgrade(), this.target()) else {
            return;
        };
        let point = event.get_position(Some(&target));
        let mut state = this.state.borrow_mut();
        let Some(index) = state
            .contacts
            .iter()
            .position(|c| c.id == event.pointer().id())
        else {
            return;
        };
        state.contacts[index].update(point, event.timestamp());
        let contact = state.contacts.remove(index);
        let mode = state.mode;
        state.mode = if state.contacts.is_empty() {
            Mode::Idle
        } else {
            Mode::Consumed
        };
        let mut page = None;
        let mut double = false;
        if viewport.input_allowed() {
            if let Mode::Single {
                mut owned,
                mut horizontal,
            } = mode
            {
                let dx = contact.point.x - contact.origin.x;
                let dy = contact.point.y - contact.origin.y;
                // A host may coalesce an entire short stroke into release.
                // Apply the same axis decision before accepting its endpoint.
                if horizontal.is_none()
                    && dx.abs().max(dy.abs()) >= 8.0
                    && contact.kind != PointerType::Mouse
                    && viewport.scale.get() <= 1.001
                {
                    horizontal = Some(dx.abs() > dy.abs() * 1.15);
                    owned = true;
                }
                if owned && horizontal == Some(true) && viewport.scale.get() <= 1.001 {
                    let distance = dx.abs() >= (viewport.aperture.get().width * 0.18).max(40.0);
                    let flick = dx.abs() >= 24.0
                        && contact.velocity_x.abs() >= 0.55
                        && dx.signum() == contact.velocity_x.signum();
                    if distance || flick {
                        page = Some(dx);
                    }
                } else if !contact.moved
                    && event.timestamp().saturating_sub(contact.started) <= contact.double_ms
                {
                    if let Some(tap) = state.tap.take() {
                        double = tap.kind == contact.kind
                            && event.timestamp().saturating_sub(tap.time) <= contact.double_ms
                            && (tap.point.x - point.x).abs() <= contact.double_size.width * 0.5
                            && (tap.point.y - point.y).abs() <= contact.double_size.height * 0.5;
                    }
                    if !double {
                        state.tap = Some(Tap {
                            point,
                            time: event.timestamp(),
                            kind: contact.kind,
                        });
                    }
                } else {
                    state.tap = None;
                }
            } else {
                state.tap = None;
            }
        } else {
            state.tap = None;
        }
        drop(state);
        if this.owned(&**event.pointer()) || page.is_some() || double {
            event.set_handled(true);
            event.prevent_gesture_recognition();
        }
        if double {
            viewport.double_tap(point);
        } else if let Some(delta) = page {
            viewport.page(delta);
        }
    }

    fn pointer_capture_lost(this: &Self, pointer: &Rc<dyn IPointer>) {
        if this.transferring.get() {
            return;
        }
        let native_scroll = pointer
            .as_any()
            .downcast_ref::<Pointer>()
            .and_then(Pointer::captured_gesture_recognizer)
            .is_some_and(|r| r.cast::<ScrollGestureRecognizer>().is_some());
        let mut state = this.state.borrow_mut();
        if !state.contacts.iter().any(|c| c.id == pointer.id()) {
            return;
        }
        state.tap = None;
        if native_scroll && matches!(state.mode, Mode::Single { .. }) {
            if let Some(contact) = state.contacts.iter_mut().find(|c| c.id == pointer.id()) {
                contact.moved = true;
            }
        } else {
            state.mode = Mode::Consumed;
        }
    }
}

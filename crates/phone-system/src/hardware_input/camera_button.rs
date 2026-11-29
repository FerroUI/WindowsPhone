//! A held frame button is a physical press transaction, not a second click.
use super::*;
use ferroui_base::input::{IPointer, InputElement, Key, Pointer};
use ferroui_base::interactivity::RoutingStrategies;
use ferroui_base::reactive::Subscription;
use ferroui_base::threading::{DispatcherPriority, DispatcherTimer};
use ferroui_base::{Point, Ref};
use ferroui_controls::{Button, Grid};
use std::{cell::RefCell, collections::BTreeMap, rc::Weak, time::Duration};

const HOLD_MS: u64 = 1001;

struct Press {
    id: i32,
    origin: Point,
    started: u64,
    epoch: u64,
    route: Route,
}

#[derive(Default)]
struct Input {
    contacts: BTreeMap<i32, Weak<dyn IPointer>>,
    press: Option<Press>,
    suppress_click: bool,
    timer: Option<Subscription>,
}

#[derive(Default)]
struct State(RefCell<Input>);

fn has_capture(pointer: &dyn IPointer) -> bool {
    pointer.captured().is_some()
        || pointer
            .as_any()
            .downcast_ref::<Pointer>()
            .is_some_and(|pointer| pointer.captured_gesture_recognizer().is_some())
}

pub(super) fn cancel(ui: &Session) {
    let state = ui.state::<State>();
    let mut input = state.0.borrow_mut();
    input.timer.take();
    if input.press.take().is_some() {
        input.suppress_click = true;
    }
}

fn held(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, state: &State) {
    let accepted = {
        let mut input = state.0.borrow_mut();
        let accepted = input.contacts.len() == 1
            && input.press.as_ref().is_some_and(|press| {
                press.epoch == vm.document_epoch() && press.route == vm.route()
            });
        input.timer.take();
        input.press.take();
        input.suppress_click = true;
        accepted
    };
    if accepted {
        camera(vm, ui, true);
    }
}

/// Observe the entire simulated frame so a second contact anywhere cancels a
/// pending Camera hold, including touches outside the narrow hardware button.
pub(crate) fn attach_frame(root: &Ref<Grid>, vm: Rc<PhoneViewModel>, ui: Rc<Session>) {
    let state = ui.state::<State>();
    let pressed = state.clone();
    root.add_handler_with(
        InputElement::pointer_pressed_event(),
        move |_, event| {
            if !event.properties().is_left_button_pressed {
                return;
            }
            let mut input = pressed.0.borrow_mut();
            // Native scroll/gesture capture can consume the release before it
            // routes through this frame. A reused mouse is also a new contact.
            input.contacts.retain(|id, pointer| {
                *id != event.pointer().id()
                    && pointer
                        .upgrade()
                        .is_some_and(|pointer| has_capture(&*pointer))
            });
            let fresh = input.contacts.is_empty();
            input
                .contacts
                .insert(event.pointer().id(), Rc::downgrade(event.pointer()));
            if fresh {
                input.suppress_click = false;
            }
            if input.contacts.len() > 1 {
                input.timer.take();
                input.press.take();
                input.suppress_click = true;
            }
        },
        RoutingStrategies::TUNNEL,
        true,
    );
    let released = state.clone();
    let release_ui = ui.clone();
    let release_vm = vm.clone();
    root.add_handler_with(
        InputElement::pointer_released_event(),
        move |_, event| {
            let overdue = released.0.borrow().press.as_ref().is_some_and(|press| {
                press.id == event.pointer().id()
                    && event.timestamp().saturating_sub(press.started) >= HOLD_MS
            });
            if overdue {
                held(&release_vm, &release_ui, &released);
            }
            let mut input = released.0.borrow_mut();
            input.contacts.remove(&event.pointer().id());
            if input
                .press
                .as_ref()
                .is_some_and(|press| press.id == event.pointer().id())
            {
                input.timer.take();
                input.press.take();
            }
        },
        RoutingStrategies::TUNNEL,
        true,
    );
    root.unloaded(move |_, _| {
        *state.0.borrow_mut() = Input::default();
    });
}

pub(crate) fn attach_camera_button(button: &Ref<Button>, vm: Rc<PhoneViewModel>, ui: Rc<Session>) {
    let state = ui.state::<State>();
    let pressed = state.clone();
    let weak_button = button.downgrade();
    let press_ui = ui.clone();
    let press_vm = vm.clone();
    button.add_handler_with(
        InputElement::pointer_pressed_event(),
        move |_, event| {
            if !event.properties().is_left_button_pressed {
                return;
            }
            let Some(button) = weak_button.upgrade() else {
                return;
            };
            let mut input = pressed.0.borrow_mut();
            if input.contacts.len() != 1 || input.suppress_click {
                return;
            }
            input.press = Some(Press {
                id: event.pointer().id(),
                origin: event.get_position(Some(&button)),
                started: event.timestamp(),
                epoch: press_vm.document_epoch(),
                route: press_vm.route(),
            });
            let weak_state = Rc::downgrade(&pressed);
            let weak_vm = Rc::downgrade(&press_vm);
            let weak_ui = Rc::downgrade(&press_ui);
            input.timer = Some(DispatcherTimer::run_once(
                move || {
                    if let (Some(state), Some(vm), Some(ui)) =
                        (weak_state.upgrade(), weak_vm.upgrade(), weak_ui.upgrade())
                    {
                        held(&vm, &ui, &state);
                    }
                },
                Duration::from_millis(HOLD_MS),
                DispatcherPriority::INPUT,
            ));
        },
        RoutingStrategies::TUNNEL,
        true,
    );
    let moved = state.clone();
    let weak_button = button.downgrade();
    button.add_handler_with(
        InputElement::pointer_moved_event(),
        move |_, event| {
            let Some(button) = weak_button.upgrade() else {
                return;
            };
            let position = event.get_position(Some(&button));
            let mut input = moved.0.borrow_mut();
            if input.press.as_ref().is_some_and(|press| {
                press.id == event.pointer().id()
                    && (position.x - press.origin.x).hypot(position.y - press.origin.y) > 8.0
            }) {
                input.timer.take();
                input.press.take();
                input.suppress_click = true;
            }
        },
        RoutingStrategies::TUNNEL,
        true,
    );
    let lost = state.clone();
    button.add_handler_with(
        InputElement::pointer_capture_lost_event(),
        move |_, event| {
            let mut input = lost.0.borrow_mut();
            if input
                .press
                .as_ref()
                .is_some_and(|press| press.id == event.pointer().id())
            {
                input.timer.take();
                input.press.take();
                input.suppress_click = true;
            }
            input.contacts.remove(&event.pointer().id());
        },
        RoutingStrategies::DIRECT,
        true,
    );
    let click = state.clone();
    button.add_handler(Button::click_event(), move |_, event| {
        let suppressed = std::mem::take(&mut click.0.borrow_mut().suppress_click);
        if !suppressed {
            camera(&vm, &ui, false);
        }
        event.set_handled(true);
    });
    let keyboard = state.clone();
    button.add_handler_with(
        InputElement::key_down_event(),
        move |_, event| {
            let mut input = keyboard.0.borrow_mut();
            input.contacts.retain(|_, pointer| {
                pointer
                    .upgrade()
                    .is_some_and(|pointer| has_capture(&*pointer))
            });
            if matches!(event.key, Key::Space | Key::Enter) && input.contacts.is_empty() {
                // Cancellation may suppress a click which never arrives after
                // capture loss. An independent keyboard activation is fresh.
                input.suppress_click = false;
            }
        },
        RoutingStrategies::TUNNEL,
        true,
    );
    button.unloaded(move |_, _| {
        let mut input = state.0.borrow_mut();
        input.timer.take();
        input.press.take();
        input.suppress_click = true;
    });
}

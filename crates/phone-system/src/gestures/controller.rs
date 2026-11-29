use super::{
    drag, feedback,
    motion::{Axis, Motion},
};
use crate::session::Session;
use ferroui_base::input::{
    ContextRequestedEventArgs, IPointer, InputElement, MouseButton, Pointer, PointerEventArgs,
    PointerPressedEventArgs, PointerReleasedEventArgs, PointerType,
};
use ferroui_base::reactive::Subscription;
use ferroui_base::threading::{DispatcherPriority, DispatcherTimer};
use ferroui_base::{Ref, WeakRef};
use ferroui_controls::{Control, Grid, Slider, TextBox, ToggleSwitch};
use phone_domain::{Id, Route};
use phone_state::PhoneViewModel;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    rc::{Rc, Weak},
    time::{Duration, Instant},
};

#[path = "controller_native.rs"]
mod native;
use native::NativeContact;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Pending,
    Native,
    Scroll,
    Swipe,
    OpenNotifications,
    ExpandNotifications,
    CloseNotifications,
    Unlock,
    Drag,
    Held,
    DismissNotification,
    DismissAllNotifications,
    Canceled,
}
#[derive(Clone)]
pub(super) struct Hover {
    pub target: Id,
    pub center: bool,
    pub after: bool,
    pub entered: Instant,
}
pub(super) struct Contact {
    pub pointer: Rc<dyn IPointer>,
    pub motion: Motion,
    pub route: Route,
    pub epoch: u64,
    pub mode: Mode,
    pub tile: Option<Id>,
    pub notification: Option<crate::notifications::Dismissal>,
    pub back: bool,
    pub context: Option<WeakRef<Control>>,
    pub held: bool,
    pub hover: Option<Hover>,
    pub drop_area: Option<drag::DropArea>,
    pub notification_open: bool,
    pub locked: bool,
}
pub(super) struct Controller {
    pub root: WeakRef<Grid>,
    pub vm: Weak<PhoneViewModel>,
    pub ui: Weak<Session>,
    pub contacts: RefCell<BTreeMap<i32, Contact>>,
    pointers: RefCell<Vec<Weak<dyn IPointer>>>,
    native: RefCell<BTreeMap<i32, NativeContact>>,
    aborted: RefCell<BTreeMap<i32, Weak<dyn IPointer>>>,
    pub drag_visual: RefCell<Option<drag::VisualDrag>>,
    pub feedback: RefCell<Option<feedback::Feedback>>,
    hold_timer: RefCell<Option<Subscription>>,
    drag_timer: RefCell<Option<Subscription>>,
    transitioning: Cell<bool>,
}
impl Controller {
    pub fn new(root: &Ref<Grid>, vm: &Rc<PhoneViewModel>, ui: &Rc<Session>) -> Rc<Self> {
        Rc::new(Self {
            root: root.downgrade(),
            vm: Rc::downgrade(vm),
            ui: Rc::downgrade(ui),
            contacts: RefCell::new(BTreeMap::new()),
            pointers: RefCell::new(Vec::new()),
            native: RefCell::new(BTreeMap::new()),
            aborted: RefCell::new(BTreeMap::new()),
            drag_visual: RefCell::new(None),
            feedback: RefCell::new(None),
            hold_timer: RefCell::new(None),
            drag_timer: RefCell::new(None),
            transitioning: Cell::new(false),
        })
    }
    pub fn cancel(&self) -> bool {
        if let (Some(vm), Some(ui)) = (self.vm.upgrade(), self.ui.upgrade()) {
            ui.state::<crate::hardware::HardwareState>()
                .end_interaction(vm.now());
        }
        self.hold_timer.borrow_mut().take();
        self.drag_timer.borrow_mut().take();
        let contacts = self.contacts.take();
        let mut pointers = self
            .pointers
            .take()
            .into_iter()
            .filter_map(|pointer| pointer.upgrade())
            .collect::<Vec<_>>();
        pointers.extend(
            self.native
                .take()
                .into_values()
                .filter_map(|contact| contact.pointer.upgrade()),
        );
        pointers.extend(
            self.aborted
                .take()
                .into_values()
                .filter_map(|pointer| pointer.upgrade()),
        );
        let active = !contacts.is_empty() || !pointers.is_empty();
        self.clear_feedback();
        self.cancel_native_controls();
        for pointer in pointers {
            pointer.capture(None);
        }
        for contact in contacts.into_values() {
            contact.pointer.capture(None);
        }
        active
    }
    pub fn lost(&self, id: i32) {
        if self.transitioning.get() {
            return;
        }
        self.aborted.borrow_mut().remove(&id);
        // Capturing a native gesture sends capture loss to the old element.
        // That transfer is still one live sequence, not its cancellation.
        self.native.borrow_mut().retain(|key, contact| {
            *key != id
                || contact.pointer.upgrade().is_some_and(|pointer| {
                    pointer
                        .as_any()
                        .downcast_ref::<Pointer>()
                        .is_some_and(|pointer| pointer.captured_gesture_recognizer().is_some())
                })
        });
        if let (Some(vm), Some(ui)) = (self.vm.upgrade(), self.ui.upgrade()) {
            ui.state::<crate::hardware::HardwareState>()
                .end_interaction(vm.now());
        }
        let contact = self.contacts.borrow_mut().remove(&id);
        if contact.is_some() {
            self.hold_timer.borrow_mut().take();
            self.drag_timer.borrow_mut().take();
            self.clear_feedback();
        }
    }
    fn clear_feedback(&self) {
        drag::clear(self);
        feedback::clear(self, false);
        if let Some(ui) = self.ui.upgrade() {
            if ui.drop_target.get_untracked().is_some() {
                ui.drop_target.set(None);
            }
        }
    }
    fn capture(&self, pointer: &Rc<dyn IPointer>) {
        if let Some(root) = self.root.upgrade() {
            self.transitioning.set(true);
            pointer.capture(Some(&root.upcast::<InputElement>()));
            if let Some(pointer) = pointer.as_any().downcast_ref::<Pointer>() {
                pointer.set_is_gesture_recognition_skipped(true);
            }
            self.transitioning.set(false);
        }
    }
    pub fn pressed(self: &Rc<Self>, event: &PointerPressedEventArgs) {
        if !event.properties().is_left_button_pressed {
            return;
        }
        let (Some(root), Some(vm), Some(ui)) =
            (self.root.upgrade(), self.vm.upgrade(), self.ui.upgrade())
        else {
            return;
        };
        let point = event.get_position(Some(&root));
        let pointer = event.pointer();
        self.aborted.borrow_mut().remove(&pointer.id());
        self.native
            .borrow_mut()
            .retain(|_, contact| contact.pointer.strong_count() > 0);
        let source = event.source().and_then(|source| source.cast::<Control>());
        if let Some(source) = &source {
            InputElement::set_is_holding_enabled(source, true);
            InputElement::set_is_hold_with_mouse_enabled(source, true);
        }
        let ancestors = source
            .as_ref()
            .map(|source| {
                source
                    .get_self_and_visual_ancestors()
                    .filter_map(|visual| visual.cast::<Control>())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if ancestors
            .iter()
            .any(|control| control.has_name("PhoneVolumePanel"))
        {
            ui.state::<crate::hardware::HardwareState>()
                .begin_interaction(vm.now());
        }
        // Embedded gesture surfaces and native range/toggle controls own their
        // complete pointer sequence, including a second contact. Their thumb
        // movement must never become a shell page swipe. Volume interaction is
        // registered first so its panel remains open throughout a native drag.
        if ancestors.iter().any(|control| {
            control.classes().contains("phone-native-input")
                || control.cast::<Slider>().is_some()
                || control.cast::<ToggleSwitch>().is_some()
        }) {
            self.native
                .borrow_mut()
                .insert(pointer.id(), NativeContact::new(pointer));
            return;
        }
        let tile = ancestors.iter().find_map(|control| {
            control
                .name()
                .and_then(|name| name.strip_prefix("Tile-").and_then(|id| id.parse().ok()))
        });
        let notification = ancestors.iter().find_map(|control| {
            control
                .name()
                .and_then(|name| crate::notifications::Dismissal::from_name(&vm, &name))
        });
        let back = ancestors
            .iter()
            .any(|control| control.has_name("HardwareBack"));
        let context = ancestors
            .iter()
            .find(|control| {
                control
                    .name()
                    .is_some_and(|name| name.starts_with("App-") || name.starts_with("Context-"))
            })
            .map(|control| control.downgrade());
        let editing = ancestors.iter().any(|control| {
            control.cast::<TextBox>().is_some()
                || control
                    .name()
                    .is_some_and(|name| name.starts_with("Hardware") && !back)
        });
        let native = editing
            || ui.restricted_camera.get_untracked()
            || ui.screen_off.get_untracked()
            || crate::app_list::has_native_overlay(&ui)
            || ui
                .state::<phone_alarm_service::AlarmState>()
                .active
                .get_untracked()
                .is_some()
            || ui.state::<crate::hardware::HardwareState>().is_open()
            || ui.menu.get_untracked()
            || ui.dialog.get_untracked().is_some()
            || ui.switcher_open.get_untracked()
            || ui.alphabet.get_untracked();
        let single = self.contacts.borrow().is_empty()
            && (pointer.is_primary() || pointer.type_() == PointerType::Mouse);
        let two_finger_clear = !single
            && !native
            && pointer.type_() == PointerType::Touch
            && (ui.notification_open.get_untracked() || vm.route() == Route::Notifications)
            && !ui.notification_peek.get_untracked()
            && self.contacts.borrow().len() == 1
            && self.contacts.borrow().values().all(|contact| {
                contact.pointer.type_() == PointerType::Touch
                    && contact.notification_open
                    && contact.mode == Mode::Pending
                    && contact.motion.is_tap()
                    && event.timestamp().saturating_sub(contact.motion.started) <= 250
            });
        let mut previous = if single {
            Vec::new()
        } else {
            self.hold_timer.borrow_mut().take();
            self.drag_timer.borrow_mut().take();
            let mut contacts = self.contacts.borrow_mut();
            contacts
                .values_mut()
                .map(|contact| {
                    contact.mode = if two_finger_clear {
                        Mode::DismissAllNotifications
                    } else {
                        Mode::Canceled
                    };
                    contact.pointer.clone()
                })
                .collect::<Vec<_>>()
        };
        {
            let mut pointers = self.pointers.borrow_mut();
            pointers.retain(|old| old.upgrade().is_some_and(|old| old.id() != pointer.id()));
            if !single {
                for old in pointers.iter().filter_map(Weak::upgrade) {
                    if !previous.iter().any(|other| other.id() == old.id()) {
                        previous.push(old);
                    }
                }
            }
            pointers.push(Rc::downgrade(pointer));
        }
        self.contacts.borrow_mut().insert(
            pointer.id(),
            Contact {
                pointer: pointer.clone(),
                motion: Motion::new(point.x, point.y, event.timestamp()),
                route: vm.route(),
                epoch: vm.document_epoch(),
                mode: if two_finger_clear {
                    Mode::DismissAllNotifications
                } else if !single {
                    Mode::Canceled
                } else if native {
                    Mode::Native
                } else {
                    Mode::Pending
                },
                tile,
                notification,
                back,
                context: context.clone(),
                held: false,
                hover: None,
                drop_area: None,
                notification_open: ui.notification_open.get_untracked()
                    || vm.route() == Route::Notifications,
                locked: ui.locked.get_untracked() || vm.route() == Route::Lock,
            },
        );
        for old in previous {
            if two_finger_clear {
                self.capture(&old);
            } else {
                old.capture(None);
            }
        }
        if !single {
            event.set_handled(true);
            self.capture(pointer);
            self.clear_feedback();
            return;
        }
        if !native && (tile.is_some() || back || context.is_some()) {
            let weak = Rc::downgrade(self);
            let id = pointer.id();
            *self.hold_timer.borrow_mut() = Some(DispatcherTimer::run_once(
                move || {
                    if let Some(controller) = weak.upgrade() {
                        controller.hold(id);
                    }
                },
                Duration::from_millis(500),
                DispatcherPriority::INPUT,
            ));
        }
    }
    pub fn hold(self: &Rc<Self>, id: i32) {
        let (Some(vm), Some(ui)) = (self.vm.upgrade(), self.ui.upgrade()) else {
            return;
        };
        let plan = {
            let mut contacts = self.contacts.borrow_mut();
            let Some(contact) = contacts.get_mut(&id) else {
                return;
            };
            if contact.held
                || contact.mode != Mode::Pending
                || !contact.motion.is_tap()
                || contact.route != vm.route()
            {
                return;
            }
            contact.held = true;
            let owned = contact.tile.is_some() || contact.back || contact.context.is_some();
            if owned {
                contact.mode = if contact.tile.is_some() {
                    Mode::Drag
                } else {
                    Mode::Held
                };
            }
            (
                contact.pointer.clone(),
                contact.tile,
                contact.back,
                contact.context.clone(),
                owned,
            )
        };
        self.hold_timer.borrow_mut().take();
        if plan.4 {
            self.capture(&plan.0);
        }
        if let Some(id) = plan.1 {
            ui.edit_tile.set(Some(id));
            self.start_drag_timer();
        } else if plan.2 {
            ui.switcher_open.set(true);
        } else if let Some(context) = plan.3.and_then(|weak| weak.upgrade()) {
            context.raise_event(&ContextRequestedEventArgs::new());
        }
    }
    pub fn moved(self: &Rc<Self>, event: &PointerEventArgs) {
        if self.aborted.borrow().contains_key(&event.pointer().id()) {
            event.set_handled(true);
            return;
        }
        let (Some(root), Some(vm), Some(ui)) =
            (self.root.upgrade(), self.vm.upgrade(), self.ui.upgrade())
        else {
            return;
        };
        let point = event.get_position(Some(&root));
        let (capture, owned, dragging, cancel_hold) = {
            let mut contacts = self.contacts.borrow_mut();
            let Some(contact) = contacts.get_mut(&event.pointer().id()) else {
                return;
            };
            contact.motion.update(point.x, point.y, event.timestamp());
            if contact.route != vm.route()
                || contact.epoch != vm.document_epoch()
                || contact.motion.axis == Axis::Invalid
            {
                contact.mode = Mode::Canceled;
            }
            let old = contact.mode;
            if contact.mode == Mode::Pending {
                let (dx, dy) = contact.motion.delta();
                if contact.tile.is_some()
                    && ui.edit_tile.get_untracked().is_some()
                    && !contact.motion.is_tap()
                {
                    contact.mode = Mode::Drag;
                } else if contact.pointer.type_() != PointerType::Mouse {
                    contact.mode = match contact.motion.axis {
                        Axis::Vertical if contact.locked && dy < 0.0 => Mode::Unlock,
                        Axis::Vertical
                            if !contact.notification_open
                                && contact.motion.origin.1 <= 32.0
                                && (!contact.locked
                                    || vm.data().settings.notifications_on_lock)
                                && dy > 0.0 =>
                        {
                            Mode::OpenNotifications
                        }
                        Axis::Vertical
                            if contact.notification_open
                                && ui.notification_peek.get_untracked()
                                && dy > 0.0 =>
                        {
                            Mode::ExpandNotifications
                        }
                        Axis::Vertical
                            if contact.notification_open
                                && contact.motion.origin.1
                                    >= (if ui.notification_peek.get_untracked() {
                                        114.0
                                    } else {
                                        root.bounds().height - 54.0 - 76.0
                                    })
                                && dy < 0.0 =>
                        {
                            Mode::CloseNotifications
                        }
                        Axis::Vertical => Mode::Scroll,
                        Axis::Horizontal
                            if contact.notification_open && contact.notification.is_some() =>
                        {
                            Mode::DismissNotification
                        }
                        Axis::Horizontal
                            if !contact.notification_open
                                && !contact.locked
                                && !ui.menu.get_untracked()
                                && can_swipe(&contact.route, &ui) =>
                        {
                            let _ = dx;
                            Mode::Swipe
                        }
                        _ => Mode::Pending,
                    };
                }
            }
            let owned = matches!(
                contact.mode,
                Mode::Drag
                    | Mode::Swipe
                    | Mode::OpenNotifications
                    | Mode::ExpandNotifications
                    | Mode::CloseNotifications
                    | Mode::Unlock
                    | Mode::Held
                    | Mode::DismissNotification
                    | Mode::DismissAllNotifications
            );
            (
                old != contact.mode && owned,
                owned,
                contact.mode == Mode::Drag,
                !contact.motion.is_tap(),
            )
        };
        if cancel_hold {
            self.hold_timer.borrow_mut().take();
        }
        if capture {
            self.capture(event.pointer());
        }
        if owned {
            event.set_handled(true);
        }
        if dragging {
            self.start_drag_timer();
            drag::update(self, false);
        } else if owned {
            feedback::update(self);
        }
    }
    pub fn released(self: &Rc<Self>, event: &PointerReleasedEventArgs) {
        if let (Some(vm), Some(ui)) = (self.vm.upgrade(), self.ui.upgrade()) {
            ui.state::<crate::hardware::HardwareState>()
                .end_interaction(vm.now());
        }
        if event.initial_press_mouse_button() != MouseButton::Left {
            return;
        }
        self.native.borrow_mut().remove(&event.pointer().id());
        let aborted = self.aborted.borrow_mut().remove(&event.pointer().id());
        if aborted.is_some() {
            event.set_handled(true);
            event.pointer().capture(None);
            return;
        }
        self.moved(event);
        self.hold_timer.borrow_mut().take();
        self.drag_timer.borrow_mut().take();
        let contact = self.contacts.borrow_mut().remove(&event.pointer().id());
        self.pointers.borrow_mut().retain(|pointer| {
            pointer
                .upgrade()
                .is_some_and(|pointer| pointer.id() != event.pointer().id())
        });
        let Some(contact) = contact else {
            // Native surfaces were intentionally excluded at press time. Their
            // map, picker, slider or Pivot owns the complete sequence, including
            // release and its capture. An unrelated shell must not swallow it.
            return;
        };
        // A committed Start/Apps pan transfers its displacement to page
        // choreography. Starting a snap-back here would animate the departing
        // page in the opposite direction and make its snapshot ineligible.
        // Rejected/edge pans still settle back into the current page.
        let committed_shell_swipe = contact.mode == Mode::Swipe
            && self.vm.upgrade().is_some_and(|vm| {
                contact.route == vm.route()
                    && contact.motion.page_swipe(crate::shell::phone_size(&vm).0)
                    && match &contact.route {
                        Route::Start | Route::Folder(_) => contact.motion.delta().0 < 0.0,
                        Route::Apps => contact.motion.delta().0 > 0.0,
                        _ => false,
                    }
            });
        if committed_shell_swipe {
            if let Some(ui) = self.ui.upgrade() {
                ui.state::<crate::page_motion::NavigationMotion>()
                    .commit_neighbor(&contact.route);
            }
        }
        feedback::clear(self, !committed_shell_swipe);
        self.clear_feedback();
        let suppressed = contact.mode != Mode::Native
            && (contact.held || !contact.motion.is_tap() || contact.mode == Mode::Canceled);
        if suppressed {
            event.set_handled(true);
            contact.pointer.capture(None);
        }
        let (Some(vm), Some(ui)) = (self.vm.upgrade(), self.ui.upgrade()) else {
            return;
        };
        if contact.route != vm.route() || contact.epoch != vm.document_epoch() {
            return;
        }
        if matches!(
            contact.mode,
            Mode::DismissNotification | Mode::DismissAllNotifications
        ) && (!(ui.notification_open.get_untracked() || vm.route() == Route::Notifications)
            || ui.notification_peek.get_untracked())
        {
            return;
        }
        match contact.mode {
            Mode::Drag if contact.motion.distance >= 8.0 => drag::finish(&vm, &ui, &contact),
            Mode::OpenNotifications
                if contact.motion.swipe(Axis::Vertical) && contact.motion.delta().1 > 0.0 =>
            {
                ui.notification_peek.set(contact.motion.delta().1 < 220.0);
                ui.notification_open.set(true)
            }
            Mode::ExpandNotifications
                if contact.motion.swipe(Axis::Vertical) && contact.motion.delta().1 > 0.0 =>
            {
                ui.notification_peek.set(false)
            }
            Mode::CloseNotifications
                if contact.motion.swipe(Axis::Vertical) && contact.motion.delta().1 < 0.0 =>
            {
                ui.notification_open.set(false);
                ui.notification_peek.set(false);
                if vm.route() == Route::Notifications {
                    vm.back();
                }
            }
            Mode::Unlock
                if contact.motion.swipe(Axis::Vertical) && contact.motion.delta().1 < 0.0 =>
            {
                crate::hardware_input::unlock(&vm, &ui);
            }
            Mode::DismissNotification if contact.motion.swipe(Axis::Horizontal) => {
                if crate::notifications::contents_visible(&vm, &ui) {
                    if let Some(target) = contact.notification {
                        target.dismiss(&vm);
                    }
                }
            }
            Mode::DismissAllNotifications if contact.motion.swipe(Axis::Horizontal) => {
                let paired = self.contacts.borrow().values().any(|other| {
                    other.mode == Mode::DismissAllNotifications
                        && other.motion.parallel_swipe(&contact.motion)
                });
                if paired {
                    for other in self.contacts.borrow_mut().values_mut() {
                        other.mode = Mode::Canceled;
                    }
                    if crate::notifications::contents_visible(&vm, &ui) {
                        crate::device_notifications::clear(&vm);
                    }
                }
            }
            Mode::Swipe
                if if matches!(contact.route, Route::Start | Route::Folder(_) | Route::Apps) {
                    contact.motion.page_swipe(crate::shell::phone_size(&vm).0)
                } else {
                    contact.motion.swipe(Axis::Horizontal)
                } =>
            {
                complete_swipe(&vm, &ui, &contact.route, contact.motion.delta().0)
            }
            _ => {}
        }
    }
    fn start_drag_timer(self: &Rc<Self>) {
        if self.drag_timer.borrow().is_some() {
            return;
        }
        let weak = Rc::downgrade(self);
        *self.drag_timer.borrow_mut() = Some(DispatcherTimer::run(
            move || {
                weak.upgrade()
                    .is_some_and(|controller| drag::update(&controller, true))
            },
            Duration::from_millis(40),
            DispatcherPriority::BACKGROUND,
        ));
    }
}

fn pivot_count(route: &Route, ui: &Session) -> usize {
    ui.registry().pivot_count(route, ui)
}
fn can_swipe(route: &Route, ui: &Session) -> bool {
    if *route == Route::Apps && crate::app_list::search_active(ui) {
        return false;
    }
    matches!(route, Route::Start | Route::Folder(_) | Route::Apps)
        || ui.registry().can_swipe(route, ui)
}
fn complete_swipe(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, route: &Route, delta: f64) {
    if !can_swipe(route, ui) {
        return;
    }
    match route {
        Route::Start | Route::Folder(_) if delta < 0.0 => {
            ui.state::<crate::page_motion::NavigationMotion>().swiped(
                route,
                delta,
                crate::shell::phone_size(vm).0,
            );
            ui.edit_tile.set(None);
            ui.folder.set(None);
            vm.navigate(Route::Apps);
        }
        Route::Apps if delta > 0.0 => {
            ui.state::<crate::page_motion::NavigationMotion>().swiped(
                route,
                delta,
                crate::shell::phone_size(vm).0,
            );
            vm.home();
        }
        _ => {
            if ui.registry().swipe(vm, ui, delta) {
                return;
            }
            let count = pivot_count(route, ui);
            if count > 0 {
                let current = ui.pivot.get_untracked().min(count - 1);
                ui.pivot.set(if delta < 0.0 {
                    (current + 1) % count
                } else {
                    (current + count - 1) % count
                });
            }
        }
    }
}

#[cfg(test)]
#[path = "controller_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "controller_display_tests.rs"]
mod display_tests;

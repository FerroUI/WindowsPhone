//! Real mounted input validates native Button and ScrollViewer arbitration.
use super::*;
use ferroui_base::input::{Key, PhysicalKey, RawInputModifiers};
use ferroui_base::threading::{CancellationToken, Dispatcher};
use ferroui_base::{ObjectType, Point, Ref};
use ferroui_controls::{Application, ScrollViewer, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroTestAssembly, HeadlessUnitTestSession, HeadlessWindowExtensions,
};
use std::{cell::Cell, time::Duration};

fn run(test: impl FnOnce() + Send + 'static) {
    static ASSEMBLY: FerroTestAssembly = FerroTestAssembly {
        name: "phone-controls.application-bar-gestures",
        test_application: None,
        test_isolation: None,
    };
    HeadlessUnitTestSession::get_or_start_for_assembly(Some(&ASSEMBLY))
        .dispatch(
            move || {
                crate::set_motion_enabled(false);
                crate::install_theme(&Application::current().unwrap());
                crate::set_phone_viewport(400.0, 720.0);
                crate::set_application_bar_placement(crate::ApplicationBarPlacement::Bottom);
                EXPANSION.with(|slot| slot.borrow_mut().take());
                test();
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(30))
        .expect("native application-bar gesture scenario completes");
}

fn frame() {
    Dispatcher::ui_thread().run_jobs(None);
    FerroHeadlessPlatform::force_render_timer_tick(1);
    Dispatcher::ui_thread().run_jobs(None);
}

struct Fixture {
    root: Ref<Control>,
    window: Ref<Window>,
    owner: Owner,
    lifetime: Owner,
    expanded: Signal<bool>,
    enabled: Signal<bool>,
    visible: Signal<bool>,
    visit: Signal<u32>,
    placement: Signal<crate::ApplicationBarPlacement>,
    label: Signal<String>,
    calls: Rc<Cell<u32>>,
}

impl Fixture {
    fn new(mode: ApplicationBarMode, opacity: f64) -> Self {
        let lifetime = Owner::new_root();
        let (expanded, enabled, visible, visit, placement, label) = lifetime.with(|| {
            (
                signal(false),
                signal(true),
                signal(true),
                signal(0u32),
                signal(crate::ApplicationBarPlacement::Bottom),
                signal("SAVE A COPY".to_owned()),
            )
        });
        set_application_bar_controller(
            Rc::new(move || expanded.get()),
            Rc::new(move |value| expanded.set(value)),
        );
        let calls = Rc::new(Cell::new(0));
        let invoked = calls.clone();
        let (root, owner) = rerender(move || {
            let edge = placement.get();
            crate::set_application_bar_placement(edge);
            let action_calls = invoked.clone();
            let menu_calls = invoked.clone();
            let menu = (0..18).map(|index| {
                let called = menu_calls.clone();
                ApplicationBarMenuItem::new(
                    if index == 0 { label.get() } else { format!("MENU ITEM {index}") },
                    move || called.set(called.get() + 1),
                ).with_id(format!("MenuItem{index}")).with_enabled(index != 1).into()
            }).chain(std::iter::once(crate::flat("Keep THIS Case", || {}))).collect();
            let bar = ApplicationBar::new(vec![action(Icon::Plus, "add", move || {
                action_calls.set(action_calls.get() + 1);
            })], expanded.get(), menu).with_mode(mode).with_background_opacity(opacity);
            rsx! {Grid {background:"#146A81",
                ScrollViewer {name:"UnderlyingScroll",content:"retained page content"}
                Border {key:format!("visit-{}",visit.get()),is_enabled:enabled.get(),is_visible:visible.get(),
                    vertical_alignment:if edge.is_landscape(){V::Stretch}else{V::Bottom},
                    horizontal_alignment:match edge {
                        crate::ApplicationBarPlacement::Bottom=>H::Stretch,
                        crate::ApplicationBarPlacement::Left=>H::Left,
                        crate::ApplicationBarPlacement::Right=>H::Right,
                    },{bar.into_element()}}
            }}
        }).mount_root();
        let window = Window::new();
        window.set_width(400.0);
        window.set_height(720.0);
        window.set_content(Some(Control::boxed(root.clone())));
        window.show();
        frame();
        Self {
            root,
            window,
            owner,
            lifetime,
            expanded,
            enabled,
            visible,
            visit,
            placement,
            label,
            calls,
        }
    }

    fn named<T: ObjectType>(&self, name: &str) -> Ref<T> {
        self.root
            .get_visual_descendants()
            .find(|item| item.has_name(name))
            .and_then(|item| item.cast::<T>())
            .unwrap_or_else(|| panic!("missing {name}"))
    }

    fn center(&self, name: &str) -> Point {
        let control = self.named::<Control>(name);
        control
            .translate_point(
                Point::new(control.bounds().width / 2.0, control.bounds().height / 2.0),
                &self.window,
            )
            .unwrap()
    }

    fn stroke(&self, name: &str, dx: f64, dy: f64) {
        let origin = self.center(name);
        let pointer = self.window.touch_begin(origin, RawInputModifiers::NONE);
        for amount in [0.25, 0.5, 1.0] {
            self.window.touch_move(
                &*pointer,
                Point::new(origin.x + dx * amount, origin.y + dy * amount),
                RawInputModifiers::NONE,
            );
        }
        self.window.touch_end(
            &*pointer,
            Point::new(origin.x + dx, origin.y + dy),
            RawInputModifiers::NONE,
        );
        frame();
    }

    fn tap(&self, name: &str) {
        self.stroke(name, 0.0, 0.0);
    }
    fn closed(&self) {
        assert!(!self.expanded.get_untracked());
        assert!(
            self.named::<Control>("PhoneApplicationBar")
                .classes()
                .contains("collapsed")
        );
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        cancel_application_bar_gestures();
        self.window.close();
        self.window.set_content(None);
        self.owner.dispose();
        self.lifetime.dispose();
        frame();
        EXPANSION.with(|slot| slot.borrow_mut().take());
        crate::set_application_bar_placement(crate::ApplicationBarPlacement::Bottom);
        crate::set_motion_enabled(true);
    }
}

#[test]
fn upward_native_reveal_preserves_default_and_mini_commands_for_every_opacity() {
    run(|| {
        for mode in [ApplicationBarMode::Default, ApplicationBarMode::Minimized] {
            for opacity in [1.0, 0.5, 0.0] {
                let f = Fixture::new(mode, opacity);
                let original = f.named::<Button>("AppBarAction-add");
                let body = f.named::<ScrollViewer>("UnderlyingScroll");
                let bounds = body.bounds();
                f.stroke("AppBarMore", 0.0, -90.0);
                assert!(f.expanded.get_untracked());
                assert_eq!(
                    f.calls.get(),
                    0,
                    "a reveal never invokes the underlying command"
                );
                assert!(original.ptr_eq(&f.named::<Button>("AppBarAction-add")));
                assert!(body.ptr_eq(&f.named::<ScrollViewer>("UnderlyingScroll")));
                assert_eq!(body.bounds(), bounds);
                f.tap("AppBarAction-add");
                f.closed();
                assert_eq!(f.calls.get(), 1);
                assert_eq!(
                    f.named::<Control>("PhoneApplicationBar").bounds().height,
                    if mode == ApplicationBarMode::Minimized {
                        25.0
                    } else {
                        60.0
                    }
                );
                f.tap("AppBarMore");
                assert!(f.expanded.get_untracked());
                f.tap("AppBarMore");
                f.closed();
            }
        }
    });
}

#[test]
fn rejected_and_coalesced_drags_do_not_click_but_small_tap_jitter_does() {
    run(|| {
        let f = Fixture::new(ApplicationBarMode::Default, 0.5);
        for (dx, dy) in [(0.0, -16.0), (0.0, 16.0), (16.0, 0.0), (16.0, -16.0)] {
            f.stroke("AppBarAction-add", dx, dy);
            f.closed();
            assert_eq!(
                f.calls.get(),
                0,
                "a rejected drag inside the button cannot activate it"
            );
        }
        let origin = f.center("AppBarAction-add");
        let pointer = f.window.touch_begin(origin, RawInputModifiers::NONE);
        f.window.touch_move(
            &*pointer,
            Point::new(origin.x + 18.0, origin.y),
            RawInputModifiers::NONE,
        );
        f.window
            .touch_end(&*pointer, origin, RawInputModifiers::NONE);
        frame();
        assert_eq!(
            f.calls.get(),
            0,
            "returning to the starting point does not restore a tap"
        );
        let pointer = f.window.touch_begin(origin, RawInputModifiers::NONE);
        f.window.touch_end(
            &*pointer,
            Point::new(origin.x, origin.y - 16.0),
            RawInputModifiers::NONE,
        );
        frame();
        assert_eq!(
            f.calls.get(),
            0,
            "release-only displacement is checked before native Button activation"
        );
        let pointer = f.window.touch_begin(origin, RawInputModifiers::NONE);
        f.window.touch_move(
            &*pointer,
            Point::new(origin.x, origin.y - 90.0),
            RawInputModifiers::NONE,
        );
        pointer.dispose();
        frame();
        f.closed();
        assert_eq!(f.calls.get(), 0);
        f.stroke("AppBarAction-add", 3.0, -2.0);
        assert_eq!(f.calls.get(), 1);
        f.closed();
    });
}

#[test]
fn overlapping_contacts_cancel_reveal_including_a_contact_outside_the_bar() {
    run(|| {
        let f = Fixture::new(ApplicationBarMode::Default, 1.0);
        for outside in [false, true] {
            let origin = f.center("AppBarAction-add");
            let first = f.window.touch_begin(origin, RawInputModifiers::NONE);
            f.window.touch_move(
                &*first,
                Point::new(origin.x, origin.y - 16.0),
                RawInputModifiers::NONE,
            );
            let next = if outside {
                Point::new(35.0, 35.0)
            } else {
                Point::new(origin.x + 20.0, origin.y)
            };
            let second = f.window.touch_begin(next, RawInputModifiers::NONE);
            f.window.touch_move(
                &*first,
                Point::new(origin.x, origin.y - 110.0),
                RawInputModifiers::NONE,
            );
            f.window.touch_end(
                &*first,
                Point::new(origin.x, origin.y - 110.0),
                RawInputModifiers::NONE,
            );
            f.window.touch_end(&*second, next, RawInputModifiers::NONE);
            frame();
            f.closed();
            assert_eq!(f.calls.get(), 0);
        }
        f.tap("AppBarAction-add");
        assert_eq!(f.calls.get(), 1);
        f.stroke("AppBarMore", 0.0, -90.0);
        assert!(f.expanded.get_untracked());
    });
}

#[test]
fn context_visibility_enabled_geometry_and_route_changes_retire_pending_input() {
    run(|| {
        let f = Fixture::new(ApplicationBarMode::Default, 0.0);
        for transition in 0..6 {
            let origin = f.center("AppBarAction-add");
            let pointer = f.window.touch_begin(origin, RawInputModifiers::NONE);
            // The explicit privacy hook also retires a still-native button
            // press before the gesture has acquired capture.
            if transition != 0 {
                f.window.touch_move(
                    &*pointer,
                    Point::new(origin.x, origin.y - 16.0),
                    RawInputModifiers::NONE,
                );
            }
            match transition {
                0 => cancel_application_bar_gestures(),
                1 => {
                    f.enabled.set(false);
                    frame();
                    f.enabled.set(true);
                }
                2 => {
                    f.visible.set(false);
                    frame();
                    f.visible.set(true);
                }
                3 => {
                    f.placement.set(crate::ApplicationBarPlacement::Right);
                    frame();
                    f.placement.set(crate::ApplicationBarPlacement::Bottom);
                }
                4 => {
                    f.window.set_width(420.0);
                    frame();
                    f.window.set_width(400.0);
                }
                _ => f.visit.set(f.visit.get_untracked() + 1),
            }
            frame();
            f.window.touch_move(
                &*pointer,
                Point::new(origin.x, origin.y - 100.0),
                RawInputModifiers::NONE,
            );
            f.window.touch_end(
                &*pointer,
                Point::new(origin.x, origin.y - 100.0),
                RawInputModifiers::NONE,
            );
            frame();
            f.closed();
            assert_eq!(
                f.calls.get(),
                0,
                "retired input cannot reopen a replacement page"
            );
        }
        f.tap("AppBarAction-add");
        assert_eq!(f.calls.get(), 1);
    });
}

#[test]
fn expanded_text_menus_scroll_natively_and_keep_case_enabled_state_and_identity() {
    run(|| {
        let f = Fixture::new(ApplicationBarMode::Default, 1.0);
        f.stroke("AppBarMore", 0.0, -90.0);
        let command = f.named::<Button>("MenuItem0");
        assert_eq!(
            AutomationProperties::get_name(&command).as_deref(),
            Some("save a copy")
        );
        assert!(!f.named::<Button>("MenuItem1").is_effectively_enabled());
        f.tap("MenuItem1");
        assert_eq!(f.calls.get(), 0);
        assert!(f.expanded.get_untracked());
        assert!(
            f.root
                .get_visual_descendants()
                .filter_map(|part| part.cast::<TextBlock>())
                .any(|text| text.text().as_deref() == Some("Keep THIS Case")),
            "compatibility elements retain their content"
        );
        f.label.set("ÉDITER İMAGE".into());
        frame();
        assert!(command.ptr_eq(&f.named::<Button>("MenuItem0")));
        assert_eq!(
            AutomationProperties::get_name(&command).as_deref(),
            Some("éditer i\u{307}mage")
        );
        let menu = f.named::<ScrollViewer>("AppBarMenuScroll");
        assert!(menu.extent().height > menu.viewport().height);
        f.stroke("AppBarMenuScroll", 0.0, -130.0);
        assert!(
            menu.offset().y > 0.0,
            "expanded menu input remains a native scrolling gesture"
        );
        assert!(f.expanded.get_untracked());
        assert_eq!(f.calls.get(), 0);
        command.bring_into_view();
        frame();
        assert!(command.focus());
        f.window.key_press(
            Key::Space,
            RawInputModifiers::NONE,
            PhysicalKey::Space,
            None,
        );
        f.window.key_release(
            Key::Space,
            RawInputModifiers::NONE,
            PhysicalKey::Space,
            None,
        );
        frame();
        assert_eq!(f.calls.get(), 1);
        f.closed();
    });
}

use super::*;
use ferroui_base::animation::{IClock, PlayState, SignedDuration};
use ferroui_base::input::{RawInputModifiers, SwipeGestureEndedEventArgs, SwipeGestureEventArgs};
use ferroui_base::interactivity::RoutingStrategies;
use ferroui_base::layout::{HorizontalAlignment as H, VerticalAlignment as V};
use ferroui_base::reactive::{IDisposable, IObservable, IObserver, LightweightSubject};
use ferroui_base::threading::{CancellationToken, Dispatcher};
use ferroui_base::{ObjectType, Point, Vector};
use ferroui_controls::{Application, Button, Carousel, Pivot, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroTestAssembly, HeadlessUnitTestSession, HeadlessWindowExtensions,
};
use ferroui_view::prelude::*;
use phone_controls::{PanoramaPage, PivotPage, panorama_pages, pivot_pages};
use phone_domain::{AppId, PhoneData};
use phone_host::{DisplayOrientation, HostEnvironment, HostPlatform};
use phone_sdk::{AppRegistration, AppRegistry, PageOrientations};

#[derive(Default)]
struct Actions {
    clicks: Cell<usize>,
}

fn pane(ui: &Rc<Session>, index: usize) -> Element {
    let actions = ui.state::<Actions>();
    rsx! {Grid {background:"Transparent",
        Button {name:format!("DisplayGestureButton{index}"),content:"open",width:180.0,height:64.0,
            horizontal_alignment:H::Center,vertical_alignment:V::Center,
            on_click:move |_|actions.clicks.set(actions.clicks.get()+1)}
    }}
}

fn pivot(_: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    phone_sdk::common::content_page(
        pivot_pages(
            "DisplayGesturePivot",
            ui.pivot,
            vec![
                PivotPage::new("all", pane(&ui, 0)),
                PivotPage::new("recent", pane(&ui, 1)),
            ],
        ),
        Element::Empty,
    )
}

fn panorama(_: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    phone_sdk::common::panorama_page(
        panorama_pages(
            "DisplayGesturePanorama",
            "people",
            ui.pivot,
            vec![
                PanoramaPage::new("all", pane(&ui, 0)),
                PanoramaPage::new("recent", pane(&ui, 1)),
            ],
        )
        .into(),
        Element::Empty,
    )
}

struct Clock {
    ticks: LightweightSubject<SignedDuration>,
    seconds: Cell<f64>,
    play: Cell<PlayState>,
}
impl Clock {
    fn new() -> Rc<Self> {
        Rc::new(Self {
            ticks: LightweightSubject::new(),
            seconds: Cell::new(0.0),
            play: Cell::new(PlayState::Run),
        })
    }
    fn advance(&self, frames: usize) {
        for _ in 0..frames {
            self.seconds.set(self.seconds.get() + 0.02);
            self.ticks
                .on_next(SignedDuration::from_seconds(self.seconds.get()));
            frame();
        }
    }
}
impl IObservable<SignedDuration> for Clock {
    fn subscribe(&self, observer: Rc<dyn IObserver<SignedDuration>>) -> Rc<dyn IDisposable> {
        self.ticks.subscribe(observer)
    }
}
impl IClock for Clock {
    fn play_state(&self) -> PlayState {
        self.play.get()
    }
    fn set_play_state(&self, value: PlayState) {
        self.play.set(value);
    }
}

fn frame() {
    Dispatcher::ui_thread().run_jobs(None);
    FerroHeadlessPlatform::force_render_timer_tick(1);
    Dispatcher::ui_thread().run_jobs(None);
}

fn run(test: impl FnOnce() + Send + 'static) {
    static ASSEMBLY: FerroTestAssembly = FerroTestAssembly {
        name: "phone-system.display-gestures",
        test_application: None,
        test_isolation: None,
    };
    HeadlessUnitTestSession::get_or_start_for_assembly(Some(&ASSEMBLY))
        .dispatch(
            move || {
                phone_controls::install_theme(&Application::current().unwrap());
                test();
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(30))
        .expect("native display transaction completes");
}

fn named<T: ObjectType>(root: &Control, name: &str) -> Ref<T> {
    root.get_visual_descendants()
        .find(|part| part.has_name(name))
        .and_then(|part| part.cast::<T>())
        .unwrap_or_else(|| panic!("missing {name}"))
}

struct Fixture {
    vm: Rc<PhoneViewModel>,
    ui: Rc<Session>,
    root: Ref<Control>,
    window: Ref<Window>,
    clock: Rc<Clock>,
    controller: Rc<Controller>,
    pointer: Rc<RefCell<Option<Rc<dyn IPointer>>>>,
}
impl Fixture {
    fn new(is_panorama: bool) -> Self {
        let mut data = PhoneData::default();
        data.settings.lock_timeout = 0;
        data.settings.reduced_motion = false;
        data.settings.live_tiles = false;
        data.alarms.clear();
        data.events.clear();
        let vm = PhoneViewModel::new(data, Rc::new(|_| {}));
        vm.set_viewport(800.0, 400.0);
        vm.set_environment(HostEnvironment {
            platform: HostPlatform::Browser,
            display_orientation: Some(DisplayOrientation::LandscapeRight),
            display_is_handheld: Some(true),
            ..Default::default()
        });
        vm.navigate(Route::App(AppId::Office));
        let registration = if is_panorama {
            // Panoramas retain a portrait coordinate space even when the
            // physical device flips between its two landscape steering edges.
            AppRegistration::builtin(AppId::Office, panorama)
        } else {
            AppRegistration::builtin(AppId::Office, pivot)
                .with_supported_orientations(PageOrientations::PortraitOrLandscape)
        };
        let root = crate::create_view(
            vm.clone(),
            Rc::new(AppRegistry::new(vec![registration]).unwrap()),
        );
        let window = Window::new();
        let clock = Clock::new();
        window.set_clock(Some(clock.clone()));
        window.set_width(800.0);
        window.set_height(400.0);
        window.set_content(Some(Control::boxed(root.clone())));
        window.show();
        clock.advance(5);
        let ui = crate::SESSION.with(|slot| slot.borrow().upgrade().unwrap());
        let controller = crate::gestures::ACTIVE.with(|slot| slot.borrow().upgrade().unwrap());
        let pointer = Rc::new(RefCell::new(None));
        let observed = pointer.clone();
        controller.root.upgrade().unwrap().add_handler_with(
            InputElement::pointer_pressed_event(),
            move |_, event| *observed.borrow_mut() = Some(event.pointer().clone()),
            RoutingStrategies::TUNNEL,
            true,
        );
        Self {
            vm,
            ui,
            root,
            window,
            clock,
            controller,
            pointer,
        }
    }

    fn orientation(&self, orientation: DisplayOrientation) {
        let mut environment = self.vm.environment();
        environment.display_orientation = Some(orientation);
        self.vm.set_environment(environment);
        frame();
    }

    fn button(&self) -> Ref<Button> {
        named(&self.root, "DisplayGestureButton0")
    }

    fn point(&self, button: &Button, dx: f64) -> Point {
        button
            .translate_point(
                Point::new(
                    button.bounds().width / 2.0 + dx,
                    button.bounds().height / 2.0,
                ),
                &self.window,
            )
            .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        crate::host_closing(&self.vm);
        self.window.close();
        self.window.set_content(None);
        frame();
    }
}

#[test]
fn retained_native_pivot_and_panorama_abort_held_input_across_same_size_rotation() {
    run(|| {
        for is_panorama in [false, true] {
            let fixture = Fixture::new(is_panorama);
            let button = fixture.button();
            let owner = if is_panorama {
                named::<Carousel>(&fixture.root, "DisplayGesturePanorama").upcast::<Control>()
            } else {
                named::<Pivot>(&fixture.root, "DisplayGesturePivot").upcast::<Control>()
            };
            let size = owner.bounds().size();
            let touch = fixture
                .window
                .touch_begin(fixture.point(&button, 0.0), RawInputModifiers::NONE);
            for step in 1..=6 {
                fixture.window.touch_move(
                    &*touch,
                    fixture.point(&button, -20.0 * step as f64),
                    RawInputModifiers::NONE,
                );
                frame();
            }
            let pointer = fixture.pointer.borrow().clone().unwrap();
            let native = pointer.as_any().downcast_ref::<Pointer>().unwrap();
            assert!(
                native.captured_gesture_recognizer().is_some(),
                "native control owns the held swipe"
            );
            assert!(fixture.controller.contacts.borrow().is_empty());
            fixture.orientation(DisplayOrientation::LandscapeLeft);
            assert_eq!(
                owner.bounds().size(),
                size,
                "edge changes need cancellation without a size change"
            );
            assert!(
                Ref::ptr_eq(&button, &fixture.button()),
                "rotation retains native children"
            );
            assert!(native.captured_gesture_recognizer().is_none());
            assert_eq!(
                pointer.captured(),
                Some(
                    fixture
                        .controller
                        .root
                        .upgrade()
                        .unwrap()
                        .upcast::<InputElement>()
                )
            );
            fixture.window.touch_end(
                &*touch,
                fixture.point(&button, 0.0),
                RawInputModifiers::NONE,
            );
            fixture.clock.advance(40);
            assert_eq!(
                fixture.ui.pivot.get_untracked(),
                0,
                "a stale release cannot select another page"
            );
            assert_eq!(
                fixture.ui.state::<Actions>().clicks.get(),
                0,
                "a stale release cannot click native content"
            );
            assert!(pointer.captured().is_none());

            // A stationary native button press also loses ownership across
            // rotation, while a fresh press immediately afterward still works.
            let touch = fixture
                .window
                .touch_begin(fixture.point(&button, 0.0), RawInputModifiers::NONE);
            fixture.orientation(DisplayOrientation::LandscapeRight);
            fixture.window.touch_end(
                &*touch,
                fixture.point(&button, 0.0),
                RawInputModifiers::NONE,
            );
            frame();
            assert_eq!(fixture.ui.state::<Actions>().clicks.get(), 0);
            let touch = fixture
                .window
                .touch_begin(fixture.point(&button, 0.0), RawInputModifiers::NONE);
            fixture.window.touch_end(
                &*touch,
                fixture.point(&button, 0.0),
                RawInputModifiers::NONE,
            );
            frame();
            assert_eq!(
                fixture.ui.state::<Actions>().clicks.get(),
                1,
                "new native input is rearmed"
            );
        }
    });
}

#[test]
fn display_change_cancels_a_released_carousel_completion_without_replacing_caller_values() {
    run(|| {
        let fixture = Fixture::new(true);
        let carousel = named::<Carousel>(&fixture.root, "DisplayGesturePanorama");
        let panel = carousel.items_panel_root().unwrap();
        let transition = carousel.page_transition().unwrap();
        panel.raise_event(&SwipeGestureEventArgs::new(
            99,
            Vector::new(220.0, 0.0),
            Vector::default(),
        ));
        panel.raise_event(&SwipeGestureEndedEventArgs::new(99, Vector::default()));
        fixture.clock.advance(2);
        assert!(carousel.is_swiping(), "native completion is pending");
        fixture.orientation(DisplayOrientation::LandscapeLeft);
        fixture.clock.advance(40);
        assert!(!carousel.is_swiping());
        assert!(carousel.is_swipe_enabled());
        assert!(Rc::ptr_eq(
            &transition,
            &carousel.page_transition().unwrap()
        ));
        assert_eq!(
            fixture.ui.pivot.get_untracked(),
            0,
            "old completion cannot commit after rotation"
        );
        assert!(Ref::ptr_eq(&panel, &carousel.items_panel_root().unwrap()));

        panel.raise_event(&SwipeGestureEventArgs::new(
            100,
            Vector::new(220.0, 0.0),
            Vector::default(),
        ));
        panel.raise_event(&SwipeGestureEndedEventArgs::new(100, Vector::default()));
        fixture.clock.advance(40);
        assert_eq!(
            fixture.ui.pivot.get_untracked(),
            1,
            "native swiping remains available after cancellation"
        );
    });
}

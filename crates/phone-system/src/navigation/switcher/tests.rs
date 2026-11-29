use super::*;
use ferroui_base::input::{Key, PhysicalKey, RawInputModifiers};
use ferroui_base::threading::{CancellationToken, Dispatcher};
use ferroui_base::{ObjectType, Point, Ref, Vector3D};
use ferroui_controls::{Application, Button, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroTestAssembly, HeadlessUnitTestSession, HeadlessWindowExtensions,
};
use phone_domain::{AppId, PhoneData};
use phone_host::{HostEnvironment, HostPlatform};
use phone_sdk::{AppLifecycle, AppRegistration, AppRegistry};
use std::time::Duration;

#[derive(Default)]
struct Closings(RefCell<Vec<String>>);

fn frame() {
    Dispatcher::ui_thread().run_jobs(None);
    FerroHeadlessPlatform::force_render_timer_tick(1);
    Dispatcher::ui_thread().run_jobs(None);
}

fn run(test: impl FnOnce() + Send + 'static) {
    static ASSEMBLY: FerroTestAssembly = FerroTestAssembly {
        name: "phone-system.switcher",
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
        .expect("native switcher scenario completes");
}

fn named<T: ObjectType>(root: &Control, name: &str) -> Ref<T> {
    root.get_visual_descendants()
        .find(|part| part.has_name(name))
        .and_then(|part| part.cast::<T>())
        .unwrap_or_else(|| panic!("missing native switcher control {name}"))
}

struct Fixture {
    vm: Rc<PhoneViewModel>,
    ui: Rc<Session>,
    root: Ref<Control>,
    window: Ref<Window>,
}
impl Fixture {
    fn new() -> Self {
        let mut data = PhoneData::default();
        data.settings.lock_timeout = 0;
        data.settings.reduced_motion = true;
        data.settings.live_tiles = false;
        data.alarms.clear();
        data.events.clear();
        let vm = PhoneViewModel::new(data, Rc::new(|_| {}));
        vm.set_viewport(400.0, 800.0);
        vm.set_environment(HostEnvironment {
            platform: HostPlatform::Browser,
            display_is_handheld: Some(true),
            ..Default::default()
        });
        vm.navigate(Route::App(AppId::Calculator));
        vm.navigate(Route::App(AppId::Settings));
        let registry = Rc::new(
            AppRegistry::new(
                [AppId::Calculator, AppId::Settings]
                    .into_iter()
                    .map(|app| {
                        AppRegistration::builtin(app, |_, _| Element::Empty).with_lifecycle(
                            |context, event| {
                                if event == AppLifecycle::Closing {
                                    context
                                        .session
                                        .state::<Closings>()
                                        .0
                                        .borrow_mut()
                                        .push(context.id.into());
                                }
                            },
                        )
                    })
                    .collect(),
            )
            .unwrap(),
        );
        let root = crate::create_view(vm.clone(), registry);
        let window = Window::new();
        window.set_width(400.0);
        window.set_height(800.0);
        window.set_content(Some(Control::boxed(root.clone())));
        window.show();
        frame();
        let ui = crate::SESSION.with(|slot| slot.borrow().upgrade().unwrap());
        ui.switcher_open.set(true);
        frame();
        frame();
        Self {
            vm,
            ui,
            root,
            window,
        }
    }
    fn center(&self, name: &str) -> Point {
        let control = named::<Control>(&self.root, name);
        control
            .translate_point(
                Point::new(control.bounds().width / 2.0, control.bounds().height / 2.0),
                &self.window,
            )
            .unwrap()
    }
    fn card(&self) -> Ref<Control> {
        named(&self.root, "AppCard-phone.settings")
    }
    fn swipe(&self, dx: f64, dy: f64) {
        self.swipe_card("AppResume-phone.settings", dx, dy);
    }
    fn swipe_card(&self, name: &str, dx: f64, dy: f64) {
        let start = self.center(name);
        let pointer = self.window.touch_begin(start, RawInputModifiers::NONE);
        self.window.touch_move(
            &*pointer,
            Point::new(start.x + dx * 0.5, start.y + dy * 0.5),
            RawInputModifiers::NONE,
        );
        self.window.touch_move(
            &*pointer,
            Point::new(start.x + dx, start.y + dy),
            RawInputModifiers::NONE,
        );
        self.window.touch_end(
            &*pointer,
            Point::new(start.x + dx, start.y + dy),
            RawInputModifiers::NONE,
        );
        frame();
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
fn centered_recents_put_caption_below_preview_and_keep_start_noncloseable() {
    run(|| {
        let f = Fixture::new();
        let screen = named::<Control>(&f.root, "AppSwitcherScroll");
        let card = f.card();
        let card_center = card
            .translate_point(Point::new(card.bounds().width / 2.0, 0.0), &screen)
            .unwrap();
        assert!(
            (card_center.x - screen.bounds().width / 2.0).abs() < 1.0,
            "latest app must begin centered: {:?}",
            card_center
        );
        let resume = named::<Control>(&f.root, "AppResume-phone.settings");
        let caption = named::<Control>(&f.root, "AppCaption-phone.settings");
        assert!(
            caption.translate_point(Point::default(), &card).unwrap().y >= resume.bounds().bottom()
        );
        assert_eq!(
            f.root
                .get_visual_descendants()
                .filter(|v| v.has_name("AppCard-Start"))
                .count(),
            1
        );
        assert!(!f
            .root
            .get_visual_descendants()
            .any(|v| v.has_name("AppClose-Start")));
    });
}

#[test]
fn vertical_strokes_on_start_neither_close_nor_activate_the_card() {
    run(|| {
        let f = Fixture::new();
        f.ui.switcher_open.set(false);
        f.vm.home();
        frame();
        f.ui.switcher_open.set(true);
        frame();
        for dy in [100.0, -100.0] {
            f.swipe_card("AppResume-Start", 0.0, dy);
            assert!(f.ui.switcher_open.get_untracked());
            assert_eq!(f.vm.route(), Route::Start);
            assert_eq!(f.vm.recent_apps().len(), 2);
            assert_eq!(
                named::<Control>(&f.root, "AppCard-Start").translation(),
                Vector3D::default()
            );
        }
        assert!(f.ui.state::<Closings>().0.borrow().is_empty());
    });
}

#[test]
fn downward_card_release_closes_exactly_one_app_and_keeps_switcher_open() {
    run(|| {
        let f = Fixture::new();
        f.swipe(0.0, 100.0);
        assert!(!f.vm.recent_apps().contains(&AppId::Settings));
        assert!(f.vm.recent_apps().contains(&AppId::Calculator));
        assert_eq!(f.vm.route(), Route::Start);
        assert!(f.ui.switcher_open.get_untracked());
        assert_eq!(&*f.ui.state::<Closings>().0.borrow(), &["phone.settings"]);
        assert!(!f
            .root
            .get_visual_descendants()
            .any(|v| v.has_name("AppCard-phone.settings")));
        let start = named::<Button>(&f.root, "AppResume-Start");
        assert!(start.focus());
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
        assert!(!f.ui.switcher_open.get_untracked());
        assert_eq!(f.vm.route(), Route::Start);
        assert!(f.vm.recent_apps().contains(&AppId::Calculator));
    });
}

#[test]
fn canceled_short_upward_and_horizontal_drags_do_not_close_or_resume_cards() {
    run(|| {
        let f = Fixture::new();
        f.swipe(0.0, -100.0);
        assert_eq!(f.vm.route(), Route::App(AppId::Settings));
        f.swipe(0.0, 16.0);
        assert_eq!(f.card().translation(), Vector3D::default());
        let start = f.center("AppResume-phone.settings");
        let pointer = f.window.touch_begin(start, RawInputModifiers::NONE);
        f.window.touch_move(
            &*pointer,
            Point::new(start.x, start.y + 80.0),
            RawInputModifiers::NONE,
        );
        assert!(
            f.card().translation().y >= 79.0,
            "held card follows downward touch"
        );
        pointer.dispose();
        frame();
        assert_eq!(f.card().translation(), Vector3D::default());
        let scroll = named::<ScrollViewer>(&f.root, "AppSwitcherScroll");
        let offset = scroll.offset().x;
        // MandatorySingle settles to the nearest card after native touch
        // slop. Cross half of the 230-unit card pitch before release.
        f.swipe(160.0, 4.0);
        assert!(
            scroll.offset().x < offset,
            "horizontal movement belongs to the native recents scroller: {} -> {}",
            offset,
            scroll.offset().x
        );
        assert!(f.ui.state::<Closings>().0.borrow().is_empty());
        assert_eq!(f.vm.recent_apps().len(), 2);
        assert_eq!(f.vm.route(), Route::App(AppId::Settings));
        assert!(f.ui.switcher_open.get_untracked());
    });
}

#[test]
fn a_second_contact_cancels_held_card_dismissal() {
    run(|| {
        let f = Fixture::new();
        let start = f.center("AppResume-phone.settings");
        let first = f.window.touch_begin(start, RawInputModifiers::NONE);
        f.window.touch_move(
            &*first,
            Point::new(start.x, start.y + 70.0),
            RawInputModifiers::NONE,
        );
        let second = f
            .window
            .touch_begin(Point::new(start.x + 20.0, start.y), RawInputModifiers::NONE);
        f.window.touch_end(
            &*first,
            Point::new(start.x, start.y + 120.0),
            RawInputModifiers::NONE,
        );
        f.window.touch_end(
            &*second,
            Point::new(start.x + 20.0, start.y + 120.0),
            RawInputModifiers::NONE,
        );
        frame();
        assert_eq!(f.card().translation(), Vector3D::default());
        assert_eq!(f.vm.recent_apps().len(), 2);
        assert!(f.ui.state::<Closings>().0.borrow().is_empty());
    });
}

#[test]
fn closing_a_background_card_preserves_the_foreground_route_and_app_state() {
    run(|| {
        let f = Fixture::new();
        f.ui.selected.set(Some(7));
        f.ui.pivot.set(1);
        let close = named::<Button>(&f.root, "AppClose-phone.calculator");
        assert!(close.focus());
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
        assert_eq!(f.vm.route(), Route::App(AppId::Settings));
        assert_eq!(f.ui.selected.get_untracked(), Some(7));
        assert_eq!(f.ui.pivot.get_untracked(), 1);
        assert!(f.vm.recent_apps().contains(&AppId::Settings));
        assert!(!f.vm.recent_apps().contains(&AppId::Calculator));
        assert_eq!(&*f.ui.state::<Closings>().0.borrow(), &["phone.calculator"]);
        assert!(f.ui.switcher_open.get_untracked());
    });
}

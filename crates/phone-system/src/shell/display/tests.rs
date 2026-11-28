use super::*;
use ferroui_base::input::{Key, PhysicalKey, RawInputModifiers};
use ferroui_base::threading::{CancellationToken, Dispatcher};
use ferroui_base::{ObjectType, Point, Ref};
use ferroui_controls::{AppBuilder, Border, Button, Carousel, TextBox, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroHeadlessPlatformExtensions, FerroHeadlessPlatformOptions,
    HeadlessUnitTestSession, HeadlessWindowExtensions,
};
use phone_controls::{action, app_bar, minimized_app_bar, panorama_pages, Icon, PanoramaPage};
use phone_domain::{AppId, PhoneData};
use phone_host::{DisplayOrientation, HostEnvironment, HostPlatform};
use phone_sdk::{AppRegistration, AppRegistry, PageOrientations};
use std::time::Duration;

struct EditorState {
    value: Signal<String>,
    saves: Signal<u32>,
}
impl Default for EditorState {
    fn default() -> Self {
        Self {
            value: signal("retained draft".into()),
            saves: signal(0),
        }
    }
}

fn editor(_: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    let state = ui.state::<EditorState>();
    let save = state.clone();
    phone_sdk::common::page(
        "editor",
        rsx! {Grid {
            TextBox {name:"OrientationEditor",text:state.value.two_way(),margin:12.0,
                horizontal_alignment:H::Stretch,vertical_alignment:V::Top}
            TextBlock {name:"SaveCount",text:state.saves.get().to_string(),vertical_alignment:V::Bottom}
        }},
        app_bar(
            vec![action(Icon::Save, "save", move || {
                save.saves.update(|count| *count += 1)
            })],
            ui.menu.get(),
            vec![],
        ),
    )
}

fn panorama(_: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    phone_sdk::common::panorama_page(
        panorama_pages(
            "OrientationPanorama",
            "people",
            ui.pivot,
            vec![
                PanoramaPage::new("all", rsx! {TextBlock {text:"all contacts"}}),
                PanoramaPage::new("favorites", rsx! {TextBlock {text:"favorites"}}),
            ],
        )
        .into(),
        minimized_app_bar(
            vec![action(Icon::Plus, "add", || {})],
            ui.menu.get(),
            vec![],
        ),
    )
}

fn frame() {
    Dispatcher::ui_thread().run_jobs(None);
    FerroHeadlessPlatform::force_render_timer_tick(1);
    Dispatcher::ui_thread().run_jobs(None);
}

fn named<T: ObjectType>(root: &Control, name: &str) -> Ref<T> {
    root.get_visual_descendants()
        .find(|control| control.has_name(name))
        .and_then(|control| control.cast::<T>())
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn center(control: &Control, root: &Control) -> Point {
    control
        .translate_point(
            Point::new(control.bounds().width / 2.0, control.bounds().height / 2.0),
            root,
        )
        .expect("mounted control shares the shell visual root")
}

fn activate(window: &Window, button: &Button) {
    assert!(button.focus());
    window.key_press(
        Key::Space,
        RawInputModifiers::NONE,
        PhysicalKey::Space,
        None,
    );
    window.key_release(
        Key::Space,
        RawInputModifiers::NONE,
        PhysicalKey::Space,
        None,
    );
    frame();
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
        vm.set_viewport(800.0, 400.0);
        vm.set_environment(HostEnvironment {
            platform: HostPlatform::Browser,
            display_orientation: Some(DisplayOrientation::LandscapeRight),
            display_is_handheld: Some(true),
            ..Default::default()
        });
        vm.navigate(Route::App(AppId::Office));
        let registry = Rc::new(
            AppRegistry::new(vec![
                AppRegistration::builtin(AppId::Office, editor)
                    .with_supported_orientations(PageOrientations::PortraitOrLandscape),
                AppRegistration::builtin(AppId::People, panorama),
            ])
            .unwrap(),
        );
        let root = crate::create_view(vm.clone(), registry);
        let window = Window::new();
        window.set_width(800.0);
        window.set_height(400.0);
        window.set_content(Some(Control::boxed(root.clone())));
        window.show();
        frame();
        let ui = crate::SESSION.with(|slot| slot.borrow().upgrade().unwrap());
        Self {
            vm,
            ui,
            root,
            window,
        }
    }

    fn orientation(&self, orientation: DisplayOrientation) {
        let mut environment = self.vm.environment();
        environment.display_orientation = Some(orientation);
        self.vm.set_environment(environment);
        frame();
    }

    fn close(self) {
        crate::host_closing(&self.vm);
        self.window.close();
        self.window.set_content(None);
        frame();
    }
}

#[test]
fn landscape_shell_keeps_editor_commands_and_menu_state_across_both_steering_edges() {
    let session = HeadlessUnitTestSession::start_new(|| {
        AppBuilder::configure::<Application>().use_headless(FerroHeadlessPlatformOptions::default())
    });
    session
        .dispatch(
            || {
                phone_controls::install_theme(&Application::current().unwrap());
                let fixture = Fixture::new();
                let editor = named::<TextBox>(&fixture.root, "OrientationEditor");
                let save = named::<Button>(&fixture.root, "AppBarAction-save");
                let more = named::<Button>(&fixture.root, "AppBarMore");
                let page = named::<Border>(&fixture.root, "PhonePage");
                assert_eq!((page.bounds().width, page.bounds().height), (746.0, 374.0));
                assert_eq!(
                    named::<Border>(&fixture.root, "PhoneApplicationBar")
                        .bounds()
                        .width,
                    60.0
                );
                let right = center(
                    &named::<Grid>(&fixture.root, "PhoneNavigationBar"),
                    &fixture.root,
                );
                assert!((right.x - 773.0).abs() < 0.5);
                activate(&fixture.window, &more);
                assert!(fixture.ui.menu.get());
                fixture.orientation(DisplayOrientation::LandscapeLeft);
                assert!(
                    fixture.ui.menu.get(),
                    "rotation retains the expanded menu transaction"
                );
                assert!(Ref::ptr_eq(
                    &editor,
                    &named::<TextBox>(&fixture.root, "OrientationEditor")
                ));
                assert!(Ref::ptr_eq(
                    &save,
                    &named::<Button>(&fixture.root, "AppBarAction-save")
                ));
                assert!(Ref::ptr_eq(
                    &more,
                    &named::<Button>(&fixture.root, "AppBarMore")
                ));
                assert_eq!(editor.text().as_deref(), Some("retained draft"));
                assert_eq!(
                    fixture.ui.state::<EditorState>().saves.get(),
                    0,
                    "rotation never invokes an action"
                );
                let left = center(
                    &named::<Grid>(&fixture.root, "PhoneNavigationBar"),
                    &fixture.root,
                );
                assert!((left.x - 27.0).abs() < 0.5);
                activate(&fixture.window, &save);
                assert!(!fixture.ui.menu.get());
                assert_eq!(fixture.ui.state::<EditorState>().saves.get(), 1);
                fixture.orientation(DisplayOrientation::LandscapeRight);
                assert!(Ref::ptr_eq(
                    &editor,
                    &named::<TextBox>(&fixture.root, "OrientationEditor")
                ));
                assert_eq!(
                    named::<Border>(&fixture.root, "PhoneApplicationBar")
                        .bounds()
                        .width,
                    60.0
                );
                fixture.close();
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(40))
        .expect("landscape shell retention regression completes");
    session.dispose();
}

#[test]
fn panorama_and_start_keep_portrait_coordinates_with_transformed_native_hit_testing() {
    let session = HeadlessUnitTestSession::start_new(|| {
        AppBuilder::configure::<Application>().use_headless(FerroHeadlessPlatformOptions::default())
    });
    session
        .dispatch(
            || {
                phone_controls::install_theme(&Application::current().unwrap());
                let fixture = Fixture::new();
                fixture.vm.navigate(Route::App(AppId::People));
                frame();
                let screen = named::<Grid>(&fixture.root, "PhoneScreen");
                assert_eq!(
                    (screen.bounds().width, screen.bounds().height),
                    (400.0, 800.0)
                );
                let panorama = named::<Carousel>(&fixture.root, "OrientationPanorama");
                assert_eq!(panorama.selected_index(), 0);
                let bar = named::<Border>(&fixture.root, "PhoneApplicationBar");
                assert_eq!(
                    bar.bounds().height,
                    phone_controls::APP_BAR_MINIMIZED_HEIGHT
                );
                let more = named::<Button>(&fixture.root, "AppBarMore");
                let target = center(&more, &fixture.window);
                assert!(target.x >= 0.0 && target.x < 800.0 && target.y >= 0.0 && target.y < 400.0);
                fixture.window.mouse_down(
                    target,
                    ferroui_base::input::MouseButton::Left,
                    RawInputModifiers::NONE,
                );
                fixture.window.mouse_up(
                    target,
                    ferroui_base::input::MouseButton::Left,
                    RawInputModifiers::NONE,
                );
                frame();
                assert!(
                    fixture.ui.menu.get(),
                    "native pointer hit testing follows the rotated portrait tree"
                );
                fixture.orientation(DisplayOrientation::LandscapeLeft);
                assert!(Ref::ptr_eq(
                    &panorama,
                    &named::<Carousel>(&fixture.root, "OrientationPanorama")
                ));
                assert!(fixture.ui.menu.get());
                assert_eq!(fixture.ui.pivot.get(), 0);
                let home = named::<Button>(&fixture.root, "HardwareStart");
                let target = center(&home, &fixture.window);
                fixture.window.mouse_down(
                    target,
                    ferroui_base::input::MouseButton::Left,
                    RawInputModifiers::NONE,
                );
                fixture.window.mouse_up(
                    target,
                    ferroui_base::input::MouseButton::Left,
                    RawInputModifiers::NONE,
                );
                frame();
                assert_eq!(fixture.vm.route(), Route::Start);
                let screen = named::<Grid>(&fixture.root, "PhoneScreen");
                assert_eq!(
                    (screen.bounds().width, screen.bounds().height),
                    (400.0, 800.0)
                );
                assert_eq!(
                    phone_controls::application_bar_placement(),
                    phone_controls::ApplicationBarPlacement::Bottom
                );
                fixture.close();
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(40))
        .expect("portrait shell orientation and input regression completes");
    session.dispose();
}

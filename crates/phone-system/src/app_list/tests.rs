use super::*;
use crate::session::SystemSessionExt;
use ferroui_base::interactivity::RoutedEventArgs;
use ferroui_base::threading::{CancellationToken, Dispatcher};
use ferroui_base::{ObjectType, Point, Ref, Vector};
use ferroui_controls::{AppBuilder, Application, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroHeadlessPlatformExtensions, FerroHeadlessPlatformOptions,
    HeadlessUnitTestSession,
};
use phone_domain::{AppId, PhoneData, Route};
use phone_host::platform::{DeviceApplication, HostFeature, PlatformState};
use phone_sdk::{AppRegistration, AppRegistry};
use std::time::Duration;

fn frame() {
    for _ in 0..4 {
        Dispatcher::ui_thread().run_jobs(None);
        FerroHeadlessPlatform::force_render_timer_tick(1);
        Dispatcher::ui_thread().run_jobs(None);
    }
}

struct Mounted {
    vm: Rc<PhoneViewModel>,
    ui: Rc<Session>,
    root: Ref<Control>,
    window: Ref<Window>,
    native: bool,
}

impl Mounted {
    fn new(native: bool) -> Self {
        let mut data = PhoneData::default();
        data.settings.lock_timeout = 0;
        data.settings.reduced_motion = true;
        data.settings.live_tiles = false;
        let vm = PhoneViewModel::new(data, Rc::new(|_| {}));
        vm.set_viewport(320.0, 740.0);
        vm.navigate(Route::Apps);
        if native {
            vm.set_platform_state(PlatformState {
                features: vec![HostFeature::InstalledApps],
                ..Default::default()
            })
            .unwrap();
            vm.set_device_applications(
                (0..1000)
                    .map(|id| DeviceApplication {
                        id: format!("tests.native.{id}"),
                        title: format!("Native app {id:04}"),
                    })
                    .collect(),
            )
            .unwrap();
        }
        let registry = Rc::new(
            AppRegistry::new(
                AppId::ALL
                    .into_iter()
                    .map(|id| AppRegistration::builtin(id, |_, _| rsx! {Grid {}}))
                    .collect(),
            )
            .unwrap(),
        );
        let root = crate::create_view(vm.clone(), registry);
        let window = Window::new();
        window.set_width(320.0);
        window.set_height(740.0);
        window.set_content(Some(Control::boxed(root.clone())));
        window.show();
        frame();
        let ui = crate::SESSION.with(|slot| slot.borrow().upgrade().unwrap());
        Self {
            vm,
            ui,
            root,
            window,
            native,
        }
    }

    fn named<T: ObjectType>(&self, name: &str) -> Option<Ref<T>> {
        self.root
            .find_descendant_of_type_where::<Control>(false, |control| control.has_name(name))
            .and_then(|control| control.cast::<T>())
    }

    fn click(&self, name: &str) {
        let button = self
            .named::<Button>(name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert!(button.is_effectively_visible() && button.is_effectively_enabled());
        button.raise_event(&RoutedEventArgs::with_event(Button::click_event()));
        frame();
    }

    fn scroll(&self) -> Ref<ScrollViewer> {
        if self.native {
            self.named::<ListBox>("NativeAllAppsList")
                .unwrap()
                .scroll()
                .and_then(|scroll| scroll.cast::<ScrollViewer>())
                .unwrap()
        } else {
            self.named("AppsScroll").unwrap()
        }
    }

    fn native_anchor(&self) -> (i32, f64) {
        let list = self.named::<ListBox>("NativeAllAppsList").unwrap();
        let viewport = self.scroll().presenter().unwrap();
        list.get_realized_containers()
            .into_iter()
            .filter_map(|row| {
                let index = list.index_from_container(&row);
                let y = row.translate_point(Point::default(), &viewport)?.y;
                (index >= 0 && row.is_visible() && y + row.bounds().height > 0.01)
                    .then_some((index, y))
            })
            .min_by_key(|(index, _)| *index)
            .expect("the native catalog has a visible row anchor")
    }

    fn back(&self) {
        crate::back(&self.vm);
        frame();
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        crate::host_closing(&self.vm);
        self.window.close();
        self.window.set_content(None);
        frame();
    }
}

#[test]
fn app_list_search_has_native_focus_and_retains_catalog_position_in_both_hosts() {
    let session = HeadlessUnitTestSession::start_new(|| {
        AppBuilder::configure::<Application>().use_headless(FerroHeadlessPlatformOptions::default())
    });
    session
        .dispatch(
            || {
                phone_controls::install_theme(&Application::current().unwrap());
                for native in [false, true] {
                    let app = Mounted::new(native);
                    assert!(
                        app.named::<TextBox>("AppSearch").is_none(),
                        "browse is not an editor"
                    );
                    app.scroll().set_offset(Vector::new(0.0, 460.0));
                    frame();
                    let offset = app.scroll().offset().y;
                    assert!(offset > 300.0);
                    let anchor = native.then(|| app.native_anchor());
                    app.click("AppSearchOpen");
                    let editor = app.named::<TextBox>("AppSearch").unwrap();
                    assert!(
                        editor.is_focused(),
                        "search immediately owns native text focus"
                    );
                    assert!(
                        app.ui.shell_obscured(&Route::Apps),
                        "search blocks shell paging previews"
                    );
                    editor.set_text(Some("Phone".into()));
                    frame();
                    assert!(app.named::<Button>("App-phone").is_some());
                    assert!(app.named::<Button>("AppStickyGroup").is_none());
                    assert_eq!(app.scroll().offset().y, 0.0);
                    app.click("AppSearchClear");
                    assert!(search_active(&app.ui), "clear is not Back");
                    assert!(app.named::<TextBox>("AppSearch").is_some());
                    app.back();
                    assert_eq!(app.vm.route(), Route::Apps, "Back leaves only search");
                    assert!(!search_active(&app.ui));
                    assert!(app.named::<Button>("AppSearchOpen").unwrap().is_focused());
                    if let Some((index, y)) = anchor {
                        let restored = app.native_anchor();
                        assert_eq!(
                            restored.0, index,
                            "the same catalog row returns above the viewport"
                        );
                        assert!(
                            (restored.1 - y).abs() < 1.0,
                            "native catalog restores its measured row inset: before={y}, after={}",
                            restored.1
                        );
                        // Virtualized extent estimates can refine after remount. The
                        // visible row and inset, rather than absolute estimated offset,
                        // define the user's retained catalog position.
                        assert!(
                            app.named::<ListBox>("NativeAllAppsList")
                                .unwrap()
                                .get_realized_containers()
                                .len()
                                < 100,
                            "a thousand device apps remain virtualized"
                        );
                    } else {
                        assert!(
                            (app.scroll().offset().y - offset).abs() < 1.0,
                            "shared catalog offset survives search: before={offset}, after={}",
                            app.scroll().offset().y
                        );
                    }
                    app.back();
                    assert_eq!(app.vm.route(), Route::Start);
                }
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(30))
        .expect("mounted app search focus and scroll regression completes");
    session.dispose();
}

#[test]
fn app_search_overlay_back_order_route_reset_and_document_replacement_are_consistent() {
    let session = HeadlessUnitTestSession::start_new(|| {
        AppBuilder::configure::<Application>().use_headless(FerroHeadlessPlatformOptions::default())
    });
    session
        .dispatch(
            || {
                phone_controls::install_theme(&Application::current().unwrap());
                for native in [false, true] {
                    let app = Mounted::new(native);
                    app.click("AppSearchOpen");
                    app.named::<TextBox>("AppSearch")
                        .unwrap()
                        .set_text(Some("no matches in this catalog".into()));
                    frame();
                    assert!(app.named::<Button>("App-phone").is_none());
                    app.ui.confirm("transient app command", Rc::new(|| {}));
                    frame();
                    app.back();
                    assert!(search_active(&app.ui), "dialog Back preserves search");
                    app.back();
                    assert_eq!(app.vm.route(), Route::Apps);
                    assert!(!search_active(&app.ui));
                    app.click("AppSearchOpen");
                    app.vm.home();
                    frame();
                    app.vm.navigate(Route::Apps);
                    frame();
                    assert!(
                        !search_active(&app.ui),
                        "a new Apps visit begins in browse mode"
                    );
                    app.click("AppSearchOpen");
                    app.vm.replace_data(PhoneData::default()).unwrap();
                    frame();
                    assert!(
                        !search_active(&app.ui),
                        "a replacement document retires transient search"
                    );
                    assert!(!app.ui.scrolls.borrow().contains_key("apps-search"));
                }
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(30))
        .expect("mounted app search lifecycle regression completes");
    session.dispose();
}

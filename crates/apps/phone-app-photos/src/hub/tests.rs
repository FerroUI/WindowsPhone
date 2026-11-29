//! Mounted native regression coverage for pane and photo/album return state.
use super::*;
use ferroui_base::threading::{CancellationToken, Dispatcher};
use ferroui_base::{Ref, Vector, interactivity::RoutedEventArgs};
use ferroui_controls::{
    Application, Control, ListBox, Pivot, ScrollViewer, Window, automation::AutomationProperties,
};
use ferroui_headless::{FerroHeadlessPlatform, FerroTestAssembly, HeadlessUnitTestSession};
use ferroui_reactive::ObservableExt;
use ferroui_reactiveui::IReactiveNotifyPropertyChanged;
use phone_domain::PhoneData;
use phone_sdk::AppRegistry;
use std::{cell::Cell, time::Duration};

pub(crate) fn frame() {
    for _ in 0..6 {
        Dispatcher::ui_thread().run_jobs(None);
        FerroHeadlessPlatform::force_render_timer_tick(1);
        Dispatcher::ui_thread().run_jobs(None);
    }
}

fn fixture() -> PhoneData {
    let mut data = PhoneData::default();
    data.settings.lock_timeout = 0;
    data.photos = (0..120)
        .map(|index| Photo {
            id: 1000 + index,
            name: format!("Photo {index:03}"),
            source: "forest".into(),
            favorite: index % 2 == 0,
        })
        .collect();
    data.next_id = 2000;
    let mut collection = albums::Albums::default();
    let available = data.photos.iter().map(|photo| photo.id).collect::<Vec<_>>();
    for index in 0..24 {
        let id = collection
            .albums
            .create(&format!("Album {index:02}"))
            .unwrap();
        collection
            .albums
            .replace_items(id, &available.iter().copied().collect(), &available)
            .unwrap();
    }
    data.app_data.insert(
        "phone.photos".into(),
        serde_json::to_value(collection).unwrap(),
    );
    data
}

struct Mounted {
    vm: Rc<PhoneViewModel>,
    ui: Rc<Session>,
    root: Ref<Control>,
    window: Ref<Window>,
    owner: Owner,
    saves: Rc<Cell<usize>>,
}

impl Mounted {
    fn new(motion: bool) -> Self {
        phone_controls::set_motion_enabled(motion);
        phone_controls::set_application_bar_placement(
            phone_controls::ApplicationBarPlacement::Bottom,
        );
        phone_controls::set_phone_viewport(320.0, 480.0);
        let saves = Rc::new(Cell::new(0));
        let writes = saves.clone();
        let vm = PhoneViewModel::new(fixture(), Rc::new(move |_| writes.set(writes.get() + 1)));
        vm.set_viewport(320.0, 480.0);
        let registry = Rc::new(AppRegistry::new(vec![crate::registration()]).unwrap());
        registry.bind(&vm);
        let ui = Rc::new(Session::new(vm.now(), registry));
        phone_sdk::set_current_session(&ui);
        vm.navigate(Route::App(AppId::Photos));
        let owner = Owner::new_root();
        let root = owner.with(|| {
            let revision = signal(vm.revision());
            let observed = vm.clone();
            let subscription = vm
                .changed()
                .subscribe_next(move |_| revision.set(observed.revision()));
            on_cleanup(move || subscription.dispose());
            let vm = vm.clone();
            let ui = ui.clone();
            rsx! {Grid {{rerender(move || {
                revision.get();
                crate::view(vm.clone(), ui.clone())
            })}}}
            .mount()
        });
        let window = Window::new();
        window.set_width(320.0);
        window.set_height(420.0);
        window.set_content(Some(Control::boxed(root.clone())));
        window.show();
        frame();
        Self {
            vm,
            ui,
            root,
            window,
            owner,
            saves,
        }
    }

    fn list(&self, name: &str) -> Ref<ListBox> {
        self.root
            .find_descendant_of_type_where::<ListBox>(false, |list| list.has_name(name))
            .unwrap_or_else(|| panic!("missing mounted native list {name}"))
    }

    fn scroll(&self, name: &str) -> Ref<ScrollViewer> {
        self.list(name)
            .scroll()
            .and_then(|scroll| scroll.cast::<ScrollViewer>())
            .expect("native virtualized list owns its ScrollViewer")
    }

    fn set_offset(&self, name: &str, offset: f64) -> f64 {
        self.scroll(name).set_offset(Vector::new(0.0, offset));
        frame();
        self.scroll(name).offset().y
    }

    fn select(&self, index: usize) {
        if let Some(pivot) = self.root.find_descendant_of_type::<Pivot>(false) {
            // Native selection must publish to the session signal, which also
            // supplies the reduced-motion shell's independent paging policy.
            pivot.set_selected_index(index as i32);
        } else {
            self.ui.pivot.set(index);
        }
        frame();
        assert_eq!(self.ui.pivot.get_untracked(), index);
    }

    fn click(&self, label: &str) {
        self.root
            .find_descendant_of_type_where::<Button>(false, |button| {
                AutomationProperties::get_name(button).as_deref() == Some(label)
            })
            .unwrap_or_else(|| panic!("missing native command {label}"))
            .raise_event(&RoutedEventArgs::with_event(Button::click_event()));
        frame();
    }

    fn back(&self) {
        // Preserve the shell's ordering: an app-owned editor/chooser closes
        // first; the shell then clears its shared selected-photo surface.
        if !self.ui.registry().back(&self.vm, &self.ui) {
            self.ui.selected.set(None);
        }
        frame();
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        self.window.close();
        self.window.set_content(None);
        self.owner.dispose();
        frame();
        phone_controls::set_motion_enabled(true);
        phone_controls::set_application_bar_placement(
            phone_controls::ApplicationBarPlacement::Bottom,
        );
    }
}

pub(crate) fn run(test: impl Fn() + Send + 'static) {
    static ASSEMBLY: FerroTestAssembly = FerroTestAssembly {
        name: "phone-app-photos.hub",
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
        .expect("mounted Photos regression completes");
}

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1.0,
        "native offset {actual} versus {expected}"
    );
}

#[test]
fn native_and_reduced_hubs_keep_independent_scroll_positions_across_photo_and_album_pages() {
    run(|| {
        for motion in [true, false] {
            let app = Mounted::new(motion);
            let original = serde_json::to_value(&*app.vm.data()).unwrap();
            assert_eq!(
                app.root.find_descendant_of_type::<Pivot>(false).is_some(),
                motion
            );
            let all = app.set_offset("PhotosAllList", 400.0);
            assert!(all > 200.0);
            assert!(
                app.list("PhotosAllList").get_realized_containers().len() < 30,
                "the photo collection remains virtualized"
            );
            app.select(2);
            near(app.scroll("PhotosFavoritesList").offset().y, 0.0);
            let favorites = app.set_offset("PhotosFavoritesList", 180.0);
            assert!(favorites > 100.0);
            app.select(1);
            let albums = app.set_offset("PhotosAlbumsList", 260.0);
            assert!(albums > 150.0);
            app.ui.state::<PhotosSession>().album.set(Some(1));
            frame();
            assert!(
                app.root.find_descendant_of_type::<Pivot>(false).is_none(),
                "album detail has no competing native horizontal hub"
            );
            let album = app.set_offset("PhotosAlbumList", 320.0);
            app.ui.selected.set(Some(1012));
            frame();
            app.back();
            near(app.scroll("PhotosAlbumList").offset().y, album);
            app.back();
            assert_eq!(app.ui.pivot.get_untracked(), 1);
            near(app.scroll("PhotosAlbumsList").offset().y, albums);
            app.select(0);
            near(app.scroll("PhotosAllList").offset().y, all);
            app.select(2);
            near(app.scroll("PhotosFavoritesList").offset().y, favorites);
            let list = app.list("PhotosFavoritesList");
            app.vm.set_clock(app.vm.now() + 60);
            frame();
            assert!(
                list.ptr_eq(&app.list("PhotosFavoritesList")),
                "clock/menu renders retain the native data source and list"
            );
            near(app.scroll("PhotosFavoritesList").offset().y, favorites);
            assert_eq!(serde_json::to_value(&*app.vm.data()).unwrap(), original);
            assert_eq!(app.saves.get(), 0, "view state is never serialized");
        }
    });
}

#[test]
fn album_selection_and_chooser_do_not_page_hidden_hubs_or_lose_the_album_anchor() {
    run(|| {
        let app = Mounted::new(true);
        app.select(1);
        app.click("Album 00");
        let album = app.set_offset("PhotosAlbumList", 230.0);
        let original = albums::read(&app.vm).unwrap();
        albums::select(&app.vm, &app.ui, 1);
        frame();
        assert!(app.root.find_descendant_of_type::<Pivot>(false).is_none());
        assert!(!app.ui.registry().can_swipe(&app.vm.route(), &app.ui));
        assert_eq!(
            app.ui
                .state::<PhotosSession>()
                .selection
                .get_untracked()
                .len(),
            120
        );
        app.click("Photo 000");
        assert_eq!(
            app.ui
                .state::<PhotosSession>()
                .selection
                .get_untracked()
                .len(),
            119
        );
        app.back();
        near(app.scroll("PhotosAlbumList").offset().y, album);
        assert_eq!(
            albums::read(&app.vm).unwrap(),
            original,
            "cancel does not persist selection"
        );
        app.ui.selected.set(Some(1000));
        app.ui.state::<PhotosSession>().choosing_album.set(true);
        frame();
        assert!(!app.ui.registry().can_swipe(&app.vm.route(), &app.ui));
        assert!(!app.ui.registry().swipe(&app.vm, &app.ui, -300.0));
        assert_eq!(app.ui.selected.get_untracked(), Some(1000));
        app.back();
        assert_eq!(
            app.ui.selected.get_untracked(),
            Some(1000),
            "chooser Back restores its photo"
        );
        assert!(app.ui.registry().can_swipe(&app.vm.route(), &app.ui));
        app.back();
        near(app.scroll("PhotosAlbumList").offset().y, album);
    });
}

#[test]
fn document_replacement_resets_retained_photo_and_album_positions() {
    run(|| {
        let app = Mounted::new(false);
        assert!(app.set_offset("PhotosAllList", 360.0) > 200.0);
        app.select(1);
        assert!(app.set_offset("PhotosAlbumsList", 220.0) > 100.0);
        let restored = app.vm.export_json().unwrap();
        app.vm.import_json(&restored).unwrap();
        app.ui.registry().reset(&app.vm, &app.ui);
        app.ui.pivot.set(0);
        app.vm.navigate(Route::App(AppId::Photos));
        frame();
        near(app.scroll("PhotosAllList").offset().y, 0.0);
        app.select(1);
        near(app.scroll("PhotosAlbumsList").offset().y, 0.0);
        assert_eq!(app.saves.get(), 1, "only the explicit import writes data");
    });
}

#[test]
fn zoom_uses_the_measured_aperture_across_viewer_resizing_and_command_placement() {
    run(|| {
        let app = Mounted::new(false);
        app.ui.selected.set(Some(1000));
        app.ui.state::<PhotosSession>().zoom.set(2.0);
        frame();
        let bounds = |name: &str| {
            app.root
                .find_descendant_of_type_where::<Control>(false, |control| control.has_name(name))
                .unwrap_or_else(|| panic!("missing native viewer {name}"))
                .bounds()
        };
        let verify = || {
            let aperture = bounds("PhotosViewerImage");
            let zoomed = bounds("PhotosZoomContent");
            assert!(aperture.width > 100.0 && aperture.height > 100.0);
            near(zoomed.width, aperture.width * 2.0);
            near(zoomed.height, aperture.height * 2.0);
        };
        verify();
        let portrait = bounds("PhotosViewerImage");
        phone_controls::set_application_bar_placement(
            phone_controls::ApplicationBarPlacement::Right,
        );
        phone_controls::set_phone_viewport(640.0, 320.0);
        app.window.set_width(640.0);
        app.window.set_height(320.0);
        app.vm.set_viewport(640.0, 320.0);
        frame();
        verify();
        assert!(
            bounds("PhotosViewerImage").width > portrait.width,
            "the landscape viewer uses its actual wider content aperture"
        );
        let collapsed = bounds("PhotosViewerImage");
        app.click("more");
        let expanded = bounds("PhotosViewerImage");
        near(expanded.width, collapsed.width);
        near(expanded.height, collapsed.height);
        verify();
    });
}

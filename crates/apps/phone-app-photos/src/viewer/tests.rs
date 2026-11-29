use super::*;
use crate::hub::tests::{frame, run};
use ferroui_base::input::RawInputModifiers;
use ferroui_controls::{Control, Window};
use ferroui_headless::{HeadlessWindowExtensions, IHeadlessTouchPointer};
use ferroui_reactive::ObservableExt;
use ferroui_reactiveui::IReactiveNotifyPropertyChanged;
use phone_domain::PhoneData;
use phone_sdk::AppRegistry;

struct Mounted {
    vm: Rc<PhoneViewModel>,
    ui: Rc<Session>,
    window: Ref<Window>,
    root: Ref<Control>,
    owner: Owner,
    saves: Rc<Cell<usize>>,
}

impl Mounted {
    fn new() -> Self {
        phone_controls::set_application_bar_placement(
            phone_controls::ApplicationBarPlacement::Bottom,
        );
        phone_controls::set_phone_viewport(360.0, 640.0);
        let mut data = PhoneData::default();
        data.settings.lock_timeout = 0;
        data.photos = (1..=3)
            .map(|id| Photo {
                id,
                name: format!("Photo {id}"),
                source: "forest".into(),
                favorite: false,
            })
            .collect();
        data.next_id = 4;
        let saves = Rc::new(Cell::new(0));
        let writes = saves.clone();
        let vm = PhoneViewModel::new(data, Rc::new(move |_| writes.set(writes.get() + 1)));
        vm.set_viewport(360.0, 640.0);
        let registry = Rc::new(AppRegistry::new(vec![crate::registration()]).unwrap());
        registry.bind(&vm);
        let ui = Rc::new(Session::new(vm.now(), registry));
        phone_sdk::set_current_session(&ui);
        vm.navigate(Route::App(AppId::Photos));
        ui.selected.set(Some(1));
        let owner = Owner::new_root();
        let root = owner.with(|| {
            let revision = signal(vm.revision());
            let observed = vm.clone();
            let subscription = vm.changed().subscribe_next(move |_| revision.set(observed.revision()));
            on_cleanup(move || subscription.dispose());
            let vm = vm.clone(); let ui = ui.clone();
            rsx! { Grid {{rerender(move || { revision.get(); crate::view(vm.clone(), ui.clone()) })}} }.mount()
        });
        let window = Window::new();
        window.set_width(360.0);
        window.set_height(640.0);
        window.set_content(Some(Control::boxed(root.clone())));
        window.show();
        frame();
        Self {
            vm,
            ui,
            window,
            root,
            owner,
            saves,
        }
    }
    fn named<T: ferroui_base::ObjectType>(&self, name: &str) -> Ref<T> {
        self.root
            .find_descendant_of_type_where::<Control>(false, |c| c.has_name(name))
            .and_then(|c| c.cast::<T>())
            .unwrap_or_else(|| panic!("missing {name}"))
    }
    fn scroll(&self) -> Ref<ScrollViewer> {
        self.named("PhotosZoomScroll")
    }
    fn surface(&self) -> Ref<Grid> {
        self.named("PhotosViewerImage")
    }
    fn point(&self, p: Point) -> Point {
        self.surface().translate_point(p, &self.window).unwrap()
    }
    fn begin(&self, p: Point) -> Rc<dyn IHeadlessTouchPointer> {
        self.window
            .touch_begin(self.point(p), RawInputModifiers::NONE)
    }
    fn move_to(&self, pointer: &Rc<dyn IHeadlessTouchPointer>, p: Point) {
        self.window
            .touch_move(&**pointer, self.point(p), RawInputModifiers::NONE);
        frame();
    }
    fn end(&self, pointer: &Rc<dyn IHeadlessTouchPointer>, p: Point) {
        self.window
            .touch_end(&**pointer, self.point(p), RawInputModifiers::NONE);
        frame();
    }
    fn tap(&self, p: Point) {
        let pointer = self.begin(p);
        self.end(&pointer, p);
    }
    fn zoom(&self) -> f64 {
        self.ui.state::<PhotosSession>().zoom.get_untracked()
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        self.window.close();
        self.window.set_content(None);
        self.owner.dispose();
        frame();
    }
}

fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1.1,
        "actual {actual}, expected {expected}"
    );
}

#[test]
fn actual_double_tap_anchors_zoom_and_retains_the_native_scroller() {
    run(|| {
        let f = Mounted::new();
        let scroll = f.scroll();
        let surface = f.surface();
        let p = Point::new(90.0, 140.0);
        f.tap(p);
        assert_eq!(f.zoom(), 1.0);
        f.tap(p);
        assert_eq!(f.zoom(), 2.0);
        assert!(Ref::ptr_eq(&scroll, &f.scroll()));
        assert!(Ref::ptr_eq(&surface, &f.surface()));
        near(scroll.offset().x, 90.0);
        near(scroll.offset().y, 140.0);
        near(scroll.extent().width, surface.bounds().width * 2.0);
        f.tap(p);
        f.tap(p);
        assert_eq!(f.zoom(), 1.0);
        assert_eq!(scroll.offset(), Vector::default());
        assert!(
            Ref::ptr_eq(&scroll, &f.scroll()),
            "fitting does not replace the input owner"
        );
        assert_eq!(f.saves.get(), 0, "photo gestures are transient");
    });
}

#[test]
fn actual_pinch_tracks_the_moving_midpoint_and_clamps_both_zoom_limits() {
    run(|| {
        let f = Mounted::new();
        let scroll = f.scroll();
        let a = f.begin(Point::new(100.0, 180.0));
        let b = f.begin(Point::new(220.0, 180.0));
        f.move_to(&a, Point::new(80.0, 180.0));
        f.move_to(&b, Point::new(260.0, 220.0));
        let scale = 180.0_f64.hypot(40.0) / 120.0;
        assert!((f.zoom() - scale).abs() < 1e-6);
        near(scroll.offset().x, 160.0 * scale - 170.0);
        near(scroll.offset().y, 180.0 * scale - 200.0);
        assert!(Ref::ptr_eq(&scroll, &f.scroll()));
        f.move_to(&a, Point::new(-80.0, 180.0));
        f.move_to(&b, Point::new(400.0, 180.0));
        assert_eq!(f.zoom(), 3.0);
        f.move_to(&a, Point::new(150.0, 180.0));
        f.move_to(&b, Point::new(170.0, 180.0));
        assert_eq!(f.zoom(), 1.0);
        assert_eq!(scroll.offset(), Vector::default());
        f.end(&a, Point::new(150.0, 180.0));
        f.end(&b, Point::new(170.0, 180.0));
        assert_eq!(f.ui.selected.get_untracked(), Some(1));
        assert_eq!(f.saves.get(), 0);
    });
}

#[test]
fn native_zoomed_pan_can_transition_to_pinch_without_a_stale_first_contact() {
    run(|| {
        let f = Mounted::new();
        f.ui.state::<PhotosSession>().zoom.set(2.0);
        frame();
        let scroll = f.scroll();
        scroll.set_offset(Vector::new(80.0, 110.0));
        frame();
        let a = f.begin(Point::new(140.0, 200.0));
        f.move_to(&a, Point::new(120.0, 180.0));
        f.move_to(&a, Point::new(100.0, 160.0));
        let before = scroll.offset();
        assert!(
            before.x > 80.0 && before.y > 110.0,
            "native single-contact pan moves content"
        );
        let b = f.begin(Point::new(220.0, 160.0));
        f.move_to(&a, Point::new(80.0, 160.0));
        f.move_to(&b, Point::new(240.0, 160.0));
        let scale = 2.0 * 160.0 / 120.0;
        assert!((f.zoom() - scale).abs() < 1e-6);
        near(scroll.offset().x, (before.x + 160.0) / 2.0 * scale - 160.0);
        near(scroll.offset().y, (before.y + 160.0) / 2.0 * scale - 160.0);
        f.end(&a, Point::new(80.0, 160.0));
        f.end(&b, Point::new(240.0, 160.0));
        let before = scroll.offset();
        let c = f.begin(Point::new(170.0, 200.0));
        f.move_to(&c, Point::new(140.0, 170.0));
        f.move_to(&c, Point::new(110.0, 140.0));
        assert!(
            scroll.offset().y > before.y,
            "fresh native pan is rearmed after pinch"
        );
        f.end(&c, Point::new(110.0, 140.0));
        assert_eq!(f.saves.get(), 0);
    });
}

#[test]
fn fit_swipes_page_once_and_tap_history_does_not_cross_photo_identity() {
    run(|| {
        let f = Mounted::new();
        let old = f.scroll();
        let a = f.begin(Point::new(240.0, 180.0));
        f.move_to(&a, Point::new(180.0, 180.0));
        f.move_to(&a, Point::new(100.0, 180.0));
        f.end(&a, Point::new(100.0, 180.0));
        assert_eq!(f.ui.selected.get_untracked(), Some(2));
        assert_eq!(f.zoom(), 1.0);
        assert!(
            !Ref::ptr_eq(&old, &f.scroll()),
            "a different photo gets a fresh input lifetime"
        );
        let p = Point::new(100.0, 150.0);
        f.tap(p);
        f.ui.selected.set(Some(3));
        frame();
        f.tap(p);
        assert_eq!(
            f.zoom(),
            1.0,
            "one tap on each of two photos is not a double tap"
        );
        f.tap(p);
        assert_eq!(f.zoom(), 2.0);
        assert_eq!(f.saves.get(), 0);
    });
}

#[test]
fn privacy_resize_and_third_contact_retire_held_pinch_without_navigation() {
    run(|| {
        for cancellation in 0..3 {
            let f = Mounted::new();
            let scroll = f.scroll();
            let a = f.begin(Point::new(100.0, 180.0));
            let b = f.begin(Point::new(220.0, 180.0));
            f.move_to(&a, Point::new(80.0, 180.0));
            let scale = f.zoom();
            let third = match cancellation {
                0 => {
                    f.ui.menu.set(true);
                    frame();
                    None
                }
                1 => {
                    f.window.set_width(400.0);
                    f.window.set_height(600.0);
                    frame();
                    None
                }
                _ => Some(f.begin(Point::new(170.0, 260.0))),
            };
            f.move_to(&b, Point::new(290.0, 200.0));
            assert_eq!(f.zoom(), scale, "retired gesture cannot alter zoom");
            f.end(&a, Point::new(80.0, 180.0));
            f.end(&b, Point::new(290.0, 200.0));
            if let Some(c) = third {
                f.end(&c, Point::new(170.0, 260.0));
            }
            assert_eq!(f.ui.selected.get_untracked(), Some(1));
            assert!(
                Ref::ptr_eq(&scroll, &f.scroll()),
                "coverage/resize keeps the retained viewport"
            );
            assert!(scroll.offset().x.is_finite() && scroll.offset().y.is_finite());
            f.ui.menu.set(false);
            frame();
            assert_eq!(f.saves.get(), 0);
        }
    });
}

#[test]
fn covered_native_pan_stays_retired_until_all_contacts_lift_then_rearms() {
    run(|| {
        let f = Mounted::new();
        f.ui.state::<PhotosSession>().zoom.set(2.0);
        frame();
        let a = f.begin(Point::new(160.0, 240.0));
        f.move_to(&a, Point::new(120.0, 200.0));
        f.move_to(&a, Point::new(100.0, 180.0));
        f.ui.menu.set(true);
        frame();
        f.ui.menu.set(false);
        frame();
        let b = f.begin(Point::new(220.0, 180.0));
        f.move_to(&a, Point::new(80.0, 180.0));
        f.move_to(&b, Point::new(280.0, 180.0));
        assert_eq!(
            f.zoom(),
            2.0,
            "a second finger cannot revive a covered native pan"
        );
        f.end(&a, Point::new(80.0, 180.0));
        f.end(&b, Point::new(280.0, 180.0));
        f.tap(Point::new(140.0, 150.0));
        f.tap(Point::new(140.0, 150.0));
        assert_eq!(
            f.zoom(),
            1.0,
            "a fresh gesture is admitted after all fingers lift"
        );
        let a = f.begin(Point::new(250.0, 180.0));
        f.end(&a, Point::new(90.0, 180.0));
        assert_eq!(
            f.ui.selected.get_untracked(),
            Some(2),
            "a coalesced fit swipe pages once"
        );
        assert_eq!(f.saves.get(), 0);
    });
}

#[test]
fn document_replacement_retires_old_contacts_even_when_photo_identity_is_reused() {
    run(|| {
        let f = Mounted::new();
        let old = f.scroll();
        let a = f.begin(Point::new(100.0, 180.0));
        let b = f.begin(Point::new(220.0, 180.0));
        f.move_to(&a, Point::new(80.0, 180.0));
        let saved = f.vm.export_json().unwrap();
        f.vm.import_json(&saved).unwrap();
        f.ui.registry().reset(&f.vm, &f.ui);
        f.vm.navigate(Route::App(AppId::Photos));
        f.ui.selected.set(Some(1));
        frame();
        assert!(
            !Ref::ptr_eq(&old, &f.scroll()),
            "a new document owns a new native viewer"
        );
        near(f.scroll().extent().width, f.surface().bounds().width);
        f.move_to(&b, Point::new(290.0, 200.0));
        f.end(&a, Point::new(80.0, 180.0));
        f.end(&b, Point::new(290.0, 200.0));
        assert_eq!(f.zoom(), 1.0);
        assert_eq!(f.ui.selected.get_untracked(), Some(1));
        f.tap(Point::new(140.0, 150.0));
        f.tap(Point::new(140.0, 150.0));
        assert_eq!(f.zoom(), 2.0);
        assert_eq!(
            f.saves.get(),
            1,
            "only the explicit document import persists data"
        );
    });
}

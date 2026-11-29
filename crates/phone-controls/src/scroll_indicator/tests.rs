use super::*;
use ferroui_base::input::{MouseButton, RawInputModifiers};
use ferroui_base::layout::{HorizontalAlignment as H, VerticalAlignment as V};
use ferroui_base::threading::{CancellationToken, Dispatcher, DispatcherFrame};
use ferroui_base::{BoxedValue, ObjectType};
use ferroui_controls::primitives::ScrollBarVisibility;
use ferroui_controls::{Application, Button, Control, ItemsSource, ListBox, TextBox, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroTestAssembly, HeadlessUnitTestSession, HeadlessWindowExtensions,
};
use std::sync::Arc;

fn session() -> Arc<HeadlessUnitTestSession> {
    static ASSEMBLY: FerroTestAssembly = FerroTestAssembly {
        name: "phone-controls.scroll-indicator",
        test_application: None,
        test_isolation: None,
    };
    HeadlessUnitTestSession::get_or_start_for_assembly(Some(&ASSEMBLY))
}

fn frame() {
    for _ in 0..4 {
        Dispatcher::ui_thread().run_jobs(None);
        FerroHeadlessPlatform::force_render_timer_tick(1);
        Dispatcher::ui_thread().run_jobs(None);
    }
}

fn pump(duration: Duration) {
    // An idle run_jobs() drains queued work but does not pump the platform
    // timer. Run a real dispatcher frame so the production one-shot receives
    // its normal clock/event-loop delivery, including when layout is idle.
    let nested = DispatcherFrame::new();
    let finish = nested.clone();
    let deadline = DispatcherTimer::run_once(
        move || finish.set_continue(false),
        duration,
        DispatcherPriority::NORMAL,
    );
    Dispatcher::ui_thread().push_frame(&nested);
    deadline.dispose();
    frame();
}

struct Mounted {
    window: Ref<Window>,
    root: Ref<Grid>,
    owner: Owner,
}

impl Mounted {
    fn new(content: Element) -> Self {
        Self::with_scroll_owner(content, None)
    }

    fn with_scroll_owner(content: Element, scroll_owner: Option<&str>) -> Self {
        crate::set_motion_enabled(false);
        crate::install_theme(&Application::current().unwrap());
        let (root, owner) = scroll_indicators_scoped("Test", 7, scroll_owner, content).mount_root();
        let root = root.cast::<Grid>().unwrap();
        let window = Window::new();
        window.set_width(320.0);
        window.set_height(300.0);
        window.set_content(Some(Control::boxed(root.clone())));
        window.show();
        frame();
        Self {
            window,
            root,
            owner,
        }
    }

    fn named<T: ObjectType>(&self, name: &str) -> Ref<T> {
        self.root
            .find_descendant_of_type_where::<Control>(false, |control| control.has_name(name))
            .and_then(|control| control.cast::<T>())
            .expect(name)
    }

    fn scroll(&self) -> Ref<ScrollViewer> {
        self.root
            .find_descendant_of_type::<ScrollViewer>(false)
            .unwrap()
    }

    fn vertical(&self) -> Ref<Border> {
        self.named("TestIndicatorVertical")
    }
    fn horizontal(&self) -> Ref<Border> {
        self.named("TestIndicatorHorizontal")
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        self.window.close();
        self.window.set_content(None);
        self.owner.dispose();
        frame();
        crate::set_motion_enabled(true);
    }
}

fn scroller(content: Element, both_axes: bool) -> Element {
    rsx! {ScrollViewer {name:"NativeScroll",
        horizontal_scroll_bar_visibility:if both_axes{ScrollBarVisibility::Hidden}else{ScrollBarVisibility::Disabled},
        vertical_scroll_bar_visibility:ScrollBarVisibility::Hidden,{content}
    }}
}

#[test]
fn mounted_indicators_follow_native_geometry_without_reserving_space_or_owning_input() {
    session()
        .dispatch(
            || {
                let clicks = Rc::new(Cell::new(0));
                let observed = clicks.clone();
                let scene = Mounted::new(scroller(
                    rsx! {Button{name:"Content",width:1000.0,height:1800.0,
                    horizontal_alignment:H::Left,vertical_alignment:V::Top,class:"phone-flat",
                    on_click:move |_|observed.set(observed.get()+1)}},
                    true,
                ));
                let scroll = scene.scroll();
                let presenter = scroll.presenter().unwrap();
                let content = scene.named::<Button>("Content");
                let vertical = scene.vertical();
                let horizontal = scene.horizontal();
                assert_eq!(vertical.opacity(), 0.0);
                assert_eq!(horizontal.opacity(), 0.0);
                assert!((presenter.bounds().width - 320.0).abs() < 0.1);
                assert!((presenter.bounds().height - 300.0).abs() < 0.1);
                let content_bounds = content.bounds();
                scroll.set_offset(Vector::new(
                    (scroll.extent().width - scroll.viewport().width) / 2.0,
                    (scroll.extent().height - scroll.viewport().height) / 2.0,
                ));
                frame();
                assert_eq!(vertical.opacity(), 1.0);
                assert_eq!(horizontal.opacity(), 1.0);
                assert!(vertical.is_visible() && horizontal.is_visible());
                assert!(!vertical.is_hit_test_visible() && !vertical.focusable());
                assert!(!horizontal.is_hit_test_visible() && !horizontal.focusable());
                assert!((vertical.bounds().width - THICKNESS).abs() < 0.1);
                let center = vertical
                    .translate_point(
                        Point::new(THICKNESS / 2.0, vertical.bounds().height / 2.0),
                        &scene.root,
                    )
                    .unwrap();
                assert!(
                    (center.y - (300.0 - THICKNESS - INSET) / 2.0).abs() < 0.6,
                    "a half-range native offset centers the thumb in its actual track"
                );
                let hit = scene
                    .root
                    .input_hit_test_with(center, false)
                    .expect("painted indicator region has content underneath");
                assert!(
                    hit.get_self_and_visual_ancestors()
                        .any(|v| v.ptr_eq(&content)),
                    "the indicator never intercepts the underlying native Button"
                );
                let point = scene.root.translate_point(center, &scene.window).unwrap();
                scene
                    .window
                    .mouse_down(point, MouseButton::Left, RawInputModifiers::NONE);
                scene
                    .window
                    .mouse_up(point, MouseButton::Left, RawInputModifiers::NONE);
                frame();
                assert_eq!(
                    clicks.get(),
                    1,
                    "a real native click passes through the painted thumb"
                );
                assert!(scroll.ptr_eq(&scene.scroll()));
                assert!(presenter.ptr_eq(&scroll.presenter().unwrap()));
                assert!(content.ptr_eq(&scene.named::<Button>("Content")));
                assert_eq!(content.bounds().size(), content_bounds.size());
                let previous_height = vertical.bounds().height;
                content.set_height(3600.0);
                frame();
                assert!(
                    vertical.bounds().height < previous_height * 0.65,
                    "the thumb follows an observed larger native extent without replacing content"
                );
                assert!((presenter.bounds().width - 320.0).abs() < 0.1);
                scroll.set_offset(Vector::new(100000.0, 100000.0));
                frame();
                assert!(
                    vertical.bounds().y + vertical.bounds().height <= horizontal.bounds().y + 0.1,
                    "two-axis indicators leave each other's bottom corner free"
                );
                content.set_width(100.0);
                content.set_height(100.0);
                frame();
                assert!(!vertical.is_visible() && !horizontal.is_visible());
                assert_eq!(vertical.opacity(), 0.0);
                assert_eq!(horizontal.opacity(), 0.0);
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(25))
        .expect("mounted indicator geometry and input pass");
}

#[test]
fn movement_restarts_the_one_second_delay_and_epoch_visibility_or_detach_cancels_it() {
    session()
        .dispatch(
            || {
                let scene = Mounted::new(scroller(rsx! {Border{height:2400.0}}, false));
                let scroll = scene.scroll();
                let thumb = scene.vertical();
                scroll.set_offset(Vector::new(0.0, 150.0));
                frame();
                assert_eq!(thumb.opacity(), 1.0);
                pump(Duration::from_millis(550));
                assert_eq!(thumb.opacity(), 1.0);
                scroll.set_offset(Vector::new(0.0, 200.0));
                frame();
                pump(Duration::from_millis(600));
                assert_eq!(
                    thumb.opacity(),
                    1.0,
                    "later movement, including native inertia, invalidates the older timeout"
                );
                pump(Duration::from_millis(500));
                assert_eq!(
                    thumb.opacity(),
                    0.0,
                    "the indicator hides one second after the final observed movement"
                );
                scroll.set_offset(Vector::new(0.0, 250.0));
                frame();
                assert_eq!(thumb.opacity(), 1.0);
                scene.root.set_value(Configuration::epoch_property(), 8);
                frame();
                assert_eq!(
                    thumb.opacity(),
                    0.0,
                    "a new document epoch clears transient activity immediately"
                );
                assert!(
                    scroll.ptr_eq(&scene.scroll()),
                    "epoch reset retains the native scroller"
                );
                scroll.set_offset(Vector::new(0.0, 300.0));
                frame();
                assert_eq!(thumb.opacity(), 1.0);
                scene.root.set_is_visible(false);
                frame();
                assert_eq!(thumb.opacity(), 0.0);
                scene.root.set_is_visible(true);
                frame();
                assert_eq!(
                    thumb.opacity(),
                    0.0,
                    "visibility restoration does not revive an earlier scroll indication"
                );
                scroll.set_offset(Vector::new(0.0, 350.0));
                frame();
                assert_eq!(thumb.opacity(), 1.0);
                scene.window.set_content(None);
                frame();
                assert_eq!(thumb.opacity(), 0.0);
                pump(Duration::from_millis(1050));
                assert_eq!(
                    thumb.opacity(),
                    0.0,
                    "detached timers cannot write a stale presentation"
                );
                scene
                    .window
                    .set_content(Some(Control::boxed(scene.root.clone())));
                frame();
                assert_eq!(thumb.opacity(), 0.0);
                scroll.set_offset(Vector::new(0.0, 400.0));
                frame();
                assert_eq!(thumb.opacity(), 1.0);
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(25))
        .expect("indicator timer and lifetime regression passes");
}

#[test]
fn virtualized_list_refines_indicator_geometry_without_realizing_or_selecting_the_catalog() {
    session().dispatch(||{
        let source=ItemsSource::from_items((0..3000_usize).map(|index|Some(Rc::new(index)as BoxedValue)));
        let rows=template(|index:usize|rsx!{Border{height:if index<100{24.0}else{110.0},
            TextBlock{text:index.to_string(),font_size:17.0}}});
        let scene=Mounted::new(rsx!{ListBox{name:"Catalog",class:"phone-list",items_source:source,item_template:rows}});
        let list=scene.named::<ListBox>("Catalog");let scroll=scene.scroll();
        let presenter=scroll.presenter().unwrap();let thumb=scene.vertical();
        let initial_extent=scroll.extent().height;
        let initial_selection=list.selected_index();
        list.scroll_into_view(1600);frame();
        assert!(list.get_realized_containers().len()<100,"3,000 rows stay native and virtualized");
        assert!(list.container_from_index(0).is_none());
        assert_eq!(list.selected_index(),initial_selection);
        assert!(scroll.extent().height>initial_extent,
            "realizing much taller rows refines the panel's estimated extent");
        assert!(scroll.ptr_eq(&scene.scroll())&&presenter.ptr_eq(&scroll.presenter().unwrap()));
        assert_eq!(thumb.opacity(),1.0);
        let track=presenter.bounds().height-2.0*INSET;
        let expected_length=(track*scroll.viewport().height/scroll.extent().height).max(18.0).min(track);
        assert!((thumb.bounds().height-expected_length).abs()<0.6,
            "thumb size uses the current observed extent, including native refinement");
        let expected_y=INSET+scroll.offset().y/(scroll.extent().height-scroll.viewport().height)*(track-expected_length);
        assert!((thumb.bounds().y-expected_y).abs()<0.6,
            "the thumb position uses the refined native extent rather than item-count or stale estimates");
        assert!(thumb.bounds().y>=INSET-0.1&&thumb.bounds().y+thumb.bounds().height<=presenter.bounds().height-INSET+0.1);
        crate::set_palette(&Application::current().unwrap(),crate::DEFAULT_ACCENT,true);frame();
        assert!(scroll.ptr_eq(&scene.scroll())&&presenter.ptr_eq(&scroll.presenter().unwrap()),
            "theme changes replace indicator ink, not the native list template");
        list.set_items_source(Some(ItemsSource::from_items(std::iter::empty())));frame();
        assert!(list.get_realized_containers().is_empty());
        assert!(!thumb.is_visible());assert_eq!(thumb.opacity(),0.0);
    },CancellationToken::none()).wait_timeout(Duration::from_secs(25)).expect("virtualized indicator regression passes");
}

#[test]
fn named_primary_scroller_ignores_a_preceding_search_editors_native_scroll_viewer() {
    session().dispatch(|| {
        let scene = Mounted::with_scroll_owner(rsx! {Grid {row_definitions:"48,*",
            TextBox{name:"SearchEditor",text:"long editor content ".repeat(100),font_size:20.0},
            ScrollViewer{Grid.row:1,name:"PrimaryList",
                horizontal_scroll_bar_visibility:ScrollBarVisibility::Disabled,
                vertical_scroll_bar_visibility:ScrollBarVisibility::Hidden,
                Border{height:2400.0}
            }
        }}, Some("PrimaryList"));
        let primary=scene.named::<ScrollViewer>("PrimaryList");
        let editor=scene.named::<TextBox>("SearchEditor")
            .find_descendant_of_type::<ScrollViewer>(false).expect("native text editor scroll viewer");
        assert!(!primary.ptr_eq(&editor));
        assert!(scene.scroll().ptr_eq(&editor),"the editor precedes the primary scroller in the mounted tree");
        primary.set_offset(Vector::new(0.0,150.0));frame();
        let thumb=scene.vertical();assert_eq!(thumb.opacity(),1.0);
        let presenter=primary.presenter().unwrap();
        let origin=presenter.translate_point(Point::default(),&scene.root).unwrap();
        assert!(thumb.bounds().y>=origin.y+INSET-0.1,
            "the indicator track excludes the preceding search header");
        scene.root.set_value(Configuration::epoch_property(),8);frame();
        assert_eq!(thumb.opacity(),0.0);
        let horizontal_range=editor.extent().width-editor.viewport().width;
        assert!(horizontal_range>100.0,"the editor has genuinely overflowing native text");
        editor.set_offset(Vector::new(horizontal_range/2.0,0.0));frame();
        assert!(editor.offset().x>0.0,"the native editor really scrolled");
        assert_eq!(thumb.opacity(),0.0,"sibling editor activity cannot show the content indicator");
        assert!(!scene.horizontal().is_visible());
    },CancellationToken::none()).wait_timeout(Duration::from_secs(25))
        .expect("explicit scroll owner ignores native editor scrolling");
}

#[test]
fn invalid_or_nonoverflowing_geometry_never_produces_a_thumb() {
    for (track, viewport, extent, offset) in [
        (100.0, 100.0, 100.0, 0.0),
        (100.0, 0.0, 500.0, 0.0),
        (0.0, 100.0, 500.0, 0.0),
        (100.0, 100.0, f64::INFINITY, 0.0),
        (100.0, 100.0, 500.0, f64::NAN),
    ] {
        assert_eq!(layout::thumb(track, viewport, extent, offset), None);
    }
    let start = layout::thumb(12.0, 1.0, 1000.0, -50.0).unwrap();
    assert_eq!(
        start,
        layout::Thumb {
            offset: 0.0,
            length: 12.0
        },
        "tiny tracks clamp the minimum without overflow"
    );
}

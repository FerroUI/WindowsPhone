//! Paint opacity must not change command alpha, input ownership, or content
//! extent while a menu opens. Exercise actual native controls on every edge.
use super::*;
use ferroui_base::input::{MouseButton, RawInputModifiers};
use ferroui_base::threading::{CancellationToken, Dispatcher};
use ferroui_base::{Point, Ref, Vector};
use ferroui_controls::{Application, Control, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroTestAssembly, HeadlessUnitTestSession, HeadlessWindowExtensions,
};
use phone_controls::{ApplicationBar, ApplicationBarMode, ApplicationBarPlacement};
use std::{cell::Cell, rc::Rc, time::Duration};

fn frame() {
    Dispatcher::ui_thread().run_jobs(None);
    FerroHeadlessPlatform::force_render_timer_tick(1);
    Dispatcher::ui_thread().run_jobs(None);
}

fn named<T: ferroui_base::ObjectType>(root: &Control, name: &str) -> Ref<T> {
    root.get_self_and_visual_descendants()
        .find(|child| child.cast::<Control>().is_some_and(|c| c.has_name(name)))
        .and_then(|child| child.cast::<T>())
        .unwrap_or_else(|| panic!("missing native control: {name}"))
}

fn native_click(window: &Window, target: &Control) {
    let point = target
        .translate_point(
            Point::new(target.bounds().width / 2.0, target.bounds().height / 2.0),
            window,
        )
        .expect("mounted native target");
    window.mouse_down(point, MouseButton::Left, RawInputModifiers::NONE);
    window.mouse_up(point, MouseButton::Left, RawInputModifiers::NONE);
    frame();
}

fn hit_has_ancestor(root: &Control, point: Point, name: &str) -> bool {
    root.input_hit_test_with(point, false).is_some_and(|hit| {
        hit.get_self_and_visual_ancestors()
            .filter_map(|visual| visual.cast::<Control>())
            .any(|control| control.has_name(name))
    })
}

struct Mounted {
    window: Ref<Window>,
    owner: Owner,
    lifetime: Owner,
}

impl Drop for Mounted {
    fn drop(&mut self) {
        self.window.close();
        self.window.set_content(None);
        self.owner.dispose();
        self.lifetime.dispose();
        phone_controls::set_high_contrast(false);
        phone_controls::set_palette(
            &Application::current().unwrap(),
            phone_controls::DEFAULT_ACCENT,
            false,
        );
        phone_controls::set_application_bar_placement(ApplicationBarPlacement::Bottom);
        phone_controls::set_phone_viewport(400.0, 720.0);
        phone_controls::set_motion_enabled(true);
        frame();
    }
}

#[test]
fn transparent_command_surfaces_retain_native_ink_targets_and_stable_page_layout() {
    // Native pointer/material caches retain compositor resources for their
    // dispatcher lifetime. Keep that dispatcher alive, with the framework's
    // default fresh-application isolation and explicit mounted-owner cleanup.
    static ASSEMBLY: FerroTestAssembly = FerroTestAssembly {
        name: "phone-sdk.opacity",
        test_application: None,
        test_isolation: None,
    };
    let session = HeadlessUnitTestSession::get_or_start_for_assembly(Some(&ASSEMBLY));
    let result = session.dispatch(|| {
        phone_controls::set_motion_enabled(false);
        phone_controls::set_high_contrast(false);
        phone_controls::install_theme(&Application::current().unwrap());
        let lifetime = Owner::new_root();
        let ui = lifetime.with(|| Rc::new(crate::session::Session::new(
            0, Rc::new(crate::AppRegistry::new(vec![]).unwrap()),
        )));
        crate::set_current_session(&ui);
        let opacity = lifetime.with(|| signal(1.0));
        let mode = lifetime.with(|| signal(ApplicationBarMode::Default));
        let edge = lifetime.with(|| signal(ApplicationBarPlacement::Bottom));
        let contrast = lifetime.with(|| signal(false));
        let command_calls = Rc::new(Cell::new(0));
        let content_calls = Rc::new(Cell::new(0));
        let rendered_commands = command_calls.clone();
        let rendered_content = content_calls.clone();
        let rendered_ui = ui.clone();
        let (root, owner) = rerender(move || {
            phone_controls::set_application_bar_placement(edge.get());
            phone_controls::set_phone_viewport(694.0, 386.0);
            phone_controls::set_high_contrast(contrast.get());
            phone_controls::set_palette(&Application::current().unwrap(), phone_controls::DEFAULT_ACCENT, false);
            let call = rendered_commands.clone();
            let content = rendered_content.clone();
            content_page_with_app_bar(rsx! {ScrollViewer {name:"OpacityPageScroll",
                StackPanel {for row in 0..40 {
                    Button {height:44.0,class:"phone-flat",content:format!("page row {row}"),
                        on_click:{let calls=content.clone();move |_|calls.set(calls.get()+1)}}
                }}
            }}, ApplicationBar::new(
                vec![phone_controls::action(Icon::Plus,"run",move ||call.set(call.get()+1))],
                rendered_ui.menu.get(),
                vec![phone_controls::flat("secondary command",||{})],
            ).with_mode(mode.get()).with_background_opacity(opacity.get()))
        }).mount_root();
        let window = Window::new();
        window.set_width(640.0);
        window.set_height(360.0);
        window.set_content(Some(Control::boxed(root.clone())));
        let _mounted = Mounted {window:window.clone(),owner,lifetime};
        window.show();
        frame();
        let content: Ref<Border> = named(&root,"PhonePageContent");
        let scroll: Ref<ScrollViewer> = named(&root,"OpacityPageScroll");
        let command: Ref<Button> = named(&root,"AppBarAction-run");
        let more: Ref<Button> = named(&root,"AppBarMore");
        let bar: Ref<Border> = named(&root,"PhoneApplicationBar");
        for placement in [ApplicationBarPlacement::Bottom, ApplicationBarPlacement::Left, ApplicationBarPlacement::Right] {
            for requested_mode in [ApplicationBarMode::Default, ApplicationBarMode::Minimized] {
                for requested_opacity in [1.0, 0.5, 0.0] {
                    batch(|| {
                        ui.menu.set(false);
                        edge.set(placement);
                        mode.set(requested_mode);
                        opacity.set(requested_opacity);
                    });
                    frame();
                    scroll.set_offset(Vector::new(0.0,330.0));
                    frame();
                    let inset = if requested_opacity < 1.0 {0.0}
                        else if placement == ApplicationBarPlacement::Bottom && requested_mode == ApplicationBarMode::Minimized {25.0}
                        else {60.0};
                    assert_eq!(content.bounds().width,640.0-if placement.is_landscape(){inset}else{0.0});
                    assert_eq!(content.bounds().height,360.0-if placement.is_landscape(){0.0}else{inset});
                    assert_eq!(bar.background().unwrap().opacity(),requested_opacity);
                    assert_eq!(bar.opacity(),1.0,"background opacity never fades the control tree");
                    assert_eq!(command.opacity(),1.0);
                    let circle: Ref<Border> = named(&root,"AppBarCircle-run");
                    let caption: Ref<TextBlock> = named(&root,"AppBarLabel-run");
                    assert_eq!(circle.opacity(),1.0);
                    assert_eq!(caption.opacity(),1.0);
                    assert_eq!(caption.foreground().unwrap().opacity(),1.0);
                    assert_eq!(caption.foreground().unwrap().as_solid_color_brush().unwrap().color().a,255);
                    assert!(command.ptr_eq(&named::<Button>(&root,"AppBarAction-run")));
                    assert!(scroll.ptr_eq(&named::<ScrollViewer>(&root,"OpacityPageScroll")));
                    let closed_content = content.bounds();
                    let origin=bar.translate_point(Point::new(0.0,0.0),&root).unwrap();
                    // Even a fully transparent rail remains an input surface.
                    // A tap in its background must not reach a list row below.
                    let rail_point=if placement.is_landscape() {
                        Point::new(origin.x+5.0,origin.y+5.0)
                    } else {
                        Point::new(origin.x+5.0,origin.y+bar.bounds().height/2.0)
                    };
                    assert!(hit_has_ancestor(&root,rail_point,"PhoneApplicationBar"),"transparent rail owns its hit area");
                    assert!(!hit_has_ancestor(&root,rail_point,"PhonePageContent"));
                    let before_content=content_calls.get();
                    native_click(&window,&more);
                    assert!(ui.menu.get_untracked(),"native ellipsis expands every surface policy");
                    assert_eq!(content.bounds(),closed_content);
                    assert_eq!(scroll.offset().y,330.0);
                    assert_eq!(bar.background().unwrap().opacity(),1.0,"expanded commands use legible opaque paint");
                    assert!(command.is_effectively_visible());
                    let expanded_origin=bar.translate_point(Point::new(0.0,0.0),&root).unwrap();
                    let dismiss_point=match placement {
                        ApplicationBarPlacement::Bottom=>Point::new(20.0,expanded_origin.y/2.0),
                        ApplicationBarPlacement::Left=>Point::new((expanded_origin.x+bar.bounds().width+640.0)/2.0,20.0),
                        ApplicationBarPlacement::Right=>Point::new(expanded_origin.x/2.0,20.0),
                    };
                    assert!(hit_has_ancestor(&root,dismiss_point,"AppBarDismiss"));
                    let window_point=root.translate_point(dismiss_point,&window).unwrap();
                    window.mouse_down(window_point,MouseButton::Left,RawInputModifiers::NONE);
                    window.mouse_up(window_point,MouseButton::Left,RawInputModifiers::NONE);
                    frame();
                    assert!(!ui.menu.get_untracked());
                    assert_eq!(content_calls.get(),before_content,"menu dismissal must not activate the underlying row");
                    assert_eq!(content.bounds(),closed_content);
                    assert_eq!(scroll.offset().y,330.0);
                    assert_eq!(bar.background().unwrap().opacity(),requested_opacity);
                    native_click(&window,&more);
                    let before_commands=command_calls.get();
                    native_click(&window,&command);
                    assert_eq!(command_calls.get(),before_commands+1,"opaque command ink retains a real native target");
                    assert_eq!(content_calls.get(),before_content);
                    assert!(!ui.menu.get_untracked(),"commands use the same transient dismissal owner");
                    assert_eq!(content.bounds(),closed_content);
                    assert_eq!(scroll.offset().y,330.0);
                }
            }
        }
        batch(|| {opacity.set(0.0);edge.set(ApplicationBarPlacement::Bottom);mode.set(ApplicationBarMode::Minimized);contrast.set(true);});
        frame();
        assert_eq!(bar.background().unwrap().opacity(),1.0);
        assert_eq!(content.bounds().height,335.0);
        contrast.set(false);
        frame();
        assert_eq!(bar.background().unwrap().opacity(),0.0);
        assert_eq!(content.bounds().height,360.0);
        assert!(command.ptr_eq(&named::<Button>(&root,"AppBarAction-run")));
    },CancellationToken::none()).wait_timeout(Duration::from_secs(30));
    result.expect("application bar opacity and native input regression completes");
}

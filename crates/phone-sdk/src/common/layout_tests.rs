//! Shared page chrome keeps content measured at its collapsed-bar inset while
//! expanded commands overlay it, including both physical steering edges.
use super::*;
use ferroui_base::interactivity::RoutedEventArgs;
use ferroui_base::threading::{CancellationToken, Dispatcher};
use ferroui_base::{Point, Ref, Vector};
use ferroui_controls::{AppBuilder, Application, Control, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroHeadlessPlatformExtensions, FerroHeadlessPlatformOptions,
    HeadlessUnitTestSession,
};
use phone_controls::{ApplicationBarPlacement, action, app_bar};
use std::{rc::Rc, time::Duration};

fn frame() {
    Dispatcher::ui_thread().run_jobs(None);
    FerroHeadlessPlatform::force_render_timer_tick(1);
    Dispatcher::ui_thread().run_jobs(None);
}

fn named<T: ferroui_base::ObjectType>(root: &Control, name: &str) -> Ref<T> {
    root.get_visual_descendants()
        .find(|child| child.cast::<Control>().is_some_and(|c| c.has_name(name)))
        .and_then(|child| child.cast::<T>())
        .expect("named native control")
}

#[test]
fn page_chrome_keeps_scrolling_content_and_native_commands_when_the_rail_changes_edge() {
    let session = HeadlessUnitTestSession::start_new(|| {
        AppBuilder::configure::<Application>().use_headless(FerroHeadlessPlatformOptions::default())
    });
    let result = session
        .dispatch(
            || {
                phone_controls::set_motion_enabled(false);
                phone_controls::install_theme(&Application::current().unwrap());
                let lifetime = Owner::new_root();
                let ui = lifetime.with(|| {
                    Rc::new(crate::session::Session::new(
                        0,
                        Rc::new(crate::AppRegistry::new(vec![]).unwrap()),
                    ))
                });
                crate::set_current_session(&ui);
                let placement = lifetime.with(|| signal(ApplicationBarPlacement::Right));
                let view_ui = ui.clone();
                let (root,owner)=rerender(move ||{
            phone_controls::set_application_bar_placement(placement.get());
            phone_controls::set_phone_viewport(694.0,306.0);
            content_page(rsx! {ScrollViewer {name:"RetainedPageScroll",
                StackPanel {for row in 0..40 {TextBlock {text:format!("item {row}"),height:44.0}}}
            }},app_bar(vec![action(Icon::Plus,"new",||{})],view_ui.menu.get(),
                vec![phone_controls::flat("secondary command",||{})]))
        }).mount_root();
                let window = Window::new();
                window.set_width(640.0);
                window.set_height(280.0);
                window.set_content(Some(Control::boxed(root.clone())));
                window.show();
                frame();
                let content: Ref<Border> = named(&root, "PhonePageContent");
                let scroll: Ref<ScrollViewer> = named(&root, "RetainedPageScroll");
                let command: Ref<Button> = named(&root, "AppBarAction-new");
                scroll.set_offset(Vector::new(0.0, 330.0));
                frame();
                let closed = content.bounds();
                assert_eq!(closed.width, 580.0);
                assert_eq!(closed.height, 280.0);
                let more: Ref<Button> = named(&root, "AppBarMore");
                more.raise_event(&RoutedEventArgs::with_event(Button::click_event()));
                frame();
                assert!(ui.menu.get_untracked());
                assert_eq!(
                    content.bounds(),
                    closed,
                    "expanded commands do not remeasure the page"
                );
                assert_eq!(scroll.offset().y, 330.0);
                let dismiss: Ref<Button> = named(&root, "AppBarDismiss");
                dismiss.raise_event(&RoutedEventArgs::with_event(Button::click_event()));
                frame();
                assert!(!ui.menu.get_untracked());
                ui.menu.set(true);
                frame();
                placement.set(ApplicationBarPlacement::Left);
                frame();
                assert_eq!(content.bounds().width, 580.0);
                assert_eq!(
                    content
                        .translate_point(Point::new(0.0, 0.0), &root)
                        .unwrap()
                        .x,
                    60.0
                );
                assert_eq!(scroll.offset().y, 330.0);
                assert!(command.ptr_eq(&named::<Button>(&root, "AppBarAction-new")));
                assert!(scroll.ptr_eq(&named::<ScrollViewer>(&root, "RetainedPageScroll")));
                assert!(ui.menu.get_untracked());
                command.raise_event(&RoutedEventArgs::with_event(Button::click_event()));
                frame();
                assert!(
                    !ui.menu.get_untracked(),
                    "native command dismissal still belongs to this session"
                );
                placement.set(ApplicationBarPlacement::Bottom);
                frame();
                assert_eq!(content.bounds().width, 640.0);
                assert_eq!(content.bounds().height, 220.0);
                assert_eq!(scroll.offset().y, 330.0);
                window.close();
                window.set_content(None);
                owner.dispose();
                lifetime.dispose();
                phone_controls::set_application_bar_placement(ApplicationBarPlacement::Bottom);
                phone_controls::set_phone_viewport(400.0, 720.0);
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(30));
    session.dispose();
    result.expect("shared page orientation regression completes");
}

#[test]
fn absent_bar_does_not_reserve_a_phantom_side_rail() {
    let render = ferroui_base::FerroLocator::enter_scope();
    ferroui_base::FerroLocator::current_mutable()
        .bind::<dyn ferroui_base::platform::IPlatformRenderInterface>()
        .to_constant(ferroui_headless::testing::headless_platform_render_interface());
    for edge in [
        ApplicationBarPlacement::Bottom,
        ApplicationBarPlacement::Left,
        ApplicationBarPlacement::Right,
    ] {
        phone_controls::set_application_bar_placement(edge);
        let (root, owner) = content_page(Element::Empty, Element::Empty).mount_root();
        let body = root
            .find_descendant_of_type_where::<Border>(false, |c| c.has_name("PhonePageContent"))
            .unwrap();
        assert_eq!(body.margin(), ferroui_base::Thickness::uniform(0.0));
        owner.dispose();
    }
    phone_controls::set_application_bar_placement(ApplicationBarPlacement::Bottom);
    drop(render);
}

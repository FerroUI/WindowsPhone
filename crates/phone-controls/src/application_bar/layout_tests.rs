//! The mounted bar must retain its target slots when command captions expand.
use super::*;
use ferroui_base::input::{Key, PhysicalKey, RawInputModifiers};
use ferroui_base::media::fonts::EmbeddedFontCollection;
use ferroui_base::media::{FontFamily, FontManager};
use ferroui_base::threading::{CancellationToken, Dispatcher};
use ferroui_base::{Point, Ref};
use ferroui_controls::{Application, Window};
use ferroui_headless::{
    FerroHeadlessPlatform, FerroTestAssembly, HeadlessUnitTestSession, HeadlessWindowExtensions,
};
use std::sync::Arc;
use std::time::Duration;

fn session() -> Arc<HeadlessUnitTestSession> {
    // Native input and composition caches belong to the dispatcher lifetime.
    // Per-test applications still isolate all services; the assembly retains
    // the dispatcher, as in the mounted Panorama regression fixtures.
    static ASSEMBLY: FerroTestAssembly = FerroTestAssembly {
        name: "phone-controls.application-bar",
        test_application: None,
        test_isolation: None,
    };
    HeadlessUnitTestSession::get_or_start_for_assembly(Some(&ASSEMBLY))
}

struct BarTestEnvironment;

impl BarTestEnvironment {
    fn enter() -> Self {
        crate::set_motion_enabled(false);
        crate::install_theme(&Application::current().unwrap());
        EXPANSION.with(|slot| slot.borrow_mut().take());
        crate::set_phone_viewport(400.0, 720.0);
        crate::set_application_bar_placement(crate::ApplicationBarPlacement::Bottom);
        Self
    }
}

impl Drop for BarTestEnvironment {
    fn drop(&mut self) {
        EXPANSION.with(|slot| slot.borrow_mut().take());
        crate::set_phone_viewport(400.0, 720.0);
        crate::set_application_bar_placement(crate::ApplicationBarPlacement::Bottom);
        crate::set_motion_enabled(true);
    }
}

struct MountedWindow {
    window: Ref<Window>,
    owner: Owner,
    lifetime: Option<Owner>,
}

impl Drop for MountedWindow {
    fn drop(&mut self) {
        // Detach native input first, then dispose the reactive owners while
        // the UI dispatcher is alive, including when an assertion unwinds.
        self.window.close();
        self.window.set_content(None);
        self.owner.dispose();
        if let Some(lifetime) = &self.lifetime {
            lifetime.dispose();
        }
        frame();
    }
}

fn frame() {
    Dispatcher::ui_thread().run_jobs(None);
    FerroHeadlessPlatform::force_render_timer_tick(1);
    Dispatcher::ui_thread().run_jobs(None);
}

fn install_caption_font() {
    // The headless fallback has one-em advances for every character. Use the
    // shipped font so the regression exercises the real 76-versus-100-unit
    // caption boundary, including native shaping and ellipsis decisions.
    let path = format!(
        "{}/../phone-fonts/src/Assets/Selawik-Regular.ttf",
        env!("CARGO_MANIFEST_DIR")
    )
    .replace('\\', "/");
    let source = if path.starts_with('/') {
        format!("file://{path}")
    } else {
        format!("file:///{path}")
    };
    FontManager::current().add_font_collection(Rc::new(EmbeddedFontCollection::new(
        "fonts:AppBarCaptionFixture".parse().unwrap(),
        source.parse().unwrap(),
    )));
    Application::current().unwrap().styles().add(
        ferroui_view::style("TextBlock.phone-action-label")
            .set(
                TextBlock::font_family_property(),
                FontFamily::new("fonts:AppBarCaptionFixture#Selawik"),
            )
            .build(),
    );
}

fn geometry(root: &Control) -> Vec<(Ref<Button>, f64, f64)> {
    let mut commands: Vec<_> = root
        .get_visual_descendants()
        .filter_map(|child| child.cast::<Button>())
        .filter(|button| button.classes().contains("phone-action"))
        .map(|button| {
            let point = button.translate_point(Point::new(0.0, 0.0), root).unwrap();
            let width = button.bounds().width;
            (button, point.x, width)
        })
        .collect();
    commands.sort_by(|left, right| left.1.total_cmp(&right.1));
    commands
}

#[test]
fn icon_slots_remain_centered_equal_and_stationary_when_captions_expand() {
    let session = session();
    session.dispatch(|| {
        let _environment = BarTestEnvironment::enter();
        for count in 1..=4 {
            let labels = ["add", "save a very long copy", "delete", "search"];
            let actions = labels[..count].iter().map(|label| action(Icon::Plus, label, || {})).collect();
            let (root, owner) = app_bar(actions, false, vec![]).mount_root();
            let window = Window::new();
            window.set_height(200.0);
            window.set_content(Some(Control::boxed(root.clone())));
            let _mounted = MountedWindow { window: window.clone(), owner, lifetime: None };
            window.show();
            for width in [320.0, 375.0, 400.0, 480.0] {
                window.set_width(width); frame();
                let collapsed = geometry(&root);
                assert_eq!(collapsed.len(), count);
                let group_width = (width - 88.0).min(count as f64 * 76.0);
                let expected_width = group_width / count as f64;
                let expected_start = (width - group_width) / 2.0;
                for (index, (_, x, slot_width)) in collapsed.iter().enumerate() {
                    assert!((slot_width - expected_width).abs() <= 1.0,
                        "collapsed command keeps its bounded slot: count={count} width={width}, actual={slot_width}, expected={expected_width}");
                    assert!((x - expected_start - index as f64 * expected_width).abs() <= 1.0,
                        "primary command group stays centered and equally spaced");
                }
                let more = root.find_descendant_of_type_where::<Button>(false, |button| button.has_name("AppBarMore")).unwrap();
                assert!(more.focus());
                window.key_press(Key::Space, RawInputModifiers::NONE, PhysicalKey::Space, None);
                window.key_release(Key::Space, RawInputModifiers::NONE, PhysicalKey::Space, None); frame();
                assert!(root.classes().contains("expanded"));
                let expanded = geometry(&root);
                assert_eq!(collapsed.len(), expanded.len());
                for ((original, x, width), (current, expanded_x, expanded_width)) in collapsed.iter().zip(&expanded) {
                    assert!(Ref::ptr_eq(original, current), "caption expansion retains the actual command control");
                    assert_eq!((*x, *width), (*expanded_x, *expanded_width), "revealing captions must not move or resize an action target");
                }
                window.key_press(Key::Space, RawInputModifiers::NONE, PhysicalKey::Space, None);
                window.key_release(Key::Space, RawInputModifiers::NONE, PhysicalKey::Space, None); frame();
                assert!(root.classes().contains("collapsed"));
            }
        }
    }, CancellationToken::none()).wait_timeout(Duration::from_secs(30)).expect("application bar geometry regression completes");
}

#[test]
fn minimized_bar_expands_native_commands_and_returns_to_its_original_extent() {
    let session = session();
    let result = session
        .dispatch(
            || {
                let _environment = BarTestEnvironment::enter();
                let calls = Rc::new(std::cell::Cell::new(0));
                let invoked = calls.clone();
                let (root, owner) = rsx! {Grid {
                    Border {vertical_alignment:V::Bottom,
                        {minimized_app_bar(vec![
                            action(Icon::Plus,"new",move ||invoked.set(invoked.get()+1)),
                            action(Icon::Search,"search",||{}),
                            action(Icon::Refresh,"refresh",||{}),
                        ],false,vec![crate::flat("secondary command",||{})])}
                    }
                }}
                .mount_root();
                let window = Window::new();
                window.set_width(320.0);
                window.set_height(460.0);
                window.set_content(Some(Control::boxed(root.clone())));
                let _mounted = MountedWindow {
                    window: window.clone(),
                    owner,
                    lifetime: None,
                };
                window.show();
                frame();
                let bar = root
                    .find_descendant_of_type_where::<Border>(false, |bar| {
                        bar.has_name("PhoneApplicationBar")
                    })
                    .unwrap();
                assert_eq!(bar.bounds().height, APP_BAR_MINIMIZED_HEIGHT);
                assert_eq!(APP_BAR_MINIMIZED_HEIGHT, 25.0);
                assert!(bar.classes().contains("minimized") && bar.classes().contains("collapsed"));
                assert!(
                    geometry(&root)
                        .iter()
                        .all(|(button, _, _)| !button.is_effectively_visible()),
                    "collapsed mini commands cannot take hidden input"
                );
                let more = root
                    .find_descendant_of_type_where::<Button>(false, |button| {
                        button.has_name("AppBarMore")
                    })
                    .unwrap();
                assert!(more.bounds().width >= 44.0);
                assert!(more.focus());
                let space = || {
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
                };
                space();
                assert!(bar.classes().contains("expanded"));
                assert!(bar.bounds().height > crate::APP_BAR_HEIGHT);
                let expanded = geometry(&root);
                assert_eq!(expanded.len(), 3);
                assert!(expanded.iter().all(
                        |(button, _, width)| button.is_effectively_visible() && *width >= 44.0
                    ));
                assert!(
                    root.find_descendant_of_type_where::<TextBlock>(false, |label| label
                        .has_name("AppBarLabel-search"))
                        .unwrap()
                        .is_effectively_visible()
                );
                assert!(
                    more.ptr_eq(
                        &root
                            .find_descendant_of_type_where::<Button>(false, |button| button
                                .has_name("AppBarMore"))
                            .unwrap()
                    ),
                    "the ellipsis retains native focus through expansion"
                );
                space();
                assert_eq!(bar.bounds().height, 25.0);
                space();
                let again = geometry(&root);
                for ((before, x, width), (after, next_x, next_width)) in expanded.iter().zip(&again)
                {
                    assert!(before.ptr_eq(after));
                    assert_eq!((*x, *width), (*next_x, *next_width));
                }
                let new = root
                    .find_descendant_of_type_where::<Button>(false, |button| {
                        button.has_name("AppBarAction-new")
                    })
                    .unwrap();
                assert!(new.focus());
                space();
                assert_eq!(calls.get(), 1);
                assert_eq!(
                    bar.bounds().height,
                    25.0,
                    "a command closes back to minimized size"
                );
                assert!(bar.classes().contains("collapsed"));
            },
            CancellationToken::none(),
        )
        .wait_timeout(Duration::from_secs(30));
    result.expect("minimized native application-bar regression completes");
}

#[test]
fn landscape_mini_uses_a_full_rail_and_retains_commands_through_expansion_and_rotation() {
    let session = session();
    let result = session.dispatch(|| {
        use crate::ApplicationBarPlacement::{Bottom, Left, Right};
        let _environment = BarTestEnvironment::enter();
        install_caption_font();
        let lifetime = Owner::new_root();
        let placement = lifetime.with(|| signal(Right));
        let calls = Rc::new(std::cell::Cell::new(0));
        let invoked = calls.clone();
        let (root, owner) = rerender(move || {
            let edge = placement.get();
            crate::set_application_bar_placement(edge);
            crate::set_phone_viewport(374.0, 280.0);
            let invoked = invoked.clone();
            rsx! {Grid {
                Border {
                    horizontal_alignment:if edge==Left {H::Left}else if edge==Right {H::Right}else{H::Stretch},
                    vertical_alignment:if edge==Bottom {V::Bottom}else{V::Stretch},
                    {minimized_app_bar(vec![
                        action(Icon::Plus,"new",move ||invoked.set(invoked.get()+1)),
                        action(Icon::Search,"search",||{}),
                        action(Icon::Refresh,"refresh",||{}),
                        action(Icon::Save,"remove favorite",||{}),
                    ],false,(0..8).map(|i|crate::flat(&format!("command {i}"),||{})).collect())}
                }
            }}
        }).mount_root();
        let window=Window::new();
        window.set_width(320.0);
        window.set_height(254.0);
        window.set_content(Some(Control::boxed(root.clone())));
        let _mounted = MountedWindow { window: window.clone(), owner, lifetime: Some(lifetime) };
        window.show();frame();
        let bar=root.find_descendant_of_type_where::<Border>(false,|c|c.has_name("PhoneApplicationBar")).unwrap();
        let command=root.find_descendant_of_type_where::<Button>(false,|c|c.has_name("AppBarAction-new")).unwrap();
        let more=root.find_descendant_of_type_where::<Button>(false,|c|c.has_name("AppBarMore")).unwrap();
        let circle=root.find_descendant_of_type_where::<Border>(false,|c|c.has_name("AppBarCircle-new")).unwrap();
        let closed_circle=circle.translate_point(Point::new(0.0,0.0),&root).unwrap();
        assert_eq!(bar.bounds().width,crate::APP_BAR_HEIGHT);
        assert!(command.is_effectively_visible(),"Mini never hides a landscape command");
        let all:Vec<_>=root.get_visual_descendants().filter_map(|c|c.cast::<Button>())
            .filter(|c|c.classes().contains("phone-action")).collect();
        assert_eq!(all.len(),4);
        for button in &all {
            let point=button.translate_point(Point::new(0.0,0.0),&root).unwrap();
            assert!(button.bounds().height>=44.0);
            assert!(point.y>=0.0 && point.y+button.bounds().height<=root.bounds().height+0.01,
                "all four minimum touch targets fit a short landscape page");
            let center=button.translate_point(Point::new(button.bounds().width/2.0,button.bounds().height/2.0),&root).unwrap();
            let hit=root.input_hit_test_with(center,false).expect("visible command has a native hit target");
            assert!(hit.get_self_and_visual_ancestors().filter_map(|visual|visual.cast::<Button>())
                .any(|candidate|candidate.ptr_eq(button)),"each command owns its own touch target");
        }
        window.set_height(364.0);frame();
        for button in &all {
            assert!((button.bounds().height-crate::APP_BAR_HEIGHT).abs()<0.01,
                "a tall rail retains full command slots instead of always compressing to the touch minimum");
        }
        window.set_height(254.0);frame();
        let space=||{
            window.key_press(Key::Space,RawInputModifiers::NONE,PhysicalKey::Space,None);
            window.key_release(Key::Space,RawInputModifiers::NONE,PhysicalKey::Space,None);frame();
        };
        assert!(more.focus());space();
        assert!(bar.classes().contains("expanded"));
        assert!(bar.bounds().width>crate::APP_BAR_HEIGHT && bar.bounds().width<=320.0);
        assert_eq!(circle.translate_point(Point::new(0.0,0.0),&root).unwrap(),closed_circle,
            "opening the inward menu leaves the command circle on the rail");
        let caption=root.find_descendant_of_type_where::<TextBlock>(false,|c|c.has_name("AppBarLabel-remove favorite")).unwrap();
        assert_eq!(caption.text().as_deref(),Some("remove favorite"));
        assert!(caption.bounds().width>76.0 && caption.bounds().width<=100.0);
        assert!(!caption.text_layout().has_collapsed_lines(),
            "the full native caption fits its actual landscape lane without ellipsis");
        let menu=root.find_descendant_of_type_where::<ScrollViewer>(false,|c|c.has_name("AppBarMenuScroll")).unwrap();
        assert!(menu.bounds().height<=root.bounds().height+0.01 && menu.extent().height>menu.viewport().height,
            "long landscape overflow stays inside its native scroll viewport");
        for edge in [Left,Right,Bottom,Left] {
            placement.set(edge);frame();
            let current=root.find_descendant_of_type_where::<Button>(false,|c|c.has_name("AppBarAction-new")).unwrap();
            assert!(command.ptr_eq(&current),"rotation retains the actual command control");
            assert!(bar.classes().contains("expanded"),"rotation retains expansion");
            assert!(more.ptr_eq(&root.find_descendant_of_type_where::<Button>(false,|c|c.has_name("AppBarMore")).unwrap()));
            let caption=root.find_descendant_of_type_where::<TextBlock>(false,|c|c.has_name("AppBarLabel-remove favorite")).unwrap();
            if edge==Bottom {
                assert_eq!(caption.max_width(),76.0,"portrait retains its original caption cap");
            }else{
                assert!(!caption.text_layout().has_collapsed_lines(),"both side rails render the entire caption after rotation");
            }
            let favorite=root.find_descendant_of_type_where::<Button>(false,|c|c.has_name("AppBarAction-remove favorite")).unwrap();
            assert_eq!(AutomationProperties::get_name(&favorite).as_deref(),Some("remove favorite"));
            assert_eq!(calls.get(),0,"orientation does not invoke a focused command");
        }
        assert!(command.focus());space();
        assert_eq!(calls.get(),1);
        assert!(bar.classes().contains("collapsed"));
        assert_eq!(bar.bounds().width,crate::APP_BAR_HEIGHT);
        placement.set(Bottom);frame();
        assert_eq!(bar.bounds().height,APP_BAR_MINIMIZED_HEIGHT);
    },CancellationToken::none()).wait_timeout(Duration::from_secs(30));
    result.expect("landscape native application-bar regression completes");
}

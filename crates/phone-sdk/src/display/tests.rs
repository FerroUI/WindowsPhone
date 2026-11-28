use super::*;
use crate::{AppRegistration, AppRegistry};
use ferroui_view::prelude::*;
use phone_domain::{AppId, PhoneData, Route};
use phone_host::{platform::PlatformState, HostEnvironment};
use std::rc::Rc;

fn model(width: f64, height: f64, orientation: Option<DisplayOrientation>) -> Rc<PhoneViewModel> {
    let mut data = PhoneData::default();
    data.documents.push(phone_domain::OfficeDocument {
        id: 7,
        name: "Orientation draft".into(),
        ..Default::default()
    });
    let vm = PhoneViewModel::new(data, Rc::new(|_| {}));
    vm.set_viewport(width, height);
    vm.set_environment(HostEnvironment {
        platform: HostPlatform::Browser,
        display_orientation: orientation,
        display_is_handheld: Some(true),
        ..Default::default()
    });
    vm
}

#[test]
fn portrait_routes_keep_one_native_coordinate_system_for_both_landscape_edges() {
    for (orientation, degrees) in [
        (DisplayOrientation::LandscapeLeft, 90.0),
        (DisplayOrientation::LandscapeRight, -90.0),
    ] {
        let vm = model(844.0, 390.0, Some(orientation));
        let portrait = resolve_layout(&vm, PageOrientations::Portrait);
        assert_eq!((portrait.width, portrait.height), (390.0, 844.0));
        assert_eq!(portrait.rotation_degrees, degrees);
        assert_eq!(portrait.application_bar, ApplicationBarPlacement::Bottom);
        assert!(!portrait.desktop_frame);
        let landscape = resolve_layout(&vm, PageOrientations::PortraitOrLandscape);
        assert_eq!((landscape.width, landscape.height), (844.0, 390.0));
        assert_eq!(landscape.rotation_degrees, 0.0);
        assert_eq!(
            (landscape.page_width(), landscape.page_height()),
            (790.0, 364.0)
        );
        assert_eq!(
            landscape.application_bar,
            if degrees > 0.0 {
                ApplicationBarPlacement::Left
            } else {
                ApplicationBarPlacement::Right
            }
        );
    }
}

#[test]
fn phone_classification_and_orientation_are_observations_not_width_guesses() {
    let vm = model(844.0, 390.0, None);
    let unknown = resolve_layout(&vm, PageOrientations::PortraitOrLandscape);
    assert_eq!(unknown.application_bar, ApplicationBarPlacement::Bottom);
    assert!(
        !unknown.desktop_frame,
        "wide phone browser never becomes the desktop mock device"
    );
    vm.set_environment(HostEnvironment::default());
    let desktop = resolve_layout(&vm, PageOrientations::PortraitOrLandscape);
    assert!(desktop.desktop_frame);
    assert_eq!(desktop.width, 400.0);
    vm.set_platform_state(PlatformState {
        platform: HostPlatform::Android,
        ..Default::default()
    })
    .unwrap();
    assert!(
        !resolve_layout(&vm, PageOrientations::Portrait).desktop_frame,
        "native mobile identity does not require a separate browser hint"
    );
}

#[test]
fn observations_from_the_previous_resize_axis_do_not_reverse_the_screen() {
    let vm = model(390.0, 844.0, Some(DisplayOrientation::LandscapeLeft));
    let layout = resolve_layout(&vm, PageOrientations::PortraitOrLandscape);
    assert_eq!(
        (layout.width, layout.height, layout.rotation_degrees),
        (390.0, 844.0, 0.0)
    );
    assert_eq!(layout.application_bar, ApplicationBarPlacement::Bottom);
    vm.set_environment(HostEnvironment {
        display_is_handheld: Some(true),
        display_orientation: Some(DisplayOrientation::PortraitFlipped),
        ..Default::default()
    });
    assert_eq!(
        resolve_layout(&vm, PageOrientations::Portrait).rotation_degrees,
        180.0
    );
}

fn document_only(route: &Route, _: &Session) -> PageOrientations {
    if matches!(route, Route::Document(_)) {
        PageOrientations::PortraitOrLandscape
    } else {
        PageOrientations::Portrait
    }
}

#[test]
fn route_policy_precedes_app_defaults_and_lock_takes_over_without_changing_app_state() {
    for reverse in [false, true] {
        let owner = Owner::new_root();
        owner.with(|| {
            let mut app = AppRegistration::builtin(AppId::Office, |_, _| Element::Empty);
            if reverse {
                app = app
                    .with_route_orientations(document_only)
                    .with_supported_orientations(PageOrientations::PortraitOrLandscape);
            } else {
                app = app
                    .with_supported_orientations(PageOrientations::PortraitOrLandscape)
                    .with_route_orientations(document_only);
            }
            let registry = Rc::new(AppRegistry::new(vec![app]).unwrap());
            let ui = Session::new(0, registry.clone());
            let vm = model(844.0, 390.0, Some(DisplayOrientation::LandscapeRight));
            assert_eq!(
                registry.orientations(&Route::App(AppId::Office), &ui),
                PageOrientations::Portrait
            );
            assert_eq!(
                registry.orientations(&Route::Document(7), &ui),
                PageOrientations::PortraitOrLandscape
            );
            assert_eq!(
                registry.orientations(&Route::Start, &ui),
                PageOrientations::Portrait
            );
            assert_eq!(
                registry.orientations(&Route::App(AppId::People), &ui),
                PageOrientations::Portrait
            );
            let document = vm.data().documents.first().expect("sample document").id;
            vm.navigate(Route::Document(document));
            assert_eq!(vm.route(), Route::Document(document));
            ui.pivot.set(1);
            assert!(route_layout(&vm, &ui).is_landscape());
            ui.locked.set(true);
            assert!(!route_layout(&vm, &ui).is_landscape());
            assert_eq!(route_layout(&vm, &ui).rotation_degrees, -90.0);
            ui.locked.set(false);
            assert!(route_layout(&vm, &ui).is_landscape());
            assert_eq!(ui.pivot.get(), 1);
        });
        owner.dispose();
    }
}

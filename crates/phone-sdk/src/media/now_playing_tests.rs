use super::*;
use crate::{AppManifest, AppRegistration, AppRegistry, Capability};
use phone_controls::Icon;
use phone_domain::{PhoneData, Route};
use phone_state::HostServices;

fn fixture(
    entries: Vec<AppRegistration>,
) -> (
    Rc<PhoneViewModel>,
    Rc<Session>,
    Rc<RefCell<Vec<HostRequest>>>,
) {
    let mut data = PhoneData::default();
    data.next_id = data.next_id.max(1002);
    data.tracks = ["one", "two"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| MediaTrack {
            id: 1000 + index as u64,
            title: name.into(),
            artist: "Fixture artist".into(),
            source: format!("media:{name}"),
            media_kind: "audio".into(),
            duration_seconds: 120.0,
        })
        .collect();
    let vm = PhoneViewModel::new(data, Rc::new(|_| {}));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let recorded = requests.clone();
    vm.set_services(HostServices {
        request: Rc::new(move |request| recorded.borrow_mut().push(request)),
    });
    let registry = Rc::new(AppRegistry::new(entries).unwrap());
    registry.bind(&vm);
    let ui = Rc::new(Session::new(0, registry));
    publish_state(&vm, &ui, "Observed title".into(), "media:one".into(), true);
    (vm, ui, requests)
}

fn music() -> AppRegistration {
    AppRegistration::builtin(AppId::Music, |_, _| Element::Empty)
        .with_launch_path(|path| {
            if path == "now-playing" {
                Ok(serde_json::json!("player"))
            } else {
                Err("bad path".into())
            }
        })
        .with_activation(|_, _, value| {
            if value == "player" {
                Ok(())
            } else {
                Err("bad activation".into())
            }
        })
}

fn provider(id: &'static str) -> AppRegistration {
    AppRegistration::new(
        AppManifest::new(id, "Episode player", Icon::Headphones).capabilities(&[Capability::Media]),
        |_| Element::Empty,
    )
    .with_playback_link(|_, track| (track.source == "media:one").then(|| "episode/current".into()))
}

#[test]
fn metadata_and_transport_follow_host_observations_without_optimistic_toggles() {
    let (vm, ui, requests) = fixture(vec![music()]);
    let shown = now_playing(&vm, &ui).unwrap();
    assert_eq!(shown.title, "Observed title");
    assert_eq!(shown.artist, "Fixture artist");
    assert!(shown.playing && shown.can_previous && shown.can_next);
    assert!(shown.transport(&vm, &ui, "toggle"));
    assert!(
        matches!(requests.borrow().last(), Some(HostRequest::MediaControl{action}) if action == "pause")
    );
    assert!(
        ui.media_playing.get_untracked(),
        "a request is not a host acknowledgement"
    );
    publish_state(&vm, &ui, "Observed title".into(), "media:one".into(), false);
    assert!(!now_playing(&vm, &ui).unwrap().playing);
    assert!(shown.transport(&vm, &ui, "toggle"));
    assert!(
        matches!(requests.borrow().last(), Some(HostRequest::MediaControl{action}) if action == "play")
    );
    assert!(!ui.media_playing.get_untracked());
    assert!(shown.transport(&vm, &ui, "next"));
    assert!(
        matches!(requests.borrow().last(), Some(HostRequest::PlayMedia{source}) if source == "media:two")
    );
    assert_eq!(
        ui.media_source.get_untracked(),
        "media:one",
        "pending next keeps observed metadata"
    );
    publish_state(&vm, &ui, "Second".into(), "media:two".into(), true);
    assert!(
        !shown.transport(&vm, &ui, "previous"),
        "retired card cannot control another source"
    );
    assert!(!now_playing(&vm, &ui).unwrap().can_next);
}

#[test]
fn exact_registered_player_link_wins_over_generic_library_and_revalidates_availability() {
    let (vm, ui, _) = fixture(vec![music(), provider("org.test.player")]);
    let shown = now_playing(&vm, &ui).unwrap();
    assert!(shown.open_player(&vm, &ui));
    assert_eq!(
        vm.route(),
        Route::Extension {
            app: "org.test.player".into(),
            path: "episode/current".into()
        }
    );
    vm.set_extension_enabled("org.test.player", false).unwrap();
    vm.home();
    assert!(!shown.open_player(&vm, &ui));
    assert_eq!(vm.route(), Route::Start);
    assert!(now_playing(&vm, &ui).unwrap().open_player(&vm, &ui));
    assert_eq!(vm.route(), Route::App(AppId::Music));
}

#[test]
fn ambiguous_or_unqualified_providers_cannot_choose_a_player_by_registration_order() {
    let (vm, ui, _) = fixture(vec![
        music(),
        provider("org.test.first"),
        provider("org.test.second"),
    ]);
    assert!(!now_playing(&vm, &ui).unwrap().can_open_player());
    let unqualified = AppRegistration::new(
        AppManifest::new("org.test.unqualified", "No media", Icon::Music),
        |_| Element::Empty,
    )
    .with_playback_link(|_, _| panic!("missing Media capability must not query provider"));
    let invalid = AppRegistration::new(
        AppManifest::new("org.test.invalid", "Bad link", Icon::Music)
            .capabilities(&[Capability::Media]),
        |_| Element::Empty,
    )
    .with_playback_link(|_, _| Some("\0invalid".into()));
    let (vm, ui, _) = fixture(vec![music(), unqualified, invalid]);
    assert!(now_playing(&vm, &ui).unwrap().open_player(&vm, &ui));
    assert_eq!(vm.route(), Route::App(AppId::Music));
}

#[test]
fn removed_sources_and_document_replacement_invalidate_displayed_commands() {
    let (vm, ui, requests) = fixture(vec![music()]);
    let shown = now_playing(&vm, &ui).unwrap();
    let replacement = vm.data().clone();
    vm.replace_data_after_save(replacement, |_| Ok(())).unwrap();
    requests.borrow_mut().clear();
    assert!(!shown.transport(&vm, &ui, "toggle"));
    assert!(!shown.open_player(&vm, &ui));
    assert!(now_playing(&vm, &ui).is_none());
    assert!(requests.borrow().is_empty());
    publish_state(&vm, &ui, "Again".into(), "media:one".into(), true);
    let shown = now_playing(&vm, &ui).unwrap();
    vm.delete_track(1000);
    assert!(now_playing(&vm, &ui).is_none());
    assert!(!shown.transport(&vm, &ui, "next"));
}

#[test]
fn a_provider_that_retires_its_source_cannot_publish_stale_metadata() {
    let entry = AppRegistration::new(
        AppManifest::new("org.test.remover", "Remover", Icon::Music)
            .capabilities(&[Capability::Media]),
        |_| Element::Empty,
    )
    .with_playback_link(|cx, track| {
        cx.vm.delete_track(track.id);
        Some("player".into())
    });
    let (vm, ui, _) = fixture(vec![music(), entry]);
    assert!(now_playing(&vm, &ui).is_none());
}

#[test]
fn a_provider_switching_the_observed_source_cannot_mix_titles_or_player_links() {
    let entry = AppRegistration::new(
        AppManifest::new("org.test.switcher", "Switching player", Icon::Music)
            .capabilities(&[Capability::Media]),
        |_| Element::Empty,
    )
    .with_playback_link(|cx, track| {
        if track.source != "media:one" {
            return None;
        }
        publish_state(
            &cx.vm,
            &cx.session,
            "Second observed title".into(),
            "media:two".into(),
            false,
        );
        Some("episode/first".into())
    });
    let (vm, ui, requests) = fixture(vec![music(), entry]);
    assert!(
        now_playing(&vm, &ui).is_none(),
        "the interrupted source has no card"
    );
    let current = now_playing(&vm, &ui).unwrap();
    assert_eq!(current.source, "media:two");
    assert_eq!(current.title, "Second observed title");
    assert!(!current.playing);
    assert!(current.open_player(&vm, &ui));
    assert_eq!(vm.route(), Route::App(AppId::Music));
    assert!(
        requests.borrow().is_empty(),
        "resolving a player never starts playback"
    );
}

#[test]
fn a_same_source_provider_update_returns_final_host_metadata_and_queue_capabilities() {
    let entry = AppRegistration::new(
        AppManifest::new("org.test.same-source", "Same-source player", Icon::Music)
            .capabilities(&[Capability::Media]),
        |_| Element::Empty,
    )
    .with_playback_link(|cx, track| {
        publish_state(
            &cx.vm,
            &cx.session,
            "Updated observed title".into(),
            track.source.clone(),
            false,
        );
        cx.session.state::<PlaybackSession>().queue.set(
            MediaQueue::new(
                vec![track.source.clone()],
                &track.source,
                RepeatMode::Off,
                false,
                1,
            )
            .unwrap(),
        );
        Some("episode/current".into())
    });
    let (vm, ui, requests) = fixture(vec![music(), entry]);
    let current = now_playing(&vm, &ui).unwrap();
    assert_eq!(current.source, "media:one");
    assert_eq!(current.title, "Updated observed title");
    assert!(
        !current.playing,
        "same-source pause is already a host observation"
    );
    assert!(
        !current.can_next,
        "the final queue contains only its current item"
    );
    assert!(current.can_previous);
    assert!(current.can_open_player());
    assert!(requests.borrow().is_empty());
}

#[test]
fn a_later_provider_cannot_leave_an_earlier_disabled_claim_active() {
    let revoker = AppRegistration::new(
        AppManifest::new("org.test.revoker", "Revoker", Icon::Music)
            .capabilities(&[Capability::Media]),
        |_| Element::Empty,
    )
    .with_playback_link(|cx, _| {
        cx.vm
            .set_extension_enabled("org.test.owner", false)
            .unwrap();
        None
    });
    let (vm, ui, _) = fixture(vec![music(), provider("org.test.owner"), revoker]);
    let current = now_playing(&vm, &ui).unwrap();
    assert!(!vm.extension_enabled("org.test.owner"));
    assert!(
        !current.can_open_player(),
        "availability is rechecked after every provider"
    );
    assert!(!current.open_player(&vm, &ui));
    assert_eq!(vm.route(), Route::Start);
    assert_eq!(ui.media_source.get_untracked(), "media:one");
    assert!(
        ui.media_playing.get_untracked(),
        "provider resolution does not stop playback"
    );
}

#[test]
fn try_navigation_reports_rejected_paths_and_synchronous_document_replacement() {
    let restoring = music().with_activation(|vm, _, _| {
        vm.replace_data_after_save(PhoneData::default(), |_| Ok(()))?;
        vm.set_status("Restored document.".into());
        Ok(())
    });
    let (vm, ui, _) = fixture(vec![restoring]);
    let context = crate::AppContext {
        vm: vm.clone(),
        session: ui.clone(),
        id: "phone.music",
    };
    assert_eq!(context.try_navigate("unknown"), Err("bad path".into()));
    assert_eq!(vm.route(), Route::Start);
    assert!(ui.take_activation("phone.music").is_none());

    // A standalone SDK host consumes the public activation channel, just as
    // the shell does. The callback is allowed to replace the phone document.
    let owner = Owner::new_root();
    owner.with(|| {
        let vm = vm.clone();
        let ui = ui.clone();
        effect(move || {
            if let Some(payload) = ui.take_activation("phone.music") {
                ui.registry()
                    .activate(&vm, &ui, "phone.music", payload)
                    .unwrap();
            }
        });
    });
    let epoch = vm.document_epoch();
    assert_eq!(context.try_navigate("now-playing"), Ok(false));
    assert_eq!(vm.document_epoch(), epoch + 1);
    assert_eq!(vm.route(), Route::Start);
    assert_eq!(vm.status(), "Restored document.");
    assert!(ui.take_activation("phone.music").is_none());
    owner.dispose();
}

#[test]
fn try_navigation_rejects_a_callback_redirect_or_uninstalled_destination() {
    let redirect = music().with_activation(|vm, _, _| {
        vm.navigate(Route::App(AppId::Phone));
        Ok(())
    });
    let uninstall = music().with_activation(|vm, _, _| {
        vm.uninstall(AppId::Music);
        Ok(())
    });
    for (entry, removed) in [(redirect, false), (uninstall, true)] {
        let (vm, ui, requests) = fixture(vec![
            entry,
            AppRegistration::builtin(AppId::Phone, |_, _| Element::Empty),
        ]);
        let context = crate::AppContext {
            vm: vm.clone(),
            session: ui.clone(),
            id: "phone.music",
        };
        let owner = Owner::new_root();
        owner.with(|| {
            let vm = vm.clone();
            let ui = ui.clone();
            effect(move || {
                if let Some(payload) = ui.take_activation("phone.music") {
                    ui.registry()
                        .activate(&vm, &ui, "phone.music", payload)
                        .unwrap();
                }
            });
        });
        let epoch = vm.document_epoch();
        let admitted = context.try_navigate("now-playing");
        owner.dispose();
        assert_eq!(
            admitted,
            Ok(false),
            "superseded destination: removed={removed}"
        );
        assert_eq!(
            vm.document_epoch(),
            epoch,
            "this is not document replacement"
        );
        if removed {
            assert!(!vm.data().installed.contains(&AppId::Music));
        } else {
            assert_eq!(vm.route(), Route::App(AppId::Phone));
        }
        assert!(ui.take_activation("phone.music").is_none());
        assert!(
            requests.borrow().is_empty(),
            "navigation does not restart playback"
        );
    }
}

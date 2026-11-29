//! Shared Music/Video return-to-player activation, independent of the shell.
use crate::state::LibrarySession;
use phone_sdk::session::Session;
use phone_state::PhoneViewModel;
use std::rc::Rc;

pub fn player_launch_path(path: &str) -> Result<serde_json::Value, String> {
    if path == "now-playing" {
        Ok(serde_json::json!({"player": true}))
    } else {
        Err("This player link is not supported.".into())
    }
}

pub fn activate_player(
    _: &Rc<PhoneViewModel>,
    ui: &Rc<Session>,
    value: serde_json::Value,
) -> Result<(), String> {
    if value != serde_json::json!({"player": true}) {
        return Err("This player activation is not supported.".into());
    }
    ui.state::<LibrarySession>().queue_open.set(false);
    ui.pivot.set(1);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::LibraryPage;
    use phone_domain::PhoneData;
    use phone_sdk::AppRegistry;

    #[test]
    fn player_activation_validates_before_changing_panes_and_retains_library_navigation() {
        let vm = PhoneViewModel::new(PhoneData::default(), Rc::new(|_| {}));
        let ui = Rc::new(Session::new(0, Rc::new(AppRegistry::new(vec![]).unwrap())));
        let library = ui.state::<LibrarySession>();
        library.music.set(LibraryPage::Playlists);
        library.video.set(LibraryPage::Albums);
        library.queue_open.set(true);
        ui.pivot.set(0);
        for path in ["", "NOW-PLAYING", "now-playing/extra"] {
            assert!(player_launch_path(path).is_err());
        }
        for value in [
            serde_json::Value::Null,
            serde_json::json!({"player":false}),
            serde_json::json!({"player":true,"extra":true}),
        ] {
            assert!(activate_player(&vm, &ui, value).is_err());
            assert!(library.queue_open.get_untracked());
            assert_eq!(ui.pivot.get_untracked(), 0);
        }
        activate_player(&vm, &ui, player_launch_path("now-playing").unwrap()).unwrap();
        assert!(!library.queue_open.get_untracked());
        assert_eq!(ui.pivot.get_untracked(), 1);
        assert_eq!(library.music.get_untracked(), LibraryPage::Playlists);
        assert_eq!(library.video.get_untracked(), LibraryPage::Albums);
    }
}

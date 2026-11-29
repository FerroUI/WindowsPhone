//! Source-bound presentation and commands for shell/SDK mini players.
//! Playback state is published only by the host, including after a failed play.
use super::*;
use phone_domain::{AppId, MediaTrack};

#[cfg(test)]
#[path = "now_playing_tests.rs"]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlayerLink {
    pub app: &'static str,
    pub path: String,
}

#[derive(Clone, Debug)]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub can_next: bool,
    pub can_previous: bool,
    source: String,
    document_epoch: u64,
    player: Option<PlayerLink>,
}

impl NowPlaying {
    pub fn can_open_player(&self) -> bool {
        self.player.is_some()
    }

    fn is_current(&self, vm: &PhoneViewModel, ui: &Session) -> bool {
        self.document_epoch == vm.document_epoch()
            && ui
                .media_source
                .with_untracked(|source| *source == self.source)
            && observations::snapshot(vm, ui).is_some()
    }

    /// A pending request never changes the observed play/pause icon. Late
    /// commands from a retired source or restored document are ignored.
    pub fn transport(&self, vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, action: &str) -> bool {
        if !self.is_current(vm, ui) {
            return false;
        }
        match action {
            "toggle" => vm.request(HostRequest::MediaControl {
                action: if ui.media_playing.get_untracked() {
                    "pause"
                } else {
                    "play"
                }
                .into(),
            }),
            "next" | "previous" => {
                let (next, previous) = capabilities(vm, ui);
                if !(if action == "next" { next } else { previous }) {
                    return false;
                }
                return control(vm, ui, action);
            }
            _ => return false,
        }
        true
    }

    /// Resolve the link again at activation: disabled apps, removed episodes,
    /// conflicting providers and changed sources cannot reuse a stale target.
    pub fn open_player(&self, vm: &Rc<PhoneViewModel>, ui: &Rc<Session>) -> bool {
        if !self.is_current(vm, ui) {
            return false;
        }
        let Some(current) = now_playing(vm, ui) else {
            return false;
        };
        let Some(link) = current
            .player
            .filter(|link| Some(link) == self.player.as_ref())
        else {
            return false;
        };
        let result = crate::AppContext {
            vm: vm.clone(),
            session: ui.clone(),
            id: link.app,
        }
        .try_navigate(&link.path);
        match result {
            Ok(admitted) => admitted,
            Err(error) => {
                if self.document_epoch == vm.document_epoch() {
                    vm.set_status(error);
                }
                false
            }
        }
    }
}

pub fn now_playing(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>) -> Option<NowPlaying> {
    // Track these signals even though the host-observation validation is an
    // untracked query. Progress ticks must not rebuild the shell mini player.
    let source = ui.media_source.get();
    let epoch = vm.document_epoch();
    observations::snapshot(vm, ui)?;
    let track = vm
        .data()
        .tracks
        .iter()
        .find(|track| track.source == source)
        .cloned()?;
    let player = ui.registry().playback_link(vm, ui, &track);
    if vm.document_epoch() != epoch || ui.media_source.get_untracked() != source {
        return None;
    }
    observations::snapshot(vm, ui)?;
    // Linked providers are trusted callbacks, but may synchronously change
    // the same source's metadata/queue or remove and replace its track. Never
    // combine a pre-callback display with a post-callback player claim.
    if !vm.data().tracks.iter().any(|current| *current == track) {
        return None;
    }
    let playing = ui.media_playing.get();
    let title = ui.media_title.get();
    ui.state::<PlaybackSession>().queue.with(|_| ());
    let (can_next, can_previous) = capabilities(vm, ui);
    Some(NowPlaying {
        title: if title.trim().is_empty() {
            track.title
        } else {
            title
        },
        artist: track.artist,
        playing,
        can_next,
        can_previous,
        source,
        document_epoch: epoch,
        player,
    })
}

impl crate::AppRegistry {
    pub(crate) fn playback_link(
        &self,
        vm: &Rc<PhoneViewModel>,
        ui: &Rc<Session>,
        track: &MediaTrack,
    ) -> Option<PlayerLink> {
        let epoch = vm.document_epoch();
        let available = |app: &crate::AppRegistration| {
            (app.manifest
                .capabilities
                .contains(&crate::Capability::Media)
                || app.manifest.capabilities.contains(&crate::Capability::All))
                && app.manifest.builtin.map_or_else(
                    || vm.extension_enabled(app.manifest.id),
                    |id| vm.data().installed.contains(&id),
                )
        };
        let mut claimed = None;
        for app in self.entries() {
            let Some(provider) = app.playback_link.filter(|_| available(app)) else {
                continue;
            };
            let path = provider(app.context(vm, ui), track);
            if vm.document_epoch() != epoch || ui.media_source.get_untracked() != track.source {
                return None;
            }
            if let Some(path) =
                path.filter(|path| available(app) && app.launch_payload(path).is_ok())
            {
                if claimed.is_some() {
                    return None;
                }
                claimed = Some(PlayerLink {
                    app: app.manifest.id,
                    path,
                });
            }
        }
        if let Some(link) = claimed {
            return self
                .by_id(link.app)
                .filter(|app| available(app))
                .map(|_| link);
        }
        // Generic library playback remains useful when no app claims a source.
        let kind = if track.media_kind == "video" {
            AppId::Video
        } else {
            AppId::Music
        };
        let app = self.for_route(&phone_domain::Route::App(kind))?;
        (available(app) && app.launch_payload("now-playing").is_ok()).then(|| PlayerLink {
            app: app.manifest.id,
            path: "now-playing".into(),
        })
    }
}

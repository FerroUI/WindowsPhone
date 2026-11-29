use crate::{AppStorage, Capability, session::Session};
use ferroui_view::prelude::batch;
use phone_state::{HostRequest, PhoneViewModel};
use std::rc::Rc;

#[derive(Clone)]
pub struct AppContext {
    pub vm: Rc<PhoneViewModel>,
    pub session: Rc<Session>,
    pub id: &'static str,
}
impl AppContext {
    pub fn storage(&self) -> AppStorage {
        AppStorage::new(self.vm.clone(), self.id)
    }
    pub fn navigate(&self, path: &str) {
        let epoch = self.vm.document_epoch();
        if let Err(error) = self.try_navigate(path) {
            if self.vm.document_epoch() == epoch {
                self.vm.set_status(error);
            }
        }
    }
    /// Admit a route and its activation data together. `false` means a callback
    /// replaced the document, redirected to another app, or removed this app;
    /// no caller should act on the retired navigation.
    /// The existing `navigate` helper reports errors through the phone status.
    pub fn try_navigate(&self, path: &str) -> Result<bool, String> {
        if !self.session.can_navigate(&self.vm) {
            return Ok(false);
        }
        let epoch = self.vm.document_epoch();
        (|| {
            phone_domain::validate_app_path(path)?;
            let registry = self.session.registry();
            let app = registry
                .by_id(self.id)
                .ok_or("Application is not registered.")?;
            require_available(&app.manifest, &self.vm)?;
            let payload = app.launch_payload(path)?;
            if self.vm.document_epoch() != epoch || !self.session.can_navigate(&self.vm) {
                return Ok(false);
            }
            require_available(&app.manifest, &self.vm)?;
            // An active app can consume a queue write synchronously. Commit its
            // base route before effects deliver the payload, so a typed child
            // redirect (or document restore) is not overwritten afterward.
            batch(|| {
                if let Some(payload) = payload {
                    self.session.queue_activation(self.id, payload)?;
                }
                self.vm.navigate(app.manifest.route(path));
                Ok::<_, String>(())
            })?;
            Ok(self.vm.document_epoch() == epoch
                && self.session.can_navigate(&self.vm)
                && require_available(&app.manifest, &self.vm).is_ok()
                && registry
                    .for_route(&self.vm.route())
                    .is_some_and(|current| current.manifest.id == self.id))
        })()
    }
    pub fn pin(&self, path: &str, title: &str) -> Result<(), String> {
        phone_domain::validate_app_link(self.id, path, title)?;
        let registry = self.session.registry();
        let entry = registry
            .by_id(self.id)
            .ok_or("Application is not registered.")?;
        require_available(&entry.manifest, &self.vm)?;
        if let Some(app) = entry.manifest.builtin {
            if !path.is_empty() {
                // Builtin secondary tiles use the same persisted AppLink format,
                // but must be admitted by the app's typed launch-path parser.
                entry.launch_payload(path)?;
                self.vm.dispatch(phone_domain::Action::PinApp {
                    app: self.id.into(),
                    path: path.into(),
                    title: title.into(),
                });
                return if self
                    .vm
                    .data()
                    .app_links
                    .iter()
                    .any(|link| link.app == self.id && link.path == path)
                {
                    Ok(())
                } else {
                    Err(self.vm.status())
                };
            }
            self.vm.pin(app);
            if self.vm.data().is_pinned(app) {
                Ok(())
            } else {
                Err(self.vm.status())
            }
        } else {
            self.vm.pin_app(self.id, path, title)
        }
    }
    pub fn choose_file(&self, options: crate::FilePickerOptions) -> crate::FileTask {
        crate::tasks::choose_file(self, options)
    }
    pub fn get(&self, url: &str, max_bytes: u32) -> crate::tasks::HttpTask {
        crate::tasks::get(self, url, max_bytes)
    }
    pub fn request(&self, request: HostRequest) -> Result<(), String> {
        let registry = self.session.registry();
        let app = registry
            .by_id(self.id)
            .ok_or("Application is not registered.")?;
        require_available(&app.manifest, &self.vm)?;
        if matches!(
            request,
            HostRequest::StartCamera | HostRequest::CapturePhoto
        ) && self
            .session
            .foreground_route(&self.vm)
            .as_ref()
            .and_then(|route| registry.for_route(route))
            .is_none_or(|active| active.manifest.id != self.id)
        {
            return Err("Camera access requires the active application.".into());
        }
        let required = capability(&request);
        if !app.manifest.capabilities.contains(&Capability::All)
            && !app.manifest.capabilities.contains(&required)
        {
            return Err(format!(
                "Application {} does not declare {required:?}.",
                self.id
            ));
        }
        self.vm.request(request);
        Ok(())
    }
}

fn require_available(app: &crate::AppManifest, vm: &PhoneViewModel) -> Result<(), String> {
    if app.builtin.map_or_else(
        || vm.extension_enabled(app.id),
        |id| vm.data().installed.contains(&id),
    ) {
        Ok(())
    } else {
        Err("Application is unavailable or disabled.".into())
    }
}

fn capability(request: &HostRequest) -> Capability {
    use HostRequest::*;
    match request {
        Platform { .. } => Capability::Platform,
        StartCamera | CapturePhoto | StopCamera => Capability::Camera,
        Locate | FetchWeather => Capability::Location,
        Notify { .. } | RequestNotificationPermission | AlarmAlert { .. } => {
            Capability::Notifications
        }
        ImportContacts | ExportContacts { .. } | ShareContacts { .. } => Capability::Contacts,
        ImportCalendar | ExportCalendar { .. } | ShareCalendar { .. } => Capability::Calendar,
        Dial { .. } => Capability::Phone,
        Sms { .. } => Capability::Messaging,
        Email { .. } => Capability::Email,
        CopyText { .. } => Capability::Clipboard,
        Share { .. } | ShareDocuments { .. } => Capability::Sharing,
        PlayMedia { .. }
        | MediaControl { .. }
        | DeleteMedia { .. }
        | ImportPhotos
        | ImportMusic
        | ImportVideo => Capability::Media,
        ExportBackup | ImportBackup => Capability::Backup,
        ChooseFile { .. }
        | ImportDocuments { .. }
        | ExportDocument { .. }
        | RequestPersistentStorage
        | RefreshEnvironment => Capability::Files,
        HttpGet { .. }
        | MapTile { .. }
        | CheckForUpdates
        | OpenUrl { .. }
        | Browse { .. }
        | ClearBrowser => Capability::Network,
    }
}

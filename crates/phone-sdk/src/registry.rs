use crate::{AppLifecycle, AppManifest, AppRegistration, session::Session};
use ferroui_view::prelude::Element;
use phone_domain::{AppId, Route};
use phone_state::PhoneViewModel;
use std::{collections::BTreeMap, rc::Rc};

mod events;
mod reminders;
mod search;
pub use reminders::{
    AppReminder, AppReminderSnapshot, MAX_APP_REMINDERS, MAX_PROVIDER_REMINDERS, ScopedAppReminder,
};
pub use search::LocalSearchResult;

/// Immutable, validated composition. Lookup is logarithmic and registration
/// order cannot silently replace another application's identity or built-in.
pub struct AppRegistry {
    entries: Vec<AppRegistration>,
    ids: BTreeMap<&'static str, usize>,
    builtins: BTreeMap<AppId, usize>,
}
impl AppRegistry {
    /// Bind the immutable registry's identities to the view model. UI composition
    /// calls this automatically; standalone SDK hosts can use the same boundary.
    pub fn bind(&self, vm: &PhoneViewModel) {
        vm.set_registered_builtins(self.entries.iter().filter_map(|entry| {
            entry
                .manifest
                .builtin
                .map(|app| (entry.manifest.id.to_owned(), app))
        }));
        vm.set_registered_apps(
            self.entries
                .iter()
                .filter(|entry| entry.manifest.builtin.is_none())
                .map(|entry| entry.manifest.id.to_owned()),
        );
    }
    pub fn new(entries: Vec<AppRegistration>) -> Result<Self, String> {
        if entries.len() > phone_domain::MAX_APP_NAMESPACES {
            return Err("Too many registered apps.".into());
        }
        let mut ids = BTreeMap::new();
        let mut builtins = BTreeMap::new();
        for (index, item) in entries.iter().enumerate() {
            let manifest = item.manifest;
            phone_domain::validate_app_key(manifest.id)?;
            if manifest.title.trim().is_empty()
                || manifest.title.chars().count() > 80
                || manifest.title.chars().any(char::is_control)
            {
                return Err(format!("Invalid title for {}.", manifest.id));
            }
            if ids.insert(manifest.id, index).is_some() {
                return Err(format!("Duplicate application: {}.", manifest.id));
            }
            if let Some(app) = manifest.builtin {
                if builtins.insert(app, index).is_some() {
                    return Err(format!("Duplicate built-in: {}.", app.label()));
                }
            }
        }
        Ok(Self {
            entries,
            ids,
            builtins,
        })
    }
    pub fn activate(
        &self,
        vm: &Rc<PhoneViewModel>,
        ui: &Rc<Session>,
        id: &str,
        payload: serde_json::Value,
    ) -> Result<(), String> {
        let app = self
            .by_id(id)
            .ok_or("This application is not registered.")?;
        if app.manifest.builtin.map_or_else(
            || !vm.extension_enabled(id),
            |id| !vm.data().installed.contains(&id),
        ) {
            return Err("This application is unavailable or disabled.".into());
        }
        if ui
            .foreground_route(vm)
            .as_ref()
            .and_then(|route| self.for_route(route))
            .is_none_or(|active| active.manifest.id != id)
        {
            return Err("Navigate to the application before delivering activation data.".into());
        }
        phone_domain::validate_app_value(&payload)?;
        let callback = app
            .activate
            .ok_or("This application does not accept data activation.")?;
        callback(vm, ui, payload)
    }
    pub fn tile(
        &self,
        id: &str,
        vm: &Rc<PhoneViewModel>,
        ui: &Rc<Session>,
        size: phone_domain::TileSize,
        width: f64,
        height: f64,
        path: String,
        now: i64,
    ) -> Option<Element> {
        self.tile_with_appearance(
            id,
            vm,
            ui,
            size,
            width,
            height,
            path,
            now,
            &Default::default(),
        )
    }
    /// Render an app surface with the owning Start tile's saved preferences.
    pub fn tile_with_appearance(
        &self,
        id: &str,
        vm: &Rc<PhoneViewModel>,
        ui: &Rc<Session>,
        size: phone_domain::TileSize,
        width: f64,
        height: f64,
        path: String,
        now: i64,
        appearance: &phone_domain::TileAppearance,
    ) -> Option<Element> {
        let app = self.by_id(id)?;
        app.tile.map(|render| {
            render(crate::AppTileContext {
                app: app.context(vm, ui),
                size,
                width,
                height,
                path,
                now,
                live: appearance.live && vm.live_tiles_enabled(),
                animate: appearance.live
                    && vm.live_tiles_enabled()
                    && vm.motion_enabled()
                    && !vm.is_preview_snapshot()
                    && crate::TileEntrancePolicy::current().animate
                    && ui.edit_tile.get().is_none(),
                show_badge: appearance.show_badge,
            })
        })
    }
    pub(crate) fn entries(&self) -> &[AppRegistration] {
        &self.entries
    }
    pub fn by_id(&self, id: &str) -> Option<&AppRegistration> {
        self.ids.get(id).map(|index| &self.entries[*index])
    }
    pub fn uses_backspace_input(&self, route: &Route) -> bool {
        self.for_route(route).is_some_and(|app| app.backspace_input)
    }
    pub fn for_route(&self, route: &Route) -> Option<&AppRegistration> {
        if let Route::Extension { app, .. } = route {
            return self
                .by_id(app)
                .filter(|item| item.manifest.builtin.is_none());
        }
        route
            .app()
            .and_then(|id| self.builtins.get(&id))
            .map(|index| &self.entries[*index])
    }
    pub fn manifests(&self) -> Vec<AppManifest> {
        self.entries.iter().map(|item| item.manifest).collect()
    }
    pub fn view(&self, vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
        self.for_route(&vm.route())
            .map(|app| (app.render)(app.context(&vm, &ui)))
            .unwrap_or_else(|| {
                crate::common::empty(
                    "app unavailable",
                    "This application is not registered in this build.",
                )
            })
    }

    /// Render only the shell-admitted registered foreground overlay. Its
    /// underlying application and navigation journal stay mounted and unchanged.
    pub fn foreground_overlay_view(
        &self,
        vm: Rc<PhoneViewModel>,
        ui: Rc<Session>,
    ) -> Option<Element> {
        let route = ui.foreground_overlay(&vm)?;
        let app = self.for_route(&route)?;
        Some((app.render)(app.context(&vm, &ui)))
    }
    pub fn back(&self, vm: &Rc<PhoneViewModel>, ui: &Rc<Session>) -> bool {
        self.for_route(&vm.route())
            .and_then(|app| app.back)
            .is_some_and(|callback| callback(vm, ui))
    }
    pub fn pivot_count(&self, route: &Route, ui: &Session) -> usize {
        self.for_route(route)
            .map(|app| {
                if let Some(callback) = app.route_pivot_count {
                    callback(route, ui)
                } else {
                    app.pivot_count.map_or(0, |callback| callback(ui))
                }
            })
            .unwrap_or(0)
    }
    pub fn can_swipe(&self, route: &Route, ui: &Session) -> bool {
        self.for_route(route)
            .and_then(|app| app.can_swipe)
            .is_some_and(|callback| callback(ui))
            || self.pivot_count(route, ui) > 0
    }
    /// Exact route policy; shell surfaces and unknown apps remain portrait.
    pub fn orientations(&self, route: &Route, ui: &Session) -> crate::PageOrientations {
        self.for_route(route)
            .map(|app| {
                app.route_orientations
                    .map_or(app.supported_orientations, |read| read(route, ui))
            })
            .unwrap_or_default()
    }
    pub fn swipe(&self, vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, delta: f64) -> bool {
        self.for_route(&vm.route())
            .and_then(|app| app.swipe)
            .is_some_and(|callback| callback(vm, ui, delta))
    }
    pub fn has_overlay(&self, route: &Route, ui: &Session) -> bool {
        self.for_route(route)
            .and_then(|app| app.overlay)
            .is_some_and(|callback| callback(ui))
    }
    pub fn tick(&self, vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, now: i64) {
        if let Some(callback) = self.for_route(&vm.route()).and_then(|app| app.tick) {
            callback(vm, ui, now);
        }
    }
}

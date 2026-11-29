use crate::{PhotosSession, albums, photo_grid};
use ferroui_view::prelude::*;
use phone_controls::{Icon, PivotPage, action, app_bar, flat, pivot_pages};
use phone_domain::{AppId, Photo, Route};
use phone_sdk::{common::*, session::Session};
use phone_state::{HostRequest, PhoneViewModel};
use std::rc::Rc;

mod state;
pub(crate) use state::State;

pub(super) fn view(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    let session = ui.state::<PhotosSession>();
    let album = session.album.get();
    let selecting = session.selecting.get();
    let memory = ui.state::<State>();
    memory.reconcile(vm.document_epoch(), album);
    let photos = vm.data().photos.clone();
    let body = if selecting || (ui.pivot.get() == 1 && album.is_some()) {
        // An album and its multi-select editor are separate pages. Keeping a
        // hidden native Pivot here would let a horizontal drag change the hub
        // despite the registry correctly denying shell-level paging.
        let (name, list, visible) = if selecting {
            ("PhotosSelectionList", &memory.selection, photos)
        } else {
            ("PhotosAlbumList", &memory.album, albums::visible(&vm, &ui))
        };
        let heading = if selecting {
            format!("{} selected", session.selection.get().len())
        } else {
            album
                .and_then(|id| {
                    albums::read(&vm)
                        .ok()?
                        .albums
                        .get(id)
                        .map(|a| a.name.clone())
                })
                .unwrap_or_else(|| "album".into())
        };
        rsx! {Grid {name:if selecting {"PhotosSelectionPage"} else {"PhotosAlbumPage"},row_definitions:"Auto,*",
            {title(&heading)}
            Border {Grid.row:1,{gallery(&vm, ui.clone(), name, visible, list.scroll.clone(), false)}}
        }}
    } else {
        let favorites = photos
            .iter()
            .filter(|photo| photo.favorite)
            .cloned()
            .collect();
        pivot_pages(
            "PhotosPivot",
            ui.pivot,
            vec![
                PivotPage::new(
                    "all",
                    gallery(
                        &vm,
                        ui.clone(),
                        "PhotosAllList",
                        photos,
                        memory.all.scroll.clone(),
                        false,
                    ),
                ),
                PivotPage::new("albums", albums::list(vm.clone(), ui.clone())),
                PivotPage::new(
                    "favorites",
                    gallery(
                        &vm,
                        ui.clone(),
                        "PhotosFavoritesList",
                        favorites,
                        memory.favorites.scroll.clone(),
                        true,
                    ),
                ),
            ],
        )
    };
    page("photos", body, commands(vm, ui))
}

fn gallery(
    vm: &PhoneViewModel,
    ui: Rc<Session>,
    name: &'static str,
    photos: Vec<Photo>,
    position: Rc<phone_controls::GroupedListState>,
    favorites: bool,
) -> Element {
    if photos.is_empty() {
        return scroll(empty(
            if favorites {
                "your favorites"
            } else {
                "your photos"
            },
            if favorites {
                "Open a photo and tap the heart to add it here."
            } else {
                "Add photos or take a picture to fill your Camera Roll."
            },
        ));
    }
    let edge = ((phone_size(vm).0 - 56.0) / 3.0).max(70.0);
    // Pane keys keep virtualized source hooks from being reassigned when a
    // reduced-motion pane replaces another in the same parent slot.
    border()
        .key(format!("{name}-{}", vm.document_epoch()))
        .child(photo_grid::view(name, photos, edge, ui, position))
        .into()
}

fn commands(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    let state = ui.state::<PhotosSession>();
    if state.selecting.get() {
        let save_vm = vm.clone();
        let save_ui = ui.clone();
        let cancel = ui.clone();
        return app_bar(
            vec![
                action(Icon::Check, "done", move || {
                    albums::save_selection(&save_vm, &save_ui)
                }),
                action(Icon::Close, "cancel", move || {
                    cancel.state::<PhotosSession>().selecting.set(false);
                    cancel
                        .state::<PhotosSession>()
                        .selection
                        .set(Default::default());
                }),
            ],
            false,
            vec![],
        );
    }
    let new_vm = vm.clone();
    let new_ui = ui.clone();
    let favorites = ui.clone();
    let mut secondary = vec![
        flat("new album", move || albums::create(&new_vm, &new_ui, None)),
        flat("select favorites", move || {
            favorites.pivot.set(2);
            favorites.menu.set(false);
        }),
    ];
    if let Some(id) = state.album.get().filter(|_| ui.pivot.get() == 1) {
        let (edit_vm, edit_ui) = (vm.clone(), ui.clone());
        let (rename_vm, rename_ui) = (vm.clone(), ui.clone());
        let (delete_vm, delete_ui) = (vm.clone(), ui.clone());
        secondary.push(flat("add or remove photos", move || {
            edit_ui.menu.set(false);
            albums::select(&edit_vm, &edit_ui, id);
        }));
        secondary.push(flat("rename album", move || {
            albums::rename(&rename_vm, &rename_ui, id)
        }));
        secondary.push(flat("delete album", move || {
            albums::delete(&delete_vm, &delete_ui, id)
        }));
    }
    let camera = vm.clone();
    let more = ui.clone();
    app_bar(
        vec![
            action(Icon::Plus, "add photos", move || {
                vm.request(HostRequest::ImportPhotos)
            }),
            action(Icon::Camera, "camera", move || {
                camera.navigate(Route::App(AppId::Camera))
            }),
            action(Icon::More, "more", move || {
                more.menu.update(|open| *open = !*open)
            }),
        ],
        ui.menu.get(),
        secondary,
    )
}

#[cfg(test)]
pub(crate) mod tests;

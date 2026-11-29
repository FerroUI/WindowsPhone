mod albums;
mod state;
pub use state::PhotosSession;
mod hub;
mod photo_grid;
use ferroui_base::layout::HorizontalAlignment as H;
use ferroui_view::prelude::*;
use phone_controls::{ApplicationBar, Icon, action, flat};
use phone_domain::{Action, Photo};
use phone_sdk::{common::content_page_with_app_bar, images, session::Session};
use phone_state::{HostRequest, PhoneViewModel};
use std::rc::Rc;

pub fn view(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    let photos = vm.data().photos.clone();
    if let Some(photo) = ui
        .selected
        .get()
        .and_then(|id| photos.iter().find(|p| p.id == id))
        .cloned()
    {
        if ui.state::<PhotosSession>().choosing_album.get() {
            return albums::chooser(vm, ui, photo.id);
        }
        return viewer(vm, ui, photo);
    }
    hub::view(vm, ui)
}

fn viewer(vm: Rc<PhoneViewModel>, ui: Rc<Session>, photo: Photo) -> Element {
    let favorite = vm.clone();
    let id = photo.id;
    let sharing = vm.clone();
    let source = photo.source.clone();
    let name = photo.name.clone();
    let remove_vm = vm.clone();
    let remove_ui = ui.clone();
    let removed_source = photo.source.clone();
    let more = ui.clone();
    let zoom = ui.state::<crate::PhotosSession>().zoom.get();
    let zoom_in = ui.clone();
    let zoom_out = ui.clone();
    let picture = viewer_image(photo.source.clone(), zoom);
    let previous = ui.clone();
    let next = ui.clone();
    let all = albums::visible(&vm, &ui)
        .iter()
        .map(|p| p.id)
        .collect::<Vec<_>>();
    let prev_ids = all.clone();
    let navigation = rsx! {Grid{column_definitions:"Auto,*,Auto",margin:(12.0,0.0),
        Border{width:44.0,{flat("‹",move||step(&previous,&prev_ids,id,-1))}}
        TextBlock{Grid.column:1,text:photo.name.clone(),font_size:15.0,horizontal_alignment:H::Center,vertical_alignment:ferroui_base::layout::VerticalAlignment::Center}
        Border{Grid.column:2,width:44.0,{flat("›",move||step(&next,&all,id,1))}}
    }};
    let album_ui = ui.clone();
    let rename_vm = vm.clone();
    let rename_ui = ui.clone();
    let mut secondary = vec![
        flat("add to album", move || {
            album_ui.menu.set(false);
            album_ui.state::<PhotosSession>().choosing_album.set(true);
        }),
        flat("rename photo", move || {
            albums::rename_photo(&rename_vm, &rename_ui, id)
        }),
        flat("zoom in", move || {
            zoom_in
                .state::<crate::PhotosSession>()
                .zoom
                .update(|z| *z = (*z + 0.5).min(3.0))
        }),
        flat("zoom out", move || {
            zoom_out
                .state::<crate::PhotosSession>()
                .zoom
                .update(|z| *z = (*z - 0.5).max(1.0))
        }),
        flat("delete", move || {
            let vm = remove_vm.clone();
            let ui = remove_ui.clone();
            let source = removed_source.clone();
            remove_ui.confirm(
                "Delete this photo?",
                Rc::new(move || {
                    if let Err(error) = albums::forget_photo(&vm, id) {
                        ui.form_error.set(error);
                        return;
                    }
                    vm.dispatch(Action::DeletePhoto(id));
                    if !vm.data().photos.iter().any(|photo| photo.source == source) {
                        images::forget(&source);
                        if source.starts_with("media:") {
                            vm.request(HostRequest::DeleteMedia {
                                source: source.clone(),
                            });
                        }
                    }
                    ui.selected.set(None);
                    ui.dialog.set(None);
                }),
            );
        }),
    ];
    if let Some(album) = ui
        .state::<PhotosSession>()
        .album
        .get()
        .filter(|_| ui.pivot.get() == 1)
    {
        let remove_vm = vm.clone();
        let close = ui.clone();
        secondary.push(flat("remove from album", move || {
            albums::remove_photo(&remove_vm, album, id);
            close.selected.set(None);
            close.menu.set(false);
        }));
    }
    content_page_with_app_bar(
        rsx! {Grid{name:"PhotosViewer",row_definitions:"Auto,*",{navigation}
            Border{Grid.row:1,{picture}}
        }},
        ApplicationBar::new(
            vec![
                action(
                    Icon::Heart,
                    if photo.favorite {
                        "remove favorite"
                    } else {
                        "favorite"
                    },
                    move || favorite.dispatch(Action::ToggleFavoritePhoto(id)),
                ),
                action(Icon::Share, "share", move || {
                    sharing.request(HostRequest::Share {
                        title: name.clone(),
                        text: name.clone(),
                        url: source.clone(),
                    })
                }),
                action(Icon::More, "more", move || more.menu.update(|v| *v = !*v)),
            ],
            ui.menu.get(),
            secondary,
        )
        .with_background_opacity(0.5),
    )
}

/// Zoom derives from the arranged image aperture. This includes the actual
/// shell tray/navigation rails, caption and command placement in each rotation.
fn viewer_image(source: String, zoom: f64) -> Element {
    rerender(move || -> Element {
        let aperture = use_signal(ferroui_base::Size::default);
        let size = aperture.get();
        let picture = if zoom > 1.0 {
            scroll_viewer()
                .name("PhotosZoomScroll")
                .horizontal_scroll_bar_visibility(
                    ferroui_controls::primitives::ScrollBarVisibility::Hidden,
                )
                .vertical_scroll_bar_visibility(
                    ferroui_controls::primitives::ScrollBarVisibility::Hidden,
                )
                .child(
                    border()
                        .name("PhotosZoomContent")
                        .width(size.width * zoom)
                        .height(size.height * zoom)
                        .child(images::photo_fit(&source)),
                )
                .into()
        } else {
            images::photo_fit(&source)
        };
        grid()
            .name("PhotosViewerImage")
            .background("Black")
            .clip_to_bounds(true)
            .on_size_changed(move |event| {
                let size = event.new_size();
                if size.width.is_finite()
                    && size.height.is_finite()
                    && size.width > 0.0
                    && size.height > 0.0
                    && aperture.get_untracked() != size
                {
                    aperture.set(size);
                }
            })
            .child(picture)
            .into()
    })
}

fn step(ui: &Session, ids: &[u64], current: u64, direction: isize) {
    if ids.is_empty() {
        return;
    }
    let index = ids
        .iter()
        .position(|id| *id == current)
        .map(|index| (index as isize + direction).rem_euclid(ids.len() as isize) as usize)
        .unwrap_or(if direction < 0 { ids.len() - 1 } else { 0 });
    ui.state::<crate::PhotosSession>().zoom.set(1.0);
    ui.selected.set(Some(ids[index]));
}

mod registration;
pub use registration::registration;

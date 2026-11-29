mod native;
mod search;
mod sticky;
#[cfg(test)]
mod tests;

pub(crate) use native::{
    dismiss as dismiss_native, has_overlay as has_native_overlay, reset as reset_native,
};
pub(crate) use search::{
    dismiss as dismiss_search, is_active as search_active, reset as reset_search,
};

pub(crate) use sticky::AppListState;

use crate::{common, session::Session};
use ferroui_base::layout::{HorizontalAlignment as H, VerticalAlignment as V};
use ferroui_base::media::FontWeight;
use ferroui_controls::primitives::ScrollBarVisibility;
use ferroui_view::prelude::*;
use phone_controls::icon;
use phone_state::PhoneViewModel;
use std::{cell::Cell, collections::BTreeMap, rc::Rc};

pub fn view(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    view_with_refresh(vm, ui, true)
}

/// The caller supplies an isolated model/session for a noninteractive image.
/// Rendering the catalog must not start a native enumeration request.
pub(crate) fn preview(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    view_with_refresh(vm, ui, false)
}

fn view_with_refresh(vm: Rc<PhoneViewModel>, ui: Rc<Session>, refresh_on_load: bool) -> Element {
    if vm
        .platform_state()
        .supports(phone_host::platform::HostFeature::InstalledApps)
    {
        return native::view(vm, ui, refresh_on_load);
    }
    let searching = search::is_active(&ui);
    let mode = if searching {
        "shared-app-search"
    } else {
        "shared-app-catalog"
    };
    rsx! {Border {key:mode,{rerender(move || shared_content(vm.clone(),ui.clone(),searching))}}}
}

fn shared_content(vm: Rc<PhoneViewModel>, ui: Rc<Session>, searching: bool) -> Element {
    let query = if searching {
        ui.query.get()
    } else {
        String::new()
    };
    let normalized = query.trim().to_lowercase();
    let installed = vm.data().installed.clone();
    let apps = ui.app_manifests().into_iter().filter(|app| {
        app.listed
            && app.builtin.map_or_else(
                || vm.extension_enabled(app.id),
                |id| installed.contains(&id),
            )
            && app.title.to_lowercase().contains(&normalized)
    });
    let mut groups: BTreeMap<char, Vec<phone_sdk::AppManifest>> = BTreeMap::new();
    for app in apps {
        groups
            .entry(
                app.title
                    .chars()
                    .next()
                    .filter(|letter| letter.is_ascii_alphabetic())
                    .map(|letter| letter.to_ascii_lowercase())
                    .unwrap_or('#'),
            )
            .or_default()
            .push(app);
    }
    ui.state::<crate::app_list::AppListState>().prepare(format!(
        "{searching}:{normalized}:{:?}",
        groups
            .iter()
            .map(|(key, value)| (key, value.iter().map(|app| app.id).collect::<Vec<_>>()))
            .collect::<Vec<_>>()
    ));
    let mut rows = Vec::<Element>::new();
    for (letter, mut apps) in groups.clone() {
        apps.sort_by_key(|a| a.title.to_lowercase());
        let alphabet = ui.clone();
        if !searching {
            rows.push(rsx!{Button{name:format!("AppGroup-{letter}"),class:"phone-flat",width:42.0,height:sticky::HEADER_HEIGHT,horizontal_alignment:H::Left,margin:(0.0,10.0,0.0,8.0),automation_properties_name:format!("Jump to letter {letter}"),on_click:move |_|alphabet.alphabet.set(true),
            Border{width:32.0,height:32.0,border_brush:common::accent(&vm).as_str(),border_thickness:2.0,
                TextBlock{text:letter.to_string(),font_size:23.0,foreground:common::accent(&vm).as_str(),horizontal_alignment:H::Center,vertical_alignment:V::Center}}
        }});
        }
        for app in apps {
            let open_vm = vm.clone();
            let open_ui = ui.clone();
            let pin_vm = vm.clone();
            let pin_ui = ui.clone();
            let label = app.title;
            rows.push(rsx!{Button{name:format!("App-{}",app.builtin.map(|id|id.icon()).unwrap_or(app.id)),class:"phone-flat",height:59.0,horizontal_alignment:H::Stretch,horizontal_content_alignment:H::Stretch,
                automation_properties_name:label,on_click:move |_|if let Some(id)=app.builtin {open_ui.open_app(&open_vm,id)} else {open_ui.folder.set(None);open_ui.edit_tile.set(None);open_ui.switcher_open.set(false);open_vm.resume_extension(app.id)},
                on_context_requested:move |event|{let vm=pin_vm.clone();pin_ui.confirm(&format!("pin {label} to start?"),Rc::new(move||{if let Some(id)=app.builtin {vm.pin(id);vm.home();} else {match vm.pin_app(app.id,"",label) {Ok(())=>vm.home(),Err(error)=>vm.set_status(error)}}}));event.set_handled(true);},
                Grid{column_definitions:"45,*",column_spacing:14.0,
                    {app_square(&app,&common::accent(&vm))}
                    TextBlock{Grid.column:1,text:label,font_size:26.0,font_weight:FontWeight::Light,vertical_alignment:V::Center}
                }
            }});
        }
    }
    if groups.is_empty() {
        rows.push(common::empty("no results", "Try a different app name."));
    }
    let scroll_node = if searching {
        ui.state::<search::State>().scroll
    } else {
        ui.app_scroll
    };
    let scroll_key = if searching { "apps-search" } else { "apps" };
    let initial_offset = use_hook(|| ui.scrolls.borrow().get(scroll_key).copied().unwrap_or(0.0));
    let loaded = use_hook(|| Rc::new(Cell::new(false)));
    let observed_loaded = loaded.clone();
    let remember = ui.clone();
    let restore = ui.clone();
    let header = search::header(vm.clone(), ui.clone());
    let scroll = rsx! {ScrollViewer{Grid.row:1,name:"AppsScroll",key:scroll_key,node_ref:scroll_node,horizontal_scroll_bar_visibility:ScrollBarVisibility::Disabled,vertical_scroll_bar_visibility:ScrollBarVisibility::Hidden,
        on_scroll_changed:move |event|if let Some(scroll)=event.source().and_then(|s|s.cast::<ScrollViewer>()){
            if observed_loaded.get() {remember.scrolls.borrow_mut().insert(scroll_key.into(),scroll.offset().y);}
            remember.state::<crate::app_list::AppListState>().update(&scroll,event.extent_delta().y!=0.0||event.viewport_delta()!=ferroui_base::Vector::default());
        },
        on_loaded:move |event|if let Some(scroll)=event.source().and_then(|s|s.cast::<ScrollViewer>()){
            loaded.set(true);
            scroll.set_offset(ferroui_base::Vector::new(0.0,initial_offset));
            restore.scrolls.borrow_mut().insert(scroll_key.into(),scroll.offset().y);
            restore.state::<crate::app_list::AppListState>().update(&scroll,true);
        },
        StackPanel{spacing:0.0,margin:(14.0,0.0,12.0,24.0),for row in rows{{row}}}
    }};
    let mut overlays = Vec::<Element>::new();
    if !searching {
        if let Some(letter) = ui.state::<crate::app_list::AppListState>().letter.get() {
            let alphabet = ui.clone();
            overlays.push(rsx!{Grid{Grid.row:1,clip_to_bounds:true,
              Grid{height:sticky::HEADER_HEIGHT,vertical_alignment:V::Top,
                render_transform:Some(ui.state::<crate::app_list::AppListState>().transform.clone().into()),
                Border{background:common::bg(&vm).as_str(),is_hit_test_visible:false},
                Button{name:"AppStickyGroup",class:"phone-flat",width:42.0,height:sticky::HEADER_HEIGHT,horizontal_alignment:H::Left,margin:(14.0,0.0,0.0,0.0),automation_properties_name:format!("Jump to letter {letter}"),
                    on_click:move|_|alphabet.alphabet.set(true),
                    Border{width:32.0,height:32.0,border_brush:common::accent(&vm).as_str(),border_thickness:2.0,
                        TextBlock{text:letter.to_string(),font_size:23.0,foreground:common::accent(&vm).as_str(),horizontal_alignment:H::Center,vertical_alignment:V::Center}}
                }
              }
            }});
        }
    }
    let content = rsx! {Grid{name:"AppsRoot",row_definitions:"Auto,*",{header}{scroll}for overlay in overlays{{overlay}}}};
    let content = phone_controls::scroll_indicators_scoped(
        "Apps",
        vm.document_epoch(),
        Some("AppsScroll"),
        content,
    );
    let mut layers = vec![content];
    if !searching && ui.alphabet.get() {
        let cell = ((crate::shell::phone_size(&vm).0 - 40.0) / 4.0 - 10.0).max(44.0);
        let mut cells = Vec::<Element>::new();
        for letter in "#abcdefghijklmnopqrstuvwxyz".chars() {
            let palette = phone_controls::palette();
            let enabled = groups.contains_key(&letter);
            let jump = ui.clone();
            cells.push(rsx!{Button{name:format!("AppJump-{letter}"),class:"phone-flat",height:cell,margin:5.0,is_enabled:enabled,opacity:1.0,automation_properties_name:format!("Jump to {letter}"),background:if enabled{palette.accent.as_str()}else{palette.subtle},horizontal_alignment:H::Stretch,vertical_alignment:V::Stretch,horizontal_content_alignment:H::Center,vertical_content_alignment:V::Center,
                on_click:move |_|{jump.alphabet.set(false);if let Some(scroll)=scroll_node.get_untracked(){jump.state::<crate::app_list::AppListState>().jump(&scroll,letter);}},
                TextBlock{text:letter.to_string(),font_size:37.0,font_weight:FontWeight::Light,foreground:if enabled{"White"}else{palette.secondary}}
            }});
        }
        let alphabet = rsx! {UniformGrid{columns:4,margin:(20.0,24.0),horizontal_alignment:H::Stretch,
            for cell in cells{{cell}}
        }};
        layers.push(rsx! {Border{background:common::bg(&vm).as_str(),{common::scroll(alphabet)}}});
    }
    // Keep the catalog's parent chain stable while an alphabet overlay opens.
    rsx! {Grid{for layer in layers{{layer}}}}
}

fn app_square(app: &phone_sdk::AppManifest, accent: &str) -> Element {
    if let Some(id) = app.builtin {
        return common::app_square(id, 45.0, accent);
    }
    rsx! {Border { width:45.0,height:45.0,background:if app.accent.is_empty(){accent}else{app.accent},
        {icon(app.icon,25.0,"White")}
    }}
}

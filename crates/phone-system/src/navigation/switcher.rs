use crate::{common, session::Session};
use ferroui_base::layout::{HorizontalAlignment as H, Orientation, VerticalAlignment as V};
use ferroui_base::media::{Color, Stretch, TextTrimming, TextWrapping};
use ferroui_base::{Vector, WeakRef};
use ferroui_controls::primitives::{ScrollBarVisibility, SnapPointsAlignment, SnapPointsType};
use ferroui_controls::{Control, ScrollViewer};
use ferroui_view::prelude::*;
use phone_controls::{icon, Icon};
use phone_domain::Route;
use phone_sdk::AppManifest;
use phone_state::{PhoneViewModel, RecentApp};
use std::{cell::RefCell, rc::Rc};

mod gesture;
mod layout;
#[cfg(test)]
mod tests;

#[derive(Default)]
struct SwitcherState {
    scroll: RefCell<Option<WeakRef<ScrollViewer>>>,
}

pub fn view(vm: Rc<PhoneViewModel>, ui: Rc<Session>, overlay: bool) -> Element {
    let (screen_width, screen_height, _) = crate::shell::phone_size(&vm);
    let layout = layout::CardLayout::new(screen_width, screen_height);
    let registry = ui.registry();
    let mut apps = vm
        .recent_entries()
        .into_iter()
        .rev()
        .filter_map(|entry| match entry {
            RecentApp::Builtin(app) => registry.for_route(&Route::App(app)),
            RecentApp::Extension(id) => registry.by_id(&id),
        })
        .map(|registration| registration.manifest)
        .collect::<Vec<_>>();
    // The model journals applications, not separate visits to Start. Present
    // one non-closeable Start card, with the currently visible surface last.
    let on_start = matches!(vm.route(), Route::Start | Route::Apps | Route::Folder(_));
    let active = registry.for_route(&vm.route()).map(|app| app.manifest.id);
    if let Some(index) = apps.iter().position(|app| Some(app.id) == active) {
        let current = apps.remove(index);
        apps.push(current);
    }
    let card_count = apps.len() + 1;
    let mut cards = stack_panel()
        .name("AppSwitcherCards")
        .orientation(Orientation::Horizontal)
        .spacing(layout.spacing)
        .vertical_alignment(V::Center)
        // Native StackPanel snap points are child coordinates. Real gutters
        // inside that coordinate space keep every card's center exact; outer
        // margins would shift all snap targets by half the viewport gap.
        .child(
            rsx! {Border{width:layout.gutter-layout.spacing,height:1.0,is_hit_test_visible:false}},
        );
    if !on_start {
        cards = cards.child(start_card(vm.clone(), ui.clone(), layout));
    }
    for app in apps {
        cards = cards.child(card(vm.clone(), ui.clone(), app, layout));
    }
    if on_start {
        cards = cards.child(start_card(vm.clone(), ui.clone(), layout));
    }
    cards = cards.child(
        rsx! {Border{width:layout.gutter-layout.spacing,height:1.0,is_hit_test_visible:false}},
    );
    let state = ui.state::<SwitcherState>();
    let background = background(&vm);
    let initial_offset = (card_count - 1) as f64 * (layout.width + layout.spacing);
    rsx! {Grid{name:"AppSwitcher",background:background.as_str(),clip_to_bounds:true,row_definitions:if overlay{"26,*"}else{"0,*"},
        automation_properties_name:"Recent apps",
        if overlay {{crate::navigation::status_with_color(vm.clone(),ui.clone(),"White")}}
        ScrollViewer{name:"AppSwitcherScroll",Grid.row:1,focusable:true,
            horizontal_scroll_bar_visibility:ScrollBarVisibility::Hidden,
            vertical_scroll_bar_visibility:ScrollBarVisibility::Disabled,
            horizontal_snap_points_type:SnapPointsType::MandatorySingle,
            horizontal_snap_points_alignment:SnapPointsAlignment::Center,
            horizontal_content_alignment:H::Left,vertical_content_alignment:V::Center,
            with:move |scroll|{*state.scroll.borrow_mut()=Some(scroll.downgrade());},
            on_loaded:move |event|if let Some(scroll)=event.source().and_then(|source|source.cast::<ScrollViewer>()){
                scroll.set_offset(Vector::new(initial_offset,0.0));
                scroll.focus();
            },
            {cards}
        }
    }}
}

fn background(vm: &PhoneViewModel) -> String {
    if vm.data().settings.high_contrast {
        return "Black".into();
    }
    // This shade follows the reference capture; it is an adaptation rather
    // than a recovered private OS brush resource.
    let color = Color::parse(&common::accent(vm)).unwrap_or(Color::from_rgb(0, 80, 239));
    format!(
        "#{:02X}{:02X}{:02X}",
        color.r as u16 * 7 / 10,
        color.g as u16 * 7 / 10,
        color.b as u16 * 7 / 10
    )
}

fn content(
    preview: Option<crate::previews::Preview>,
    name: String,
    title: &str,
    glyph: Icon,
    color: &str,
    height: f64,
) -> Element {
    match preview {
        Some(preview) => {
            rsx! {Image{name:name,source:Some(preview.image),stretch:Stretch::Uniform,is_hit_test_visible:false}}
        }
        None => rsx! {Border{background:color,
            StackPanel{vertical_alignment:V::Center,spacing:16.0,
                {icon(glyph,(height*0.24).clamp(24.0,78.0),"White")},
                if height > 180.0 {TextBlock{text:title.to_lowercase(),font_size:28.0,foreground:"White",margin:(16.0,0.0),text_wrapping:TextWrapping::Wrap}}
            }
        }},
    }
}

fn caption(title: &str, glyph: Icon, color: &str, id: &str) -> Element {
    rsx! {Grid{name:format!("AppCaption-{id}"),column_definitions:"30,*",column_spacing:8.0,height:38.0,
        Border{width:30.0,height:30.0,background:color,vertical_alignment:V::Center,{icon(glyph,20.0,"White")}}
        TextBlock{Grid.column:1,text:title,font_size:18.0,foreground:"White",vertical_alignment:V::Center,
            text_trimming:<dyn TextTrimming>::character_ellipsis(),max_lines:1}
    }}
}

fn start_card(vm: Rc<PhoneViewModel>, ui: Rc<Session>, layout: layout::CardLayout) -> Element {
    let color = common::accent(&vm);
    let preview = content(
        ui.state::<crate::previews::PreviewCache>().start(),
        "AppPreview-Start".into(),
        "Start",
        Icon::Windows,
        &color,
        layout.height,
    );
    rsx! {StackPanel{name:"AppCard-Start",key:"switcher-start",width:layout.width,spacing:8.0,
        with:|card|gesture::attach(&card.clone().upcast::<Control>(),None),
        Border{height:44.0,is_hit_test_visible:false}
        Button{name:"AppResume-Start",class:"phone-flat",height:layout.height,min_height:0.0,padding:0.0,
            horizontal_content_alignment:H::Stretch,vertical_content_alignment:V::Stretch,
            automation_properties_name:"Switch to Start",on_click:move |_|{ui.switcher_open.set(false);crate::home(&vm);},
            Border{background:"Black",clip_to_bounds:true,{preview}}
        }
        {caption("Start",Icon::Windows,&color,"Start")}
    }}
}

fn card(
    vm: Rc<PhoneViewModel>,
    ui: Rc<Session>,
    app: AppManifest,
    layout: layout::CardLayout,
) -> Element {
    let color = if app.accent.is_empty() {
        common::accent(&vm)
    } else {
        app.accent.into()
    };
    let identity = identity(app);
    let preview = content(
        ui.state::<crate::previews::PreviewCache>().get(&identity),
        format!(
            "AppPreview-{}",
            app.builtin.map(|id| id.icon()).unwrap_or(app.id)
        ),
        app.title,
        app.icon,
        &color,
        layout.height,
    );
    let close_vm = vm.clone();
    let close_ui = ui.clone();
    let drag_vm = vm.clone();
    let drag_ui = ui.clone();
    rsx! {StackPanel{name:format!("AppCard-{}",app.id),key:format!("switcher-app-{}",app.id),width:layout.width,spacing:8.0,
        with:move |card|{
            let vm=drag_vm.clone();let ui=drag_ui.clone();
            gesture::attach(&card.clone().upcast::<Control>(),Some(Rc::new(move ||close(&vm,&ui,app))));
        },
        Button{name:format!("AppClose-{}",app.id),class:"phone-flat",width:44.0,height:44.0,padding:0.0,
            horizontal_alignment:H::Right,horizontal_content_alignment:H::Center,vertical_content_alignment:V::Center,
            automation_properties_name:format!("Close {}",app.title),on_click:move |_|close(&close_vm,&close_ui,app),
            Border{width:28.0,height:28.0,border_brush:"White",border_thickness:2.0,corner_radius:14.0,
                {icon(Icon::Close,13.0,"White")}}
        }
        Button{name:format!("AppResume-{}",app.id),class:"phone-flat",height:layout.height,min_height:0.0,padding:0.0,
            horizontal_content_alignment:H::Stretch,vertical_content_alignment:V::Stretch,
            automation_properties_name:format!("Switch to {}",app.title),on_click:move |_|{
                if let Some(id)=app.builtin {ui.open_app(&vm,id);} else {
                    ui.folder.set(None);ui.edit_tile.set(None);ui.switcher_open.set(false);vm.resume_extension(app.id);
                }
            },Border{background:"Black",clip_to_bounds:true,{preview}}
        }
        {caption(app.title,app.icon,&color,app.id)}
    }}
}

fn identity(app: AppManifest) -> RecentApp {
    app.builtin
        .map(RecentApp::Builtin)
        .unwrap_or_else(|| RecentApp::Extension(app.id.into()))
}

fn close(vm: &Rc<PhoneViewModel>, ui: &Rc<Session>, app: AppManifest) {
    let identity = identity(app);
    if !vm.recent_entries().contains(&identity) {
        return;
    }
    // Move focus before removing the active card; X and swipe share one path.
    if let Some(scroll) = ui
        .state::<SwitcherState>()
        .scroll
        .borrow()
        .as_ref()
        .and_then(WeakRef::upgrade)
    {
        scroll.focus();
    }
    let active = ui
        .registry()
        .for_route(&vm.route())
        .is_some_and(|current| current.manifest.id == app.id);
    ui.registry().close(vm, ui, app.id);
    if active {
        ui.selected.set(None);
        ui.pivot.set(0);
    }
    let key = app.builtin.map(|id| id.label()).unwrap_or(app.id);
    ui.app_selections.borrow_mut().remove(key);
    ui.app_pivots.borrow_mut().remove(key);
    ui.state::<crate::previews::PreviewCache>()
        .remove(&identity);
    if let Some(id) = app.builtin {
        vm.close_app(id);
    } else {
        vm.close_extension(app.id);
    }
}

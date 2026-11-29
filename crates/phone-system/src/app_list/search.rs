//! The alphabetical catalog and its transient search have separate lifetimes.
//! Opening search must not overwrite the catalog's measured scroll position.
use crate::{common, session::Session};
use ferroui_base::layout::{HorizontalAlignment as H, VerticalAlignment as V};
use ferroui_view::prelude::*;
use phone_controls::{icon, Icon};
use phone_domain::Route;
use phone_state::PhoneViewModel;
use std::{cell::Cell, rc::Rc};

pub(super) struct State {
    active: Signal<bool>,
    restore_focus: Cell<bool>,
    pub scroll: NodeRef<ScrollViewer>,
    editor: NodeRef<TextBox>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            active: signal(false),
            restore_focus: Cell::new(false),
            scroll: NodeRef::new(),
            editor: NodeRef::new(),
        }
    }
}

pub(crate) fn is_active(ui: &Session) -> bool {
    ui.state::<State>().active.get()
}

pub(super) fn begin(ui: &Session) {
    batch(|| {
        ui.alphabet.set(false);
        ui.query.set(String::new());
        ui.scrolls.borrow_mut().remove("apps-search");
        super::native::reset_search(ui);
        let state = ui.state::<State>();
        state.restore_focus.set(false);
        state.active.set(true);
    });
}

/// Back closes search even when its query has already been cleared. The
/// alphabet/held-app overlays are dismissed earlier by the shell dispatcher.
pub(crate) fn dismiss(vm: &PhoneViewModel, ui: &Session) -> bool {
    let state = ui.state::<State>();
    if vm.route() != Route::Apps || !state.active.get_untracked() {
        return false;
    }
    batch(|| {
        state.restore_focus.set(true);
        state.active.set(false);
        ui.query.set(String::new());
    });
    true
}

/// Route changes and privacy teardown do not return keyboard focus to an
/// outgoing catalog. Stored browsing positions survive ordinary navigation.
pub(crate) fn reset(ui: &Session) {
    let state = ui.state::<State>();
    state.restore_focus.set(false);
    state.active.set(false);
}

fn may_focus(vm: &PhoneViewModel, ui: &Session, epoch: u64, searching: bool) -> bool {
    vm.document_epoch() == epoch
        && vm.route() == Route::Apps
        && is_active(ui) == searching
        && !ui.locked.get_untracked()
        && !ui.notification_open.get_untracked()
        && !ui.switcher_open.get_untracked()
        && ui.dialog.get_untracked().is_none()
        && !super::native::has_overlay(ui)
}

pub(super) fn header(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    let state = ui.state::<State>();
    let epoch = vm.document_epoch();
    if state.active.get() {
        let clear = ui.clone();
        let focus_vm = vm.clone();
        let focus_ui = ui.clone();
        let changed = ui.clone();
        let enabled = !ui.query.get().is_empty();
        return rsx! {Grid {name:"AppSearchHeader",column_definitions:"*,44",margin:(14.0,12.0,14.0,8.0),
            TextBox {name:"AppSearch",class:"phone-input",node_ref:state.editor,text:ui.query.two_way(),placeholder_text:"search",automation_properties_name:"Search apps",font_size:21.0,min_height:43.0,
                on_text_changed:move |_| {
                    if let Some(scroll)=changed.state::<State>().scroll.get_untracked() {
                        scroll.set_offset(ferroui_base::Vector::default());
                    }
                },
                on_loaded:move |event|if may_focus(&focus_vm,&focus_ui,epoch,true) {
                    if let Some(editor)=event.source().and_then(|source|source.cast::<TextBox>()) {editor.focus();}
                }
            }
            Button {Grid.column:1,name:"AppSearchClear",class:"phone-flat",is_enabled:enabled,min_height:43.0,
                automation_properties_name:"Clear app search",on_click:move |_| {
                    clear.query.set(String::new());
                    if let Some(editor)=clear.state::<State>().editor.get_untracked() {editor.focus();}
                },
                {icon(Icon::Close,17.0,&common::fg(&vm))}
            }
        }};
    }
    let open = ui.clone();
    let focus_vm = vm.clone();
    let focus_ui = ui.clone();
    rsx! {Grid {name:"AppCatalogHeader",height:43.0,margin:(14.0,12.0,14.0,8.0),
        Button {name:"AppSearchOpen",class:"phone-flat",width:44.0,height:43.0,horizontal_alignment:H::Left,
            automation_properties_name:"Search apps",on_click:move |_|begin(&open),
            on_loaded:move |event|if focus_ui.state::<State>().restore_focus.replace(false)
                && may_focus(&focus_vm,&focus_ui,epoch,false) {
                if let Some(button)=event.source().and_then(|source|source.cast::<Button>()) {button.focus();}
            },
            Border {width:32.0,height:32.0,corner_radius:16.0,border_brush:common::fg(&vm).as_str(),border_thickness:2.0,
                horizontal_alignment:H::Center,vertical_alignment:V::Center,
                {icon(Icon::Search,17.0,&common::fg(&vm))}
            }
        }
    }}
}

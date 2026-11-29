//! Compact shared playback chrome. Its commands remain bound to the displayed
//! source while the host is acknowledging a transport or library change.
use super::*;
use ferroui_base::media::TextTrimming;

pub(super) fn view(vm: Rc<PhoneViewModel>, ui: Rc<Session>) -> Element {
    let Some(current) = phone_sdk::media::now_playing(&vm, &ui) else {
        return Element::Empty;
    };
    let can_open =
        current.can_open_player() && !ui.locked.get() && vm.route() != phone_domain::Route::Lock;
    let metadata = rsx! {StackPanel{spacing:2.0,vertical_alignment:V::Center,
        TextBlock{name:"VolumeTrackTitle",text:current.title.clone(),font_size:21.0,
            foreground:"White",text_trimming:<dyn TextTrimming>::character_ellipsis()},
        if !current.artist.trim().is_empty() {TextBlock{name:"VolumeTrackArtist",
            text:current.artist.clone(),font_size:16.0,foreground:"White",
            text_trimming:<dyn TextTrimming>::character_ellipsis()}}
    }};
    let label = format!(
        "Open now playing: {}{}{}",
        current.title,
        if current.artist.is_empty() {
            ""
        } else {
            " — "
        },
        current.artist
    );
    let open_vm = vm.clone();
    let open_ui = ui.clone();
    let open_item = current.clone();
    let metadata = if can_open {
        rsx! {Button{name:"VolumeNowPlaying",class:"phone-flat",padding:(0.0,4.0),
        horizontal_content_alignment:H::Stretch,automation_properties_name:label,
        on_click:move |_|{
            if open_ui.locked.get_untracked() || open_vm.route()==phone_domain::Route::Lock {return;}
            if open_item.open_player(&open_vm,&open_ui) {
                open_ui.state::<HardwareState>().close();
                open_ui.notification_open.set(false);
                open_ui.notification_peek.set(false);
                open_ui.switcher_open.set(false);
                open_ui.menu.set(false);
            }
        },{metadata}}}
    } else {
        rsx! {Border{padding:(0.0,4.0),{metadata}}}
    };
    let mut commands = grid().column_definitions("*,*,*").column_spacing(8.0);
    for (index, (action, label, kind, enabled)) in [
        (
            "previous",
            "Previous track",
            Icon::Previous,
            current.can_previous,
        ),
        (
            "toggle",
            if current.playing {
                "Pause playback"
            } else {
                "Resume playback"
            },
            if current.playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            true,
        ),
        ("next", "Next track", Icon::Next, current.can_next),
    ]
    .into_iter()
    .enumerate()
    {
        let model = vm.clone();
        let session = ui.clone();
        let item = current.clone();
        commands = commands.child(rsx! {Button{Grid.column:index as i32,
            name:format!("VolumeTransport-{action}"),class:"phone-flat",height:48.0,
            min_width:44.0,padding:0.0,is_enabled:enabled,automation_properties_name:label,
            on_click:move |_|{item.transport(&model,&session,action);
                session.state::<HardwareState>().touch(model.now());},
            {icon(kind,28.0,"White")}
        }});
    }
    rsx! {Grid{name:"VolumePlayer",row_definitions:"Auto,Auto",margin:(0.0,4.0,0.0,0.0),
        {metadata}
        Border{Grid.row:1,{commands}}
    }}
}

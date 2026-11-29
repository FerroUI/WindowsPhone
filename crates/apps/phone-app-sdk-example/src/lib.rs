//! Independently registered FerroUI phone application.
use phone_sdk::prelude::*;
use serde::{Deserialize, Serialize};

pub const APP_ID: &str = "example.sdk-counter";
const TITLE: &str = "SDK counter";

#[derive(Serialize, Deserialize)]
struct SavedState {
    schema: u32,
    count: u64,
}
impl Default for SavedState {
    fn default() -> Self {
        Self {
            schema: 1,
            count: 0,
        }
    }
}

struct BarDemoState {
    opacity: Signal<f64>,
    mode: Signal<ApplicationBarMode>,
}

impl Default for BarDemoState {
    fn default() -> Self {
        Self {
            opacity: signal(1.0),
            mode: signal(ApplicationBarMode::Default),
        }
    }
}

pub fn registration() -> AppRegistration {
    AppRegistration::new(
        AppManifest::new(APP_ID, TITLE, Icon::Note).category(AppCategory::Utility),
        view,
    )
    .with_supported_orientations(PageOrientations::PortraitOrLandscape)
    .with_reset(|session| {
        let demo = session.state::<BarDemoState>();
        batch(|| {
            demo.opacity.set(1.0);
            demo.mode.set(ApplicationBarMode::Default);
        });
    })
}

fn view(cx: AppContext) -> Element {
    let storage = cx.storage();
    let saved = match storage.read::<SavedState>() {
        Ok(saved) if saved.schema == 1 => saved,
        Ok(_) => return empty(TITLE, "This saved data version is not supported."),
        Err(error) => return empty(TITLE, &error),
    };
    let demo = cx.session.state::<BarDemoState>();
    let opacity = demo.opacity.get();
    let mode = demo.mode.get();
    let opacity_name = if opacity == 1.0 {
        "opaque"
    } else if opacity == 0.0 {
        "transparent"
    } else {
        "translucent"
    };
    let mode_name = if mode == ApplicationBarMode::Minimized {
        "minimized"
    } else {
        "default"
    };
    let body = rsx! { Grid {row_definitions:"*,96",
        ScrollViewer {name:"SdkCounterScroll",
            StackPanel { margin:20.0, spacing:18.0,
                {title(TITLE)}
                {text(&saved.count.to_string(),72.0)}
                {muted("This value belongs to this application's persistent namespace.",18.0)}
                {text(&format!("{opacity_name} · {mode_name}"),26.0)}
                {muted("Use + to increment. Open the application bar to change its background or size, then rotate the phone to compare its side rail.",18.0)}
            }
        }
        Border {name:"SdkBarBackdrop",Grid.row:1,background:"#146A81",
            Grid {column_definitions:"*,*,*",
                Border {background:"#146A81"}
                Border {Grid.column:1,background:"#235E98"}
                Border {Grid.column:2,background:"#694E9B"}
            }
        }
    }};
    let increment = cx.clone();
    let opaque = demo.opacity;
    let translucent = demo.opacity;
    let transparent = demo.opacity;
    let mode_state = demo.mode;
    let bar = ApplicationBar::new(
        vec![action(Icon::Plus, "increment", move || {
            increment_counter(&increment)
        })],
        cx.session.menu.get(),
        vec![
            app_bar_menu_item("Opaque bar", move || opaque.set(1.0)),
            app_bar_menu_item("Translucent bar", move || translucent.set(0.5)),
            app_bar_menu_item("Transparent bar", move || transparent.set(0.0)),
            app_bar_menu_item(
                if mode == ApplicationBarMode::Minimized {
                    "show icon bar"
                } else {
                    "minimize bar"
                },
                move || {
                    mode_state.set(
                        if mode_state.get_untracked() == ApplicationBarMode::Minimized {
                            ApplicationBarMode::Default
                        } else {
                            ApplicationBarMode::Minimized
                        },
                    );
                },
            ),
        ],
    )
    .with_mode(mode)
    .with_background_opacity(opacity);
    page_with_app_bar(TITLE, body, bar)
}

fn increment_counter(cx: &AppContext) {
    let storage = cx.storage();
    let result = (|| {
        let mut saved = storage.read::<SavedState>()?;
        if saved.schema != 1 {
            return Err("Unsupported saved data version.".into());
        }
        saved.count = saved
            .count
            .checked_add(1)
            .ok_or("The counter is at its maximum.")?;
        storage.write(&saved)
    })();
    if let Err(error) = result {
        cx.vm.set_status(error);
    }
}

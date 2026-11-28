//! The command controls keep one parent structure in both orientations. Only
//! Grid coordinates and extents change, so a rotation never invokes/replaces a
//! command or abandons its native keyboard focus.
use super::*;
use crate::ApplicationBarPlacement;
use ferroui_base::{FerroProperty, Thickness};
use ferroui_controls::primitives::TemplatedControl;
use ferroui_view::element::ControlElement;

// Microsoft specifies the collapsed rail, but not these landscape overlay
// dimensions. The bounded caption/menu lanes are explicit layout adaptations.

pub(super) fn surface_width(
    placement: ApplicationBarPlacement,
    expanded: bool,
    has_menu: bool,
) -> f64 {
    if !placement.is_landscape() {
        return f64::NAN;
    }
    crate::APP_BAR_HEIGHT
        + if expanded {
            crate::tokens::landscape_app_caption_width()
        } else {
            0.0
        }
        + if has_menu {
            crate::tokens::landscape_app_menu_width()
        } else {
            0.0
        }
}

fn property<T: Clone + PartialEq + 'static>(
    control: &mut ControlElement,
    property: &'static FerroProperty,
    value: T,
) {
    control.props.retain(|entry| entry.property != property);
    control.props.push(PropEntry {
        property,
        value: PropValue::Value(Rc::new(value)),
    });
}

fn side_action(
    mut element: Element,
    expanded: bool,
    placement: ApplicationBarPlacement,
) -> Element {
    let Element::Control(control) = &mut element else {
        return element;
    };
    // Arbitrary/custom commands still get a native rail slot, but their
    // application-owned content must not be rewritten as an SDK action.
    if !control.classes.iter().any(|class| class == "phone-action") {
        return element;
    }
    let Some(Element::Control(content)) = control.children.first() else {
        return element;
    };
    if content.children.len() != 2 {
        return element;
    }
    let circle = content.children[0].clone();
    let mut caption = content.children[1].clone();
    let left = placement == ApplicationBarPlacement::Left;
    let caption_width = if expanded {
        crate::tokens::landscape_app_caption_width()
    } else {
        0.0
    };
    // The portrait label is capped by its narrow primary-command slot. A
    // landscape caption has a separate bounded lane and can use all of it;
    // keeping the portrait cap would trim text while leaving unused space.
    if let Element::Control(label) = &mut caption {
        property(
            label,
            Layoutable::max_width_property().as_property(),
            caption_width,
        );
    }
    let columns = if left {
        format!("{},{caption_width}", crate::APP_BAR_HEIGHT)
    } else {
        format!("{caption_width},{}", crate::APP_BAR_HEIGHT)
    };
    property(
        control,
        Layoutable::min_height_property().as_property(),
        44.0,
    );
    property(
        control,
        Layoutable::min_width_property().as_property(),
        crate::APP_BAR_HEIGHT,
    );
    property(
        control,
        Layoutable::max_height_property().as_property(),
        crate::APP_BAR_HEIGHT,
    );
    property(
        control,
        Layoutable::vertical_alignment_property().as_property(),
        V::Stretch,
    );
    property(
        control,
        TemplatedControl::padding_property().as_property(),
        Thickness::uniform(0.0),
    );
    control.children = vec![rsx! {Grid {
        column_definitions:columns.as_str(),
        Border {Grid.column:if left {0}else{1},horizontal_alignment:H::Center,vertical_alignment:V::Center,{circle}}
        Border {Grid.column:if left {1}else{0},clip_to_bounds:true,vertical_alignment:V::Center,{caption}}
    }}];
    element
}

#[allow(clippy::too_many_arguments)]
pub(super) fn body(
    primary: Vec<Element>,
    mut more: Element,
    overflow: Vec<Element>,
    expanded: bool,
    collapsed_mini: bool,
    height: f64,
    placement: ApplicationBarPlacement,
) -> Element {
    let landscape = placement.is_landscape();
    let left = placement == ApplicationBarPlacement::Left;
    let count = primary.len();
    let captions = if expanded {
        crate::tokens::landscape_app_caption_width()
    } else {
        0.0
    };
    let command_width = if landscape {
        crate::APP_BAR_HEIGHT + captions
    } else {
        f64::NAN
    };
    let has_menu = expanded && !overflow.is_empty();
    let mut icons = uniform_grid()
        .name("AppBarPrimaryCommands")
        .columns(if landscape { 1 } else { count.max(1) as i32 })
        .rows(if landscape { count.max(1) as i32 } else { 1 })
        .horizontal_alignment(H::Stretch)
        .vertical_alignment(if landscape { V::Stretch } else { V::Top })
        // The horizontal slots and side-rail circles are unchanged when
        // captions become visible. No orientation duplicates live buttons.
        .max_width(if landscape {
            f64::INFINITY
        } else {
            count as f64 * 76.0
        })
        // Stretch uses full command slots when room permits. The maximum
        // centres that group in a tall rail; short pages can still reduce
        // each target toward its 44-unit minimum without clipping a command.
        .max_height(if landscape {
            count as f64 * crate::APP_BAR_HEIGHT
        } else {
            f64::INFINITY
        });
    for action in primary {
        icons = icons.child(if landscape {
            side_action(action, expanded, placement)
        } else {
            action
        });
    }
    if landscape {
        if let Element::Control(control) = &mut more {
            property(
                control,
                Layoutable::min_height_property().as_property(),
                44.0,
            );
            property(control, Layoutable::height_property().as_property(), 44.0);
            property(
                control,
                Layoutable::width_property().as_property(),
                crate::APP_BAR_HEIGHT,
            );
        }
    }
    let commands = rsx! {Grid {
        name:"AppBarCommands",width:command_width,
        column_definitions:if landscape {"*"}else{"44,*,44"},
        row_definitions:if landscape {"*,44"}else{"Auto"},
        min_height:if landscape {0.0}else{height},
        Border {Grid.column:if landscape {0}else{1},is_visible:!collapsed_mini,{icons}}
        Border {Grid.column:if landscape {0}else{2},Grid.row:if landscape {1}else{0},
            horizontal_alignment:if landscape {if left {H::Left}else{H::Right}}else{H::Stretch},
            vertical_alignment:V::Top,{more}}
    }};
    let mut menu = stack_panel()
        .key("app-bar-menu")
        .spacing(3.0)
        .margin(if landscape {
            (12.0, 8.0, 12.0, 18.0)
        } else {
            (20.0, 8.0, 20.0, 18.0)
        })
        .on_loaded(|event| {
            if let Some(control) = event.source().and_then(|source| source.cast::<Control>()) {
                crate::reveal(&control);
            }
        });
    for command in overflow {
        menu = menu.child(command);
    }
    // Both child slots always exist. Their explicit Grid coordinates change
    // on rotation; expansion never alters the primary commands' parent path.
    rsx! {Grid {
        name:"AppBarLayout",
        row_definitions:if landscape {"*"}else{"Auto,Auto"},
        column_definitions:if landscape {"Auto,Auto"}else{"*"},
        Border {Grid.column:if landscape && !left {1}else{0},{commands}}
        Border {Grid.column:if landscape && left {1}else{0},Grid.row:if landscape {0}else{1},
            is_visible:has_menu,
            width:if landscape {crate::tokens::landscape_app_menu_width()}else{f64::NAN},
            if has_menu {ScrollViewer {name:"AppBarMenuScroll",
                max_height:if landscape {f64::INFINITY}else{crate::tokens::app_menu_height()},
                horizontal_scroll_bar_visibility:ScrollBarVisibility::Disabled,
                vertical_scroll_bar_visibility:ScrollBarVisibility::Auto,{menu}}}
        }
    }}
}

//! Transient, noninteractive indicators over an existing native scroller.
//!
//! The supplied July 2010 UI guide (printed 60–61 and 180–181) describes
//! overlay indicators that disappear one second after scrolling. Thickness,
//! inset, minimum thumb length and the 180 ms linear fade are adaptations;
//! they are not recovered Windows Phone 8.1 metrics. Native scrolling,
//! virtualization, focus and gesture ownership remain with the wrapped view.
use ferroui_base::animation::easings::LinearEasing;
use ferroui_base::animation::{DoubleTransition, ITransition, SignedDuration, Transitions};
use ferroui_base::reactive::{Disposable, IDisposable, Subscription};
use ferroui_base::styling::Styles;
use ferroui_base::threading::{DispatcherPriority, DispatcherTimer};
use ferroui_base::{
    AttachedProperty, FerroProperty, Point, Ref, Vector, Visual, WeakRef, ferro_property,
};
use ferroui_controls::{Border, Canvas, Control, Grid, ScrollViewer};
use ferroui_view::{prelude::*, style};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    time::Duration,
};

mod layout;
#[cfg(test)]
mod tests;

const THICKNESS: f64 = 3.0;
const INSET: f64 = 2.0;
const HIDE_DELAY: Duration = Duration::from_secs(1);
const FADE_SECONDS: f64 = 0.18;

struct Configuration;
ferroui_base::ferro_static_type!(Configuration);
ferroui_base::ferro_properties! { impl Configuration {
    ferro_property!(
        fn epoch_property() -> AttachedProperty<u64> {
            FerroProperty::register_attached::<Configuration, Grid, _>("ScrollIndicatorEpoch", 0)
        }
    );
} }

ferroui_base::ferro_thread_local! {
    static ACTIVE: RefCell<Vec<Weak<Indicators>>> = const { RefCell::new(Vec::new()) };
}

/// Wrap one primary ScrollViewer or native scrolling list without changing its
/// template or reserving space. Nested scrollers do not drive this overlay.
/// Ordinary content opts in; Pivot/Panorama paging and picker wheels do not.
pub fn scroll_indicators(name: &str, content: Element) -> Element {
    scroll_indicators_scoped(name, 0, None, content)
}

/// As `scroll_indicators`, with a document/source epoch. Changing the epoch
/// clears transient activity while retaining the content and native scroller.
/// `scroll_owner` optionally names the primary ScrollViewer or the control
/// containing it (for example a ListBox). Use it when a sibling such as a search
/// TextBox also contains a native scroller; that sibling must not drive the bar.
pub fn scroll_indicators_scoped(
    name: &str,
    epoch: u64,
    scroll_owner: Option<&str>,
    content: Element,
) -> Element {
    let names = Names::new(name, scroll_owner);
    let attach_names = names.clone();
    grid()
        .name(&names.host)
        .clip_to_bounds(true)
        .set(Configuration::epoch_property(), epoch)
        .with(move |root| {
            let state = Indicators::attach(root, attach_names.clone());
            on_cleanup(move || state.dispose());
        })
        .child(content)
        .child(rsx! {Canvas {
            name:names.layer, is_hit_test_visible:false, focusable:false, clip_to_bounds:true,
            Border {name:names.vertical,class:"phone-scroll-indicator",
                is_hit_test_visible:false,focusable:false,is_visible:false,opacity:0.0}
            Border {name:names.horizontal,class:"phone-scroll-indicator",
                is_hit_test_visible:false,focusable:false,is_visible:false,opacity:0.0}
        }})
        .into()
}

pub(crate) fn install(styles: &Styles, palette: &crate::Palette) {
    styles.add(
        style("Border.phone-scroll-indicator")
            .set(Border::background_property(), palette.secondary)
            .set(Border::corner_radius_property(), 0.0)
            .build(),
    );
}

pub(crate) fn refresh_motion() {
    if crate::motion_enabled() {
        return;
    }
    let states = ACTIVE.with(|active| {
        let mut active = active.borrow_mut();
        active.retain(|state| state.strong_count() > 0);
        active.iter().filter_map(Weak::upgrade).collect::<Vec<_>>()
    });
    for state in states {
        state.paint(state.active.get(), false);
    }
}

#[derive(Clone)]
struct Names {
    host: String,
    layer: String,
    vertical: String,
    horizontal: String,
    scroll_owner: Option<String>,
}
impl Names {
    fn new(name: &str, scroll_owner: Option<&str>) -> Self {
        Self {
            host: format!("{name}IndicatorHost"),
            layer: format!("{name}IndicatorLayer"),
            vertical: format!("{name}IndicatorVertical"),
            horizontal: format!("{name}IndicatorHorizontal"),
            scroll_owner: scroll_owner.map(str::to_owned),
        }
    }
}

struct Indicators {
    root: WeakRef<Grid>,
    names: Names,
    source: RefCell<Option<WeakRef<ScrollViewer>>>,
    thumbs: RefCell<[Option<WeakRef<Border>>; 2]>,
    offset: Cell<Option<Vector>>,
    epoch: Cell<u64>,
    generation: Cell<u64>,
    active: Cell<bool>,
    overflow: Cell<[bool; 2]>,
    updating: Cell<bool>,
    disposed: Cell<bool>,
    timer: RefCell<Option<Subscription>>,
    subscriptions: RefCell<Vec<Subscription>>,
    properties: RefCell<Vec<Rc<dyn IDisposable>>>,
}

impl Indicators {
    fn attach(root: &Ref<Grid>, names: Names) -> Rc<Self> {
        let state = Rc::new(Self {
            root: root.downgrade(),
            names,
            source: RefCell::new(None),
            thumbs: RefCell::new([None, None]),
            offset: Cell::new(None),
            epoch: Cell::new(root.get_value(Configuration::epoch_property())),
            generation: Cell::new(0),
            active: Cell::new(false),
            overflow: Cell::new([false, false]),
            updating: Cell::new(false),
            disposed: Cell::new(false),
            timer: RefCell::new(None),
            subscriptions: RefCell::new(Vec::new()),
            properties: RefCell::new(Vec::new()),
        });
        let weak = Rc::downgrade(&state);
        let layout = root.layout_updated(move || {
            if let Some(state) = weak.upgrade() {
                state.refresh();
            }
        });
        let weak = Rc::downgrade(&state);
        let detached = root.detached_from_visual_tree(move |_| {
            if let Some(state) = weak.upgrade() {
                state.reset();
            }
        });
        let weak = Rc::downgrade(&state);
        let visible = root.is_effectively_visible_changed(move || {
            if let Some(state) = weak.upgrade() {
                state.refresh();
            }
        });
        state
            .subscriptions
            .borrow_mut()
            .extend([layout, detached, visible]);
        let weak = Rc::downgrade(&state);
        let epoch = root.property_changed(move |change| {
            if change.property() == Configuration::epoch_property().as_property() {
                if let Some(state) = weak.upgrade() {
                    state.reset();
                    state.refresh();
                }
            }
        });
        let weak = Rc::downgrade(&state);
        let token = root.add_handler(ScrollViewer::scroll_changed_event(), move |_, event| {
            let Some(state) = weak.upgrade() else { return };
            let source = state.source.borrow().as_ref().and_then(WeakRef::upgrade);
            if source.is_none() || event.source().and_then(|s| s.cast::<ScrollViewer>()) == source {
                state.refresh();
            }
        });
        let weak_root = root.downgrade();
        state.properties.borrow_mut().extend([
            epoch,
            Disposable::create(move || {
                if let Some(root) = weak_root.upgrade() {
                    root.remove_handler(ScrollViewer::scroll_changed_event(), token);
                }
            }),
        ]);
        ACTIVE.with(|active| {
            let mut active = active.borrow_mut();
            active.retain(|state| state.strong_count() > 0);
            active.push(Rc::downgrade(&state));
        });
        state.refresh();
        state
    }

    fn refresh(self: &Rc<Self>) {
        if self.disposed.get() || self.updating.replace(true) {
            return;
        }
        struct Updating<'a>(&'a Cell<bool>);
        impl Drop for Updating<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        let _updating = Updating(&self.updating);
        let Some(root) = self.root.upgrade() else {
            self.reset();
            return;
        };
        if !root.is_attached_to_visual_tree() || !root.is_effectively_visible() {
            self.reset();
            return;
        }
        let epoch = root.get_value(Configuration::epoch_property());
        if self.epoch.replace(epoch) != epoch {
            self.reset();
        }
        let source = if let Some(name) = &self.names.scroll_owner {
            root.find_descendant_of_type_where::<Control>(false, |control| control.has_name(name))
                .and_then(|owner| {
                    owner
                        .cast::<ScrollViewer>()
                        .or_else(|| owner.find_descendant_of_type::<ScrollViewer>(false))
                })
        } else {
            root.find_descendant_of_type::<ScrollViewer>(false)
        };
        let Some(source) = source else {
            self.reset();
            self.source.borrow_mut().take();
            return;
        };
        if !source.is_attached_to_visual_tree() || !source.is_effectively_visible() {
            self.reset();
            return;
        }
        if self
            .source
            .borrow()
            .as_ref()
            .and_then(WeakRef::upgrade)
            .as_ref()
            != Some(&source)
        {
            self.reset();
            *self.source.borrow_mut() = Some(source.downgrade());
        }
        let Some(presenter) = source.presenter() else {
            self.reset();
            return;
        };
        let Some(layer) =
            root.find_descendant_of_type_where::<Canvas>(false, |c| c.has_name(&self.names.layer))
        else {
            self.reset();
            return;
        };
        let Some(origin) = presenter.translate_point(Point::default(), &layer) else {
            self.reset();
            return;
        };
        let viewport = source.viewport();
        let extent = source.extent();
        let offset = source.offset();
        let bounds = presenter.bounds();
        let vertical_overflow = extent.height - viewport.height > 0.001;
        let horizontal_overflow = extent.width - viewport.width > 0.001;
        // Leave the other indicator's corner free on a two-axis surface.
        let vertical = layout::thumb(
            bounds.height
                - 2.0 * INSET
                - if horizontal_overflow {
                    THICKNESS + INSET
                } else {
                    0.0
                },
            viewport.height,
            extent.height,
            offset.y,
        );
        let horizontal = layout::thumb(
            bounds.width
                - 2.0 * INSET
                - if vertical_overflow {
                    THICKNESS + INSET
                } else {
                    0.0
                },
            viewport.width,
            extent.width,
            offset.x,
        );
        let geometry = [
            vertical.map(|thumb| {
                (
                    origin.x + bounds.width - INSET - THICKNESS,
                    origin.y + INSET + thumb.offset,
                    THICKNESS,
                    thumb.length,
                )
            }),
            horizontal.map(|thumb| {
                (
                    origin.x + INSET + thumb.offset,
                    origin.y + bounds.height - INSET - THICKNESS,
                    thumb.length,
                    THICKNESS,
                )
            }),
        ];
        let names = [&self.names.vertical, &self.names.horizontal];
        let mut overflow = [false, false];
        for (index, geometry) in geometry.into_iter().enumerate() {
            let Some(thumb) =
                root.find_descendant_of_type_where::<Border>(false, |c| c.has_name(names[index]))
            else {
                continue;
            };
            self.thumbs.borrow_mut()[index] = Some(thumb.downgrade());
            let geometry =
                geometry.filter(|(x, y, w, h)| [x, y, w, h].iter().all(|v| v.is_finite()));
            overflow[index] = geometry.is_some();
            thumb.set_is_visible(geometry.is_some());
            if let Some((x, y, width, height)) = geometry {
                Canvas::set_left(&thumb, x);
                Canvas::set_top(&thumb, y);
                thumb.set_width(width);
                thumb.set_height(height);
            }
        }
        let previous_overflow = self.overflow.replace(overflow);
        if !overflow.into_iter().any(|v| v) {
            self.reset();
            return;
        }
        if previous_overflow != overflow {
            self.paint(self.active.get(), false);
        }
        let previous = self.offset.replace(Some(offset));
        let moved = previous.is_some_and(|previous| {
            (offset.x - previous.x).abs() > 0.001 || (offset.y - previous.y).abs() > 0.001
        });
        if moved {
            self.active.set(true);
            self.paint(true, false);
            self.arm();
        }
    }

    fn arm(self: &Rc<Self>) {
        self.cancel_timer();
        let generation = self.generation.get();
        let epoch = self.epoch.get();
        let weak = Rc::downgrade(self);
        let timer = DispatcherTimer::run_once(
            move || {
                let Some(state) = weak.upgrade() else {
                    return;
                };
                if state.disposed.get()
                    || state.generation.get() != generation
                    || state.epoch.get() != epoch
                {
                    return;
                }
                let Some(root) = state.root.upgrade() else {
                    return;
                };
                if !root.is_attached_to_visual_tree()
                    || !root.is_effectively_visible()
                    || root.get_value(Configuration::epoch_property()) != epoch
                {
                    state.reset();
                    return;
                }
                state.timer.borrow_mut().take();
                state.active.set(false);
                state.paint(false, crate::motion_enabled());
            },
            HIDE_DELAY,
            DispatcherPriority::NORMAL,
        );
        *self.timer.borrow_mut() = Some(timer);
    }

    fn paint(&self, visible: bool, animate: bool) {
        for (index, thumb) in self.thumbs.borrow().iter().enumerate() {
            let Some(thumb) = thumb.as_ref().and_then(WeakRef::upgrade) else {
                continue;
            };
            let transitions = (animate && self.overflow.get()[index]).then(|| {
                let transition = DoubleTransition::with_property(
                    Visual::opacity_property().as_property(),
                    SignedDuration::from_seconds(FADE_SECONDS),
                );
                transition.set_easing(LinearEasing::new());
                let transition: Rc<dyn ITransition> = transition.into();
                Transitions::from_items([transition])
            });
            thumb.set_transitions(transitions);
            thumb.set_opacity(if visible && self.overflow.get()[index] {
                1.0
            } else {
                0.0
            });
        }
    }

    fn cancel_timer(&self) {
        self.generation.set(self.generation.get().wrapping_add(1));
        if let Some(timer) = self.timer.borrow_mut().take() {
            timer.dispose();
        }
    }

    fn reset(&self) {
        self.cancel_timer();
        self.active.set(false);
        self.offset.set(None);
        self.paint(false, false);
    }

    fn dispose(&self) {
        if self.disposed.replace(true) {
            return;
        }
        self.reset();
        for property in self.properties.borrow_mut().drain(..) {
            property.dispose();
        }
        for subscription in self.subscriptions.borrow_mut().drain(..) {
            subscription.dispose();
        }
    }
}

impl Drop for Indicators {
    fn drop(&mut self) {
        self.dispose();
    }
}

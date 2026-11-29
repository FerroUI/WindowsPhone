# Supplied guide: provenance and implementation boundaries

This pass uses the user-supplied Microsoft guide to restore specific interaction
contracts. The product target remains **Windows Phone 8.1 Update (2014)**, as
defined in the [reference specification](../../reference.md). The guide supplies
historical design evidence; it does not establish complete equivalence with the
later operating system or every built-in application.

## Source identity and page numbering

| Field | Supplied source |
| --- | --- |
| Document title | *UI Design and Interaction Guide for Windows Phone 7* |
| Publisher | Microsoft Corporation |
| Edition | Version 2.0, July 2010 |
| Attachment filename | `UI Design and Interaction Guide for Windows Phone 7 v2.0.pdf` |
| SHA-256 | `462867adb7f3b9ccad2b8865ecd587f1ad1359db14052098d90a860080e12959` |
| PDF length | 101 pages |
| Provenance | User-provided attachment, inspected locally during this implementation pass |
| Version notice | The cover identifies July 2010 / Version 2.0; PDF pages 2–3 explicitly identify prerelease documentation and a preliminary product release. |

References below distinguish the printed page numbers from the **1-based PDF
page index**. Many PDF pages contain a two-page spread: for example, printed
pages 30–31 share PDF page 16. Relevant spreads were rendered and visually
inspected alongside their extracted text. The uploaded PDF, rendered guide
pages, and full extracted text are not repository artifacts.

## Source-to-behavior map

| Area | Printed pages | PDF page | Supported behavior used in this pass |
| --- | --- | --- | --- |
| Application bar | 30–31 | 16 | The ellipsis or an upward flick reveals icon captions and an optional menu. Outside input, ellipsis, Back, or a command dismisses the expanded surface. Commands can be disabled. |
| Application-bar menu | 36–37 | 19 | Repeats upward reveal and dismissal; captions still appear when there are no secondary items. The prerelease five-item restriction is superseded as described below. |
| Command capitalization | 194–195 | 98 | Command and push-button text uses lowercase. This informs the typed menu-item and generated-overflow paths. |
| Scroller | 60–61 | 31 | Indicators overlay content, show its position along the right or bottom edge, accept no user action, and fade after a one-second interval following scrolling. |
| Scroll viewer | 180–181 | 91 | Pan/flick scrolling uses transient, noninteractive indicators with the same one-second retirement rule. |
| Double tap | 82–83 | 42 | Two nearby, quick taps toggle application-defined zoomed and unzoomed states. |
| Pinch and stretch | 88–89 | 45 | Two fingers provide continuous zoom centered between them. |
| Power button | 112–113 | 57 | A short press locks an unlocked display and turns it off; another short press wakes a locked display without unlocking it. Applications must tolerate obscuration. |
| Camera button | 116–117 | 59 | A full press launches Camera; a press inside Camera acts as the shutter. A hold longer than one second launches Camera from the locked or screen-off state. The same page separately describes half-press autofocus and video capture. |

These are behavior references. Illustration colors, example content, hand
positions, and apparent dimensions are not treated as exact WP8.1 measurements.

## Application bar

The portrait bar now recognizes an upward touch or pen stroke from its collapsed
command surface. Recognition opens the existing expansion controller, so the
native primary buttons, captions, menu, opacity policy, and page content keep
their existing ownership. A small ordinary tap still reaches the native button.
Once a stroke exceeds tap tolerance, an insufficient, horizontal, downward, or
diagonal stroke is consumed without activating the command under the pointer.
Expanded menu scrolling remains with its native `ScrollViewer`.

`ApplicationBarMenuItem` provides a native text-command contract with a callback,
optional stable identifier, enabled state, and matching accessible label.
SDK-generated overflow and this typed path normalize text to Unicode lowercase.
The existing arbitrary-`Element` API remains available and retains caller-defined
content. People, OneNote, and the SDK example use the typed path where suitable.

### Later Windows Phone guidance takes precedence

Microsoft's [App bar for Windows Phone][wp8-appbar] explicitly targets Windows
Phone 8 developers. It says menu text is automatically lowercased, recommends
avoiding more than five items because users must scroll, and specifies Default
and Mini modes. Landscape uses Default even when Mini was requested. Its opacity
table distinguishes overlaying page content below opacity 1 from reserving page
space at opacity 1. These later contracts remain in force.

Consequently, the hard five-item/no-scrolling limit on printed pages 36–37 of the
July 2010 guide is not reinstated. The existing Default/Mini layout, bounded
scrolling menu, landscape rail, and background-only opacity policy are retained.
The guide's printed pages 30–31 independently support the earlier opacity
overlay/reservation distinction.

### Explicit implementation choices

| Choice | Current policy | Evidence boundary |
| --- | --- | --- |
| Tap tolerance | 8 layout units | Chosen input tolerance; not measured from Windows Phone. |
| Reveal commitment | At least 40 units upward at release, with upward displacement at least 1.4 times the absolute horizontal displacement | Chosen distance and direction policy. The guide describes a flick without publishing these thresholds or a velocity curve. |
| Input kinds | Touch and pen reveal; mouse continues normal button interaction | Host input adaptation. |
| Orientation | Upward reveal in portrait; landscape uses the ellipsis | No undocumented landscape inward gesture is inferred from the portrait illustration. |
| Menu text | Unicode lowercase for typed items and generated overflow; wrapping and text scaling remain available | Lowercase is source-supported; wrapping, accessibility sizing, stable native identities, and compatibility handling are implementation choices. |
| Interrupted input | Multi-contact, route, privacy, visibility, enabled-state, bounds, host, and unload transitions retire the pending stroke | Lifetime policy needed by the hosted implementation. It is not evidence of the original recognizer internals. |

The gesture commits into the existing expansion presentation. This pass does
not recover an original finger-following reveal animation or its timing.
Implementation: [application bar](../../../crates/phone-controls/src/application_bar.rs),
[recognizer](../../../crates/phone-controls/src/application_bar/gesture.rs), and
[typed menu item](../../../crates/phone-controls/src/application_bar/menu_item.rs).

## Transient scroll indicators

Start and the ordinary and host-native Apps lists wrap their existing native
scroller with a noninteractive overlay. Indicator geometry comes from the
mounted `ScrollContentPresenter`, current extent, viewport, and offset. The
native list continues to own virtualization, selection, focus, scrolling, and
inertia. Naming the intended scroll owner prevents an Apps search editor's
internal scroller from becoming the indicator source.

Every observed offset change, including native inertia, restarts the
source-supported **one-second** idle interval. Appearance is immediate. When
motion is enabled, retirement uses a **180 ms linear fade**; reduced motion
retires it immediately after the same idle interval. Immediate entry and that
fade duration/easing are adaptations: the guide describes fading but does not
publish a duration or easing function.

The **3-unit thickness**, **2-unit inset**, and **18-unit minimum thumb length**
are chosen dimensions. The minimum is bounded by the available track. Thumb
length and position use native extent/viewport ratios, including refined
virtualized extents; they are not estimates derived from app count. Two-axis
indicators leave their shared corner free. No layout space, input target, or
keyboard focus stop is added. Epoch, detach, and visibility changes clear prior
activity. Picker wheels and Pivot/Panorama paging do not opt into this overlay.

Implementation: [scroll indicator](../../../crates/phone-controls/src/scroll_indicator.rs)
and [thumb geometry](../../../crates/phone-controls/src/scroll_indicator/layout.rs).

## Power and Camera

The simulated short Power press now has distinct lock/display-off and wake
states. Wake retains the lock and the covered application's route and draft.
This follows the short-press rows of printed pages 112–113 / PDF page 57. The
long-press software/hardware shutdown rows on that spread are outside this
implementation. The simulated display state does not control host power or
provide host authentication.

The Camera button sends typed activation to the registered Camera provider. An
unlocked press outside Camera launches it; a press while Camera is foreground
requests a photo. A locked or screen-off launch requires a completed hold longer than one
second. The implementation represents that strict boundary with **1001 ms**.
The **8-unit movement tolerance**, multi-contact cancellation, and suppression
of the trailing click are hosted input choices rather than original hardware
switch measurements.

Restricted Camera is a foreground overlay over the retained locked route. Its
camera-roll command is disabled, and leaving capture returns to the lock
surface. Epoch, route, privacy, provider availability, and host visibility are
checked around callback boundaries; hide and close retire pending input and
activation. These are explicit implementation policies for the app registry and
host lifecycle. The guide establishes launch-from-lock behavior, but does not
specify this overlay architecture or every gallery restriction. The existing
provider owns actual media access and capture; half-press autofocus, video
recording, and physical hardware equivalence are not established by this pass.

Implementation: [hardware admission](../../../crates/phone-system/src/hardware_input.rs),
[Camera press transaction](../../../crates/phone-system/src/hardware_input/camera_button.rs),
and [typed Camera activation](../../../crates/phone-sdk/src/session/camera.rs).

## Photos zoom and paging

Photos keeps one native viewport and scroll owner while its zoomed content
changes extent. Double tap toggles between fit and an application-defined
enlargement; pinch changes scale continuously about the moving finger midpoint.
The content point under that midpoint remains anchored until viewport limits
require clamping. These rules implement printed pages 82–83 / PDF page 42 and
88–89 / PDF page 45. One-finger enlarged panning and inertia remain native
`ScrollViewer` behavior.

The application chooses **1× fit**, **2× double-tap enlargement**, and a
**1×–3× pinch range**. Anchoring double-tap zoom under the tapped point, preserving
the normalized viewport center through resize, and clamping offsets to content
bounds are implementation choices. The guide gives applications responsibility
for their double-tap zoom states; it does not establish these factors or the
exact Photos geometry used by WP8.1.

Double-tap time and area come from native platform settings, with fallbacks of
**500 ms**, **16 × 16 units** for the double-tap area, and **6 × 6 units** for tap
tolerance. A pinch needs an initial **4-unit** separation to avoid an unstable
distance ratio. At fit, horizontal paging chooses an axis after **8 units** with
a **1.15 horizontal/vertical ratio**, then accepts a release after either
`max(40 units, 18% of aperture width)` or a same-direction flick of at least
**24 units** and **0.55 units/ms**. These recognition thresholds and the native
host's inertia are adaptations, not recovered Windows Phone physics.

Photo/source/epoch changes, interrupted contacts, and covering surfaces retire
input and double-tap history. A zoomed pan cannot also page to another photo;
returning to fit clears the offset. A third contact does not create another
pinch transaction. These lifecycle choices preserve the current page and its
native control identity rather than claiming undocumented original internals.

Implementation: [retained viewport](../../../crates/apps/phone-app-photos/src/viewer.rs),
[input arbitration](../../../crates/apps/phone-app-photos/src/viewer/input.rs), and
[zoom geometry](../../../crates/apps/phone-app-photos/src/viewer/geometry.rs).

## Historical scope that remains unchanged

The uploaded guide predates WP8.1 Action Center, later multitasking behavior,
separate volume channels, and later Start features. Their existing later-source
requirements in the [Metro design record](../../metro-design.md) remain the
target. In particular, the old single-volume and fixed-overlay description on
printed pages 114–115 / PDF page 58 does not replace WP8.1 volume behavior.

The guide's font and control illustrations do not establish the missing final
WP8.1 templates or authorize bundling its proprietary assets. Existing
typography and icon provenance stays distinct from layout and interaction
evidence. This pass also does not resolve the broader Panorama composition gap
or establish pixel-identical original-device rendering. Those require evidence
from the targeted OS build and its rendered states.

[wp8-appbar]: https://learn.microsoft.com/en-us/previous-versions/windows/apps/ff431813(v=vs.105)

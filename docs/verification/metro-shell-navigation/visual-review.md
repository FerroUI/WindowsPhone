# Metro shell visual review

Reviewed **29 November 2026**. No visual merge blocker was found in the thirteen selected candidate captures below. The review covers composition, clipping, contrast and retained layout, with native geometry and pixel samples where available. It does not claim that all 243 suite captures were manually reviewed or that the implementation has complete original-device parity.

## Capture provenance

These are unmodified captures from the successful [candidate browser/native workflow](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313448), [build and UI job](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313448/job/141300437590). The accepted PR head, synthetic merge checkout and runtime squash contain the same complete repository tree. This identifies the runtime verified by the candidate captures; these are not new post-merge captures.

| Identity | Value |
| --- | --- |
| Accepted PR head | `88d43890773f7d9c562dbe4aeca66159d96ad884` |
| Synthetic merge built by CI | `33e474e69f4708ba57f488c1f6bb6d7e36070999` |
| Runtime squash on main | `654f0c5db7d0cfb5e548cc44e90c24bfeae21b11` |
| Shared repository tree | `a0581a6e952049614ac0411100f9ec488fcd309f` |
| UI artifact | `15306016527` |
| Artifact SHA-256 | `30386e423680e6bf8893d4f6a728dd966848a2052c053bc7cdd9c7f9d4683d4f` |

The [unmodified suite result](candidate-results.json) records **133 passed interaction groups**, **243 captures**, `passed: true` and `errors: []`, with a duration of **456,992 ms**. Suite duration is not an application performance measurement. Each selected PNG has a native geometry snapshot with the same basename in `screenshots/`; the [opacity pixel report](appbar-opacity-pixels.json) retains the sampled RGB values. Broader job and platform evidence is recorded in the [verification overview](README.md).

## Photos application bar

An independent visual review inspected all four Photos captures. The fixture is a deliberately tall **300 × 1200** striped image, fitted by height. Its black side margins are aspect-fit letterboxing. The stripes make the rendered background blend visible without relying on an inspector's declared opacity.

| Capture | Observed result |
| --- | --- |
| [Collapsed, dark](screenshots/appbar-photos-translucent-dark.png) | The image continues under the bar. Favorite, Share and the ellipsis remain crisp and legible. The filename and navigation chevrons fit without overlapping. |
| [Collapsed, light at 320-unit width](screenshots/appbar-photos-translucent-light.png) | The lower stripe remains visible through the light bar. Dark command ink retains contrast; the narrow viewport does not clip the header or commands. |
| [Expanded, dark](screenshots/appbar-photos-expanded-dark.png) | The opaque menu reveals both icon captions and all five lowercase menu rows. The image retains its aperture while the menu covers its lower portion. |
| [Expanded, light at 320-unit width](screenshots/appbar-photos-expanded-light.png) | All menu rows remain readable within the narrower surface. The lower row finishes above the simulated hardware strip with visible padding. |

The native snapshots retain the same content and image bounds before and after expansion. At both widths, the menu has a 20-unit horizontal inset, 44-unit row targets, 3-unit row gaps and 18 units below the final row. Expanded menu targets remain hit-testable while covered content is excluded from hit testing. These geometry checks accompany the screenshots; a static image alone cannot establish input routing.

| Measurement | Dark capture | Light capture |
| --- | --- | --- |
| Content extent, collapsed and expanded | 400 × 740 | 320 × 660 |
| Image aperture, collapsed and expanded | 400 × 696 | 320 × 616 |
| Collapsed / expanded bar height | 60 / 337 | 60 / 337 |
| Uncovered image sample, RGB | `(35, 94, 152)` | `(35, 94, 152)` |
| Expected half-opacity blend, RGB | `(33, 63, 92)` | `(133, 162, 191)` |
| Captured half-opacity blend, RGB | `(33, 62, 91)` | `(133, 162, 191)` |
| Expanded background sample, RGB | `(31, 31, 31)` | `(230, 230, 230)` |
| Full-contrast glyph pixels, collapsed / expanded | 278 / 278 | 280 / 278 |

The dark blend differs from rounded expectations by at most one channel value; the light blend matches exactly. Foreground samples remain fully contrasting in both states. The same pixel report also verifies that the opaque Photos library bar reserves 60 units: its 740-unit root has a 680-unit content extent.

Microsoft's [ApplicationBar.Opacity contract](https://learn.microsoft.com/en-us/previous-versions/windows/apps/ff403086(v=vs.105)) distinguishes the opaque bar's reserved page space from a translucent bar overlaying content, and the [application-bar guidance](https://learn.microsoft.com/en-us/previous-versions/windows/apps/ff431813(v=vs.105)) recommends the 0, 0.5 and 1 opacity choices. The retained evidence verifies that layout and paint contract. The fixed Photos opacity of 0.5 and the opaque expanded menu are explicit presentation adaptations; no original Photos brush value was recovered or certified.

## Recent applications

A second independent review compared the four recents captures directly with the retained [480 × 800 original reference](https://github.com/FerroUI/WindowsPhone/blob/9eed52cbfb955aa7095a1c056b3c455b31382aa3/docs/screenshots/windows-phone-81-comparison/original/recents.png). The candidate images are 1280 × 936 browser captures containing a 400-unit-wide shell. The centered preview occupies approximately **216/400 = 54%**, compared with **259/480 = 54%** in the reference. Neighboring-card exposure is approximately **78/400 = 19.5%**, compared with **94/480 = 19.6%**, with a corresponding narrow gap.

| Capture | Observed result |
| --- | --- |
| [Centered current app](screenshots/metro-recents-centered-current-app.png) | Settings is centered; its caption and close glyph are fully visible. Neighboring previews retain the reference's approximate proportions. |
| [Held downward card](screenshots/metro-recents-held-downward-card.png) | The preview, close glyph and caption translate together. The Calculator neighbor stays fixed and the dragged caption remains unclipped. |
| [Horizontal native paging](screenshots/metro-recents-horizontal-native-paging.png) | Calculator is centered with recognizable Start and Settings neighbors. Only neighboring content and captions are clipped at the viewport boundaries. |
| [Settled downward dismissal](screenshots/metro-recents-native-swipe-dismissed.png) | Start becomes centered with a legible caption and Windows icon. Start has no close glyph. |

The official [Lumia with Windows Phone 8.1 Update guide](https://www.bhphotovideo.com/lit_files/294642.pdf), printed page 22, supplies the held-Back, switching and close-glyph instructions. The downward gesture is separately supported by Nayan's [15 April 2014 Lumia 525 demonstration article](https://nokiapoweruser.com/windows-phone-8-1-series-ui-multitasking-changes-demo-how-to-enable-in-settings/), a firsthand Windows Phone 8.1 observation. The [design record](../../metro-design.md#apps-list-and-recent-applications) preserves that source distinction.

These stills show the held and settled states. They do not establish original timing, gesture thresholds or easing. The selected cyan accent differs from the reference blue, the host is taller, and snapshots include the simulated navigation rail in addition to the outer host rail. Start ordering also follows the existing app journal. Those adaptations remain visible and are not described as pixel-identical original rendering.

## Volume and Apps search

The integration reviewer inspected the following five captures and found no clipping that obstructs their controls. Their usability and state transitions are additionally exercised by the candidate interaction suite; the static screenshots establish the visible presentation only.

| Capture | Reviewed presentation |
| --- | --- |
| [Playing mini-player](screenshots/volume-mini-player-playing.png) | Playback metadata and transport controls are legible within the volume panel. |
| [Locked mini-player](screenshots/volume-mini-player-locked.png) | The locked presentation retains usable transport controls without visual overlap. |
| [Landscape volume scroll](screenshots/display-landscape-volume-player-scroll.png) | The bounded panel keeps controls reachable in the short landscape viewport. This fixture uses a controlled paused observation for layout, rather than serving as audio-playback evidence. |
| [Search entered from a scrolled catalog](screenshots/shell-app-search-from-scrolled-list.png) | The focused search surface and its commands fit within the shell. |
| [Catalog restored after search](screenshots/shell-app-catalog-restored-after-search.png) | The restored catalog is legible and retains its separate scroll position, as checked by the interaction suite. |

This review establishes the selected presentation and layout results for the accepted runtime tree. Exact original font rasterization, private brush colors, animation curves and device-specific behavior still require matched original-device or emulator captures.

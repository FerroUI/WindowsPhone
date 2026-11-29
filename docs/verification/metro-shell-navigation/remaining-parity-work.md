# Remaining work toward original parity

This ranks concrete visual and interaction gaps after the Metro shell navigation pass. It is a source review, not an estimate of total parity. **No implementation or tests completing the gaps below were added in this pass.** Existing verification and exact source identities remain in the [release record](README.md).

This is the historical review for that release. The later [guide interaction pass](../metro-guide-interactions/README.md) implements restricted Camera and other input contracts; its [remaining-work record](../metro-guide-interactions/remaining-parity-work.md) carries the current priorities.

## 1. Restricted camera access while locked

**Actionable application behavior; host authentication remains separate.** The current lock is an in-app privacy and interaction state, not a PIN, biometric check or replacement for the host device's lock. Camera activation currently clears that state: both the [hardware camera handler](../../../crates/phone-system/src/lib.rs) and the [Action Center camera shortcut](../../../crates/phone-system/src/quick_settings.rs) set `locked` to false before navigation. The [Camera view](../../../crates/apps/phone-app-camera/src/lib.rs) ignores its `Session` argument and opens Photos unconditionally through its camera-roll command.

The next step is a restricted camera context that preserves the shell lock, allows capture and requires an explicit unlock before gallery viewing/deletion or navigation outside that context. It must not present an in-app unlock as host authentication. The original locked-camera restriction is recorded in the [reference Lock row](../../reference.md) and the [current parity table](../../parity.md).

## 2. Locale-aware Apps grouping and ordering

**Actionable shared catalog work; exact locale behavior needs representative original captures.** The [shared catalog](../../../crates/phone-system/src/app_list.rs) and [native catalog](../../../crates/phone-system/src/app_list/native.rs) both group by an ASCII initial, place other initials under `#`, sort lowercased strings and build a fixed `#abcdefghijklmnopqrstuvwxyz` jump grid.

A shared culture-aware grouping and collation provider should supply ordering, group identities and jump labels to both catalogs while preserving sticky headers, search and scroll restoration. Non-ASCII labels and locale-sensitive sorting are concrete missing behavior. See the [LongListSelector guidance and list acceptance states](../../metro-design.md).

## 3. Wide Panorama sections and measured layer geometry

**Structural support is actionable; exact presentation requires an original baseline.** [PanoramaPage](../../../crates/phone-controls/src/panorama.rs) exposes only a header and content, and [layout](../../../crates/phone-controls/src/panorama/layout.rs) computes one uniform item extent. The helper therefore supports equal-width vertical sections, not original wide horizontal sections.

Add per-section extent and snap behavior, including wrap and restoration, before further hub migrations. Then measure title placement, image crop and layer travel against the targeted original build. The current 170-unit title, 174-unit band, −34-unit top adjustment, and 0.16/0.40 title/background travel ratios are explicit adaptations, as documented under [Pivot and Panorama](../../metro-design.md).

## 4. Wheel inertia and original motion

**Partly supported by public Toolkit source; WP8.1 matching needs measured frame sequences.** The picker already provides staged values, done/cancel, ordered Back dismissal, a 200 ms page swivel and a [330 ms wheel-item opacity transition](../../../crates/phone-controls/src/pickers.rs). Those features are present.

The remaining work is matching selector inertia/snap behavior, Pivot/Panorama springs, Start/folder choreography, continuum and the full first-party transition catalogue. [Picker input](../../../crates/phone-controls/src/pickers/input.rs) delegates scrolling, inertia and snapping to the native ScrollViewer; [Panorama](../../../crates/phone-controls/src/panorama.rs) uses a 350 ms PageSlide. Public Toolkit constants do not by themselves establish private WP8.1 shell timing. See the [picker and motion boundaries](../../metro-design.md).

## 5. Original fonts and control-state resources

**Original resources and matched rendering evidence are needed for exact visual qualification.** [Font and palette tokens](../../../crates/phone-controls/src/tokens.rs) prefer installed Segoe WP/Segoe UI, then bundled Selawik and Inter. Segoe WP is not bundled. The [font notice](../../../crates/phone-fonts/NOTICE.md) identifies Selawik Light, Regular, Semibold and Bold and records its differences from Segoe WP; the original resource model also distinguishes Semilight.

Recover the matching SDK `ThemeResources.xaml` values and compare a licensed original font/device baseline before treating line breaks, baselines, clipping and control-state colors as exact. Neutral palette values, several control-state mappings and app-bar overrides remain adaptations. The [typography and control-template notes](../../metro-design.md) identify the source limits and missing original resources.

## Qualification boundary

Matched original captures should record the exact build, resolution, scale, locale and theme. The retained reference image and recreation test results do not establish complete original-device fidelity. Retired services, carrier privileges, host authentication and the original operating system's application lifecycle are separate boundaries in the [parity table](../../parity.md), not outcomes implied by these UI priorities.

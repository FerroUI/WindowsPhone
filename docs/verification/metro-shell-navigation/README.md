# Apps, recents, playback and application-bar follow-up

Date: **29 November 2026**. Target: **Windows Phone 8.1 Update (2014)**. This record separates the present implementation from earlier releases and original-device parity. Primary sources and explicit adaptations are in [the Metro design record](../../metro-design.md#apps-list-and-recent-applications).

## Changes

| Area | Result | Contract that needs verification |
| --- | --- | --- |
| Apps | Magnifier entry, focused search, clear-in-search and Back-to-catalog with retained position, shared by the built-in and virtualized native catalogs. | Independent scroll identity, native editor focus, ordered overlay dismissal, no competing horizontal shell gesture, document/privacy reset. |
| Recents | Accent composition, full-aspect centered cards, native horizontal snap, downward close and a noncloseable Start card. | No close on short/upward/horizontal/cancelled/multi-touch gestures; background close preserves the foreground app; close lifecycle and snapshot bounds remain intact. |
| Now playing | Observed title/artist, Previous/Play/Pause/Next and validated return to Music/Video/Podcasts in the volume panel; locked transport and bounded landscape expansion. | Actual host state remains authoritative, callback reentrancy cannot reuse a stale source/document/link, player navigation does not restart audio, disabled controls match transport capability. |
| Application bar | A single typed descriptor carries Default/Mini mode and background opacity into native rendering and page layout. | Opaque bars reserve the collapsed extent; translucent bars overlay content; command ink/hit targets remain intact; expansion preserves page/scroll geometry. |

The SDK example demonstrates all three opacity choices and mode switching without being added to the normal installed app catalog. Photos is the first production consumer of a translucent viewer bar; its fixed half-opacity is an explicit design adaptation, not a recovered original OS constant.

## Verification attribution

The local host run passed **91 JavaScript tests** using `node --test scripts/*.test.mjs`. Final local native runs passed **227 Rust tests** across the affected packages:

| Package | Passing tests |
| --- | ---: |
| `phone-system` | 91 |
| `phone-sdk` | 52 |
| `phone-controls` | 60 |
| `phone-media-support` | 6 |
| `phone-app-podcasts` | 12 |
| `phone-app-photos` | 6 |

Music, Video and the optional SDK example also compiled as test targets and have no separate unit tests. Native commands used `cargo test --locked --lib -- --nocapture --test-threads=1` with `CARGO_BUILD_JOBS=1`, `CARGO_INCREMENTAL=0`, and both development/test debug information disabled. The final system suite completed in 14.90 seconds. Focused retries overlap the package totals and are not added again.

The native opacity regression covers 18 placement/mode/opacity combinations plus high contrast, actual pointer activation, full command ink, hit ownership, retained scroll/control identity and expansion geometry. The system suite includes native search focus and row-anchor restoration, seven switcher/layout cases and five preview/cache cases. Media cases cover actual observation ownership, stale source/document rejection, same-source callback updates, ambiguous or disabled providers, and navigation redirected or removed during activation. These are native/headless contracts, not physical-device qualification.

Integration corrected shared native-catalog searches matching every internal `phone.*` identifier, Start-card vertical drags becoming taps, stale metadata after callbacks and superseded activation being reported as successful. The search regression measures the realized row/inset for virtualized lists rather than their refined absolute offset estimate. The native recents paging test crosses the actual snap midpoint. The opacity fixture uses the established assembly-scoped dispatcher because material caches own compositor resources for the dispatcher lifetime, while each dispatch retains fresh application isolation.

New rendered interaction results, source commit identity and publication evidence are recorded here as those gates complete. A source change or added test is not itself a passing rendered result. JavaScript syntax checks and `git diff --check` passed before candidate publication.

The preceding orientation/atomic-fixture follow-up was reviewed separately and merged as [PR #9](https://github.com/FerroUI/WindowsPhone/pull/9), producing main `5a1272f756256fa5b53d3a284fd0c8fd4c66c96f`. Its accepted candidate was `4ad91612cbb1dcbcccd2f18d4770410a3ecb7744`; [browser/native run 46195416231](https://github.com/FerroUI/WindowsPhone/actions/runs/46195416231) produced 125 rendered groups and 229 captures with no recorded browser errors. Its Android mounted, Android package and iOS runs have their own candidate attribution. Those totals are not attributed to this new implementation.

Local native builds use the pinned Rust 1.99.0 and FerroUI `67abfe779f0ac28186d65dfd500565cb545fe765`. An initial parallel build exhausted available memory, and a subsequent serial attempt exhausted scratch disk space; only disposable outputs from this checkout were removed before serial verification resumed. These were build-environment failures, not passing tests.

## Remaining fidelity boundaries

No original Windows Phone guest was booted in this pass. The reference recents image supports composition, while exact original timing, tint, Start chronology and simulated-versus-physical navigation-rail cropping remain unverified. Selawik and available system fonts do not establish Segoe WP pixel parity. Application-bar expanded/high-contrast opacity overrides and Photos' half-opacity are documented choices. Original wheel/Panorama physics, private SDK state brushes, locked-camera gallery restrictions, OS privileges and retired cloud services remain separate work. Browser/native regression results cannot establish complete original-device or physical-hardware parity.

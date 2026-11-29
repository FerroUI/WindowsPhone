# Apps, recents, playback and application-bar follow-up

Date: **29 November 2026**. Target: **Windows Phone 8.1 Update (2014)**. [PR #10](https://github.com/FerroUI/WindowsPhone/pull/10) is merged as runtime revision [`654f0c5`](https://github.com/FerroUI/WindowsPhone/commit/654f0c5db7d0cfb5e548cc44e90c24bfeae21b11). This record separates the present implementation from earlier releases and original-device parity. Primary sources and explicit adaptations are in [the Metro design record](../../metro-design.md#apps-list-and-recent-applications).

## Source boundary

| Identity | Value |
| --- | --- |
| Accepted PR head | `88d43890773f7d9c562dbe4aeca66159d96ad884` |
| Synthetic merge checked out by candidate CI | `33e474e69f4708ba57f488c1f6bb6d7e36070999` |
| Squash merged runtime on main | `654f0c5db7d0cfb5e548cc44e90c24bfeae21b11` |
| Identical complete source tree for all three | `a0581a6e952049614ac0411100f9ec488fcd309f` |
| FerroUI submodule, unchanged | `67abfe779f0ac28186d65dfd500565cb545fe765` |
| Rust toolchain | `1.99.0` |

The candidate's compiled page contains the synthetic merge marker `33e474e`; it is not incorrectly attributed to the PR head or runtime squash. The evidence-only commit that adds this completed record does not change runtime code. [Candidate verification](candidate-verification.json) records the exact jobs, counts and artifacts.

## Changes

| Area | Result | Verified contracts |
| --- | --- | --- |
| Apps | Magnifier entry, focused search, clear-in-search and Back-to-catalog with retained position, shared by the built-in and virtualized native catalogs. | Independent scroll identity, native editor focus, ordered overlay dismissal, no competing horizontal shell gesture, document/privacy reset. |
| Recents | Accent composition, full-aspect centered cards, native horizontal snap, downward close and a noncloseable Start card. | No close on short/upward/horizontal/cancelled/multi-touch gestures; background close preserves the foreground app; close lifecycle and snapshot bounds remain intact. |
| Now playing | Observed title/artist, Previous/Play/Pause/Next and validated return to Music/Video/Podcasts in the volume panel; locked transport and bounded landscape expansion. | Actual host state remains authoritative, callback reentrancy cannot reuse a stale source/document/link, player navigation does not restart audio, disabled controls match transport capability. |
| Application bar | A single typed descriptor carries Default/Mini mode and background opacity into native rendering and page layout. | Opaque bars reserve the collapsed extent; translucent bars overlay content; command ink/hit targets remain intact; expansion preserves page/scroll geometry. |

The SDK example demonstrates all three opacity choices and mode switching without being added to the normal installed app catalog. Photos is the first production consumer of a translucent viewer bar; its fixed half-opacity is an explicit design adaptation, not a recovered original OS constant.

## Candidate gates

The [browser and desktop run](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313448) completed successfully on its first attempt. Its build job passed **542 Rust tests**, **91 JavaScript tests**, and **133 rendered interaction groups** with **243 captures**, `passed: true`, and `errors: []`. The rendered suite took **456.992 seconds**; this is test-suite duration, not an application performance measurement. [The unmodified result file](candidate-results.json) and [artifact/file fingerprints](candidate-files.json) are retained.

The general Rust run leaves one Linux private-session-bus integration test ignored; the Linux native job runs that test explicitly under its required bus and passes. It is not reported as a zero-ignored general run. Separate native jobs also pass their platform boundaries and link the complete host:

| Native job | Portable boundary tests | Launcher tests | Shared service tests | Other proof |
| --- | ---: | ---: | ---: | --- |
| [Linux](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313448/job/141300437773) | 36 passed, 1 ignored | 9 passed, 1 ignored | 17 passed | Dedicated private-bus media test passes; complete host linked. |
| [Windows 2022](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313448/job/141300437720) | 33 passed | 6 passed | 16 passed | Compiler/header preflight and complete host link pass. |
| [macOS](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313448/job/141300437831) | 32 passed | 5 passed | 17 passed | Complete host, including native media provider, linked. |

These jobs overlap the broad suite and are not summed into a synthetic distinct-test total. The Windows original-emulator artifact is a host-prerequisite inspection, not evidence of a running original Windows Phone guest.

Both [Android gates and the iOS gate](platform-verification.md) also pass against this same candidate source tree. Android includes actual ARM64 app/HOME packages, an API 36 mounted UI run, native HOME/notification/call fixtures and restoration of roles/listeners. iOS includes standard and carrier-feature builds, simulator UI/URL/hardware-key flows and Contacts transactions. Their own [Android](android-verification.json) and [iOS](ios-verification.json) records preserve exact run attribution, artifacts and limits. Those existing native flows do not establish that the new Apps, recents, mini-player and opacity gestures were exercised on physical Android/iPhone hardware.

### Rendered and visual review

The [visual review](visual-review.md) retains thirteen unmodified candidate screenshots and their native geometry snapshots. The recents preview width is approximately 54% of the shell, with approximately 19.5% neighboring-card exposure, matching the proportions in the retained original reference. The candidate remains adapted to the host's taller aspect ratio and virtual navigation rail.

The [application-bar pixel report](appbar-opacity-pixels.json) verifies the selected half-opacity composition in both themes, full-contrast foreground command pixels, opaque expansion and unchanged image aperture. The dark sample differs from rounded expectations by at most one channel value; the light sample matches exactly. This verifies the chosen presentation contract, not a recovered original Photos opacity constant.

New browser flows also use actual local WAV playback and observed host state to exercise pause/resume, queue bounds, metadata return and locked controls. The short-landscape fixture deliberately supplies a paused observation to test scrolling and reachability; it is not attributed as an audio playback test. Search verifies editor focus, Back ordering and catalog restoration. Recents uses native pointer input and horizontal snapping, including downward dismissal and noncloseable Start behavior.

| Candidate artifact | ID | SHA-256 |
| --- | ---: | --- |
| UI verification ZIP | `15306016527` | `30386e423680e6bf8893d4f6a728dd966848a2052c053bc7cdd9c7f9d4683d4f` |
| Compiled app ZIP | `15304869725` | `f2e65d5399ab6b2281681fdfa366d28587668e5d5d77e88c29f7a668c9830a86` |

Both archives were downloaded and independently hash-checked. Selected images/results are committed because Actions artifacts expire; the complete run remains the source of the broader capture set.

## Main publication

The [main publication run](https://github.com/FerroUI/WindowsPhone/actions/runs/46251364194) passed and deployed runtime `654f0c5` to [the public application](https://ferroui.com/WindowsPhone/). It independently passed **542 Rust tests** (one environment-dependent test ignored), **91 JavaScript tests**, and **133 rendered groups with 243 captures**, `passed: true` and `errors: []`. The fresh rendered suite took **480.242 seconds**. [The unmodified main results](main-results.json) have SHA-256 `42ca7cf5d99e37c9fcad60dbc57b79a096097b5fb17ad7fd40d0b914418fdd3e`. Candidate platform results retain their own attribution; main did not rerun skipped native/mobile jobs.

The compiled artifact `15306983283` has SHA-256 `4141c29153a27de8dd65f0c07b69a029ba130391dbe5908b78cdc1dfcd1febbc`; the UI artifact `15307381551` has SHA-256 `2cb98e3128ec7899080f2e06170cbbf51106fe6f98d240b489eaa7ef4b485ac4`. Both archives were downloaded and independently hash-checked. The compiled page and scoped service worker both carry the `654f0c5` marker.

[Direct public delivery verification](public-delivery.json) passed **41 of 41 requests**: the root page, all 39 generated precache entries and the service worker. Every response returned HTTP 200 and matched the compiled artifact's bytes and SHA-256; required HTML/JavaScript/CSS/WASM/manifest MIME types passed. The deployed WASM has SHA-256 `040d36b8aab0947c4b45612d9858a89a916627125d197cab8224d26fd57bc118`. These are actual public HTTP checks, not a second claim of live-site browser interactions. [The publication record](publication-verification.json) ties the jobs, artifacts, runtime and public responses together.

## Local verification and integration corrections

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

JavaScript syntax checks and `git diff --check` passed before candidate publication. The local Chromium preview could not start because the environment supplied a launcher without its browser binary; local native/headless results are not relabeled as local rendered evidence. Rendered proof comes from the passing CI run above.

Local native builds use the pinned Rust 1.99.0 and FerroUI `67abfe779f0ac28186d65dfd500565cb545fe765`. An initial parallel build exhausted available memory, and a subsequent serial attempt exhausted scratch disk space; only disposable outputs from this checkout were removed before serial verification resumed. These were build-environment failures, not passing tests.

## Preceding follow-up

The preceding orientation/atomic-fixture follow-up was reviewed separately and merged as [PR #9](https://github.com/FerroUI/WindowsPhone/pull/9), producing main `5a1272f756256fa5b53d3a284fd0c8fd4c66c96f`. Its accepted candidate was `4ad91612cbb1dcbcccd2f18d4770410a3ecb7744`; [browser/native run 46195416231](https://github.com/FerroUI/WindowsPhone/actions/runs/46195416231) produced 125 rendered groups and 229 captures with no recorded browser errors. Its Android mounted, Android package and iOS runs have their own candidate attribution. Those totals are not attributed to this new implementation.

Its [main publication run 46245846869](https://github.com/FerroUI/WindowsPhone/actions/runs/46245846869) independently passed 125 rendered groups and 229 captures in 492.913 seconds, with no recorded browser errors, and deployed successfully. The UI artifact `15305660411` has SHA-256 `e3b4010da7ea4d096d9033b4db76e77c707492379d60d9dc97539e181f0c2c1e`; compiled artifact `15305207309` has SHA-256 `04972b9d3b2cb1d826a70b8cd5044f8dc40bfc303322dd7b08a73fe98f573c8d`. Both were independently hash-checked. [The preceding public delivery record](preceding-public-delivery.json) confirms 41 successful HTTP/byte/MIME comparisons against that compiled artifact: root page, 39 precache entries and the scoped worker.

## Remaining fidelity boundaries

The [ranked follow-up review](remaining-parity-work.md) identifies concrete source gaps: restricted Camera activation while locked, locale-aware Apps grouping and wide Panorama sections, followed by reference-dependent motion and typography/control-resource calibration. It distinguishes implementation work from missing reference or hardware evidence.

No original Windows Phone guest was booted in this pass. The reference recents image supports composition, while exact original timing, tint, Start chronology and simulated-versus-physical navigation-rail cropping remain unverified. Selawik and available system fonts do not establish Segoe WP pixel parity. Application-bar expanded/high-contrast opacity overrides and Photos' half-opacity are documented choices. Original wheel/Panorama physics, private SDK state brushes, locked-camera gallery restrictions, OS privileges and retired cloud services remain separate work. Browser/native regression results cannot establish complete original-device or physical-hardware parity.

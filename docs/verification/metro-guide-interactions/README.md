# Metro guide interaction refinement

This pass uses the user's supplied Microsoft *UI Design and Interaction Guide for Windows Phone 7*, July 2010 Version 2.0, to close concrete interaction gaps. The target remains **Windows Phone 8.1 Update (2014)**. The [reference map](reference.md) binds each behavior to printed and PDF page numbers, records the attachment's SHA-256, and separates later Windows Phone rules and implementation choices. The PDF and its extracted text are not redistributed here.

## Implemented contracts

| Area | Change | Lifetime and input contract |
| --- | --- | --- |
| Application bars | Upward portrait touch/pen reveal for Default and Mini; typed lowercase text-menu items; lowercase generated overflow; People, OneNote and SDK-example adoption | Native taps remain commands, rejected drag tails cannot click, and expanded menus retain native scrolling. Coverage, route, host, bounds and unload changes retire a pending reveal. Opacity/content reservation and retained command instances remain unchanged. |
| Start and Apps | Noninteractive overlay scroll indicators, including the native virtualized app list | Actual presenter/extent/offset geometry; every movement including inertia restarts a one-second idle interval. Explicit primary-scroll-owner selection excludes the search editor. No input, focus or layout space is taken. Epoch and visibility changes cancel old timing. |
| Power | Separate display-off and waking-locked states | Both preserve the covered app's route, native draft and journal. Wake does not unlock. These are in-app presentation states, not host-device power or authentication. |
| Camera | Typed registered launch/shutter commands; a hold over one second admits restricted capture from lock or display-off | Camera overlays the covered app. Gallery, ordinary app activation and recent apps cannot escape the lock. Back returns to the lock; explicit unlock restores the covered page. Menu state is isolated. Host hide/close, epoch/provider changes and reentrant callbacks invalidate held/queued work. |
| Browser capture | Generation-bound preview and capture completion, including asynchronous JPEG encoding and asset save | A retired sensor request cannot restore a stream; a retired save removes its orphaned asset. In-flight shutter work is serialized. Synthetic video coverage exercises the real browser media adapter without requesting a physical camera. |
| Photos | Retained native viewport at fit and zoom; release-based double tap; continuous midpoint pinch; native one-finger pan/inertia; fit-level photo paging | Scale and offset are finite and bounded. Existing native panning can become a pinch without a stale first-finger anchor. Privacy/host/resize/third-contact cancellation consumes held tails; photo/source/document changes own fresh input. Reset during temporary route inactivity is reconciled before fresh input. |

## Validation status

Local affected-package verification passed **247 Rust tests** across eight packages and **92 JavaScript host tests**, with no failures. [The local record](local-validation.json) retains package counts, commands and log hashes; the final candidate CI will bind its own results to an exact commit. Rendered Chromium, Windows/macOS/Linux linking, mobile gates and publication will be recorded only after their jobs complete. Earlier test counts and the currently published runtime belong to the [preceding shell navigation record](../metro-shell-navigation/README.md).

Focused native validation uses:

```sh
cargo test --locked --no-fail-fast \
  -p phone-controls -p phone-sdk -p phone-system \
  -p phone-app-camera -p phone-app-photos -p phone-app-people \
  -p phone-app-onenote -p phone-app-sdk-example --lib -- --nocapture --test-threads=1
node --test scripts/*.test.mjs
```

The publication workflow also includes Camera's new native tests. Four new browser modules exercise real native input: application-bar reveal, scrolling indicators, Power/restricted Camera, and Photos gestures. The existing power/locked-playback scenarios now wake the locked display explicitly. The Photos opacity scenario verifies a retained fit-level scroll owner instead of expecting its removal.

## Evidence boundary

The attached guide establishes gesture and presentation contracts. The source map labels application-chosen distances, dimensions, zoom factors and timing separately. Native test rendering is FerroUI; rendered browser fixtures run the recreation. Neither is an original Windows Phone capture. No original guest was booted in this pass, and no 100% visual/feature-parity claim follows. [Remaining work](remaining-parity-work.md) distinguishes implementable structural gaps from original-resource/device comparison and platform/service limits.

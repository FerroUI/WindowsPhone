# Android and iOS platform verification

Reviewed **29 November 2026** for [PR #10](https://github.com/FerroUI/WindowsPhone/pull/10). All three candidate platform workflows completed successfully on their first attempt. The records below cover the existing Android emulator and iOS Simulator flows, build contracts and artifact review. New shell interaction evidence is recorded separately in [the follow-up overview](README.md).

## Source provenance

| Identity | Value |
| --- | --- |
| Candidate head reported by all three workflow runs | `88d43890773f7d9c562dbe4aeca66159d96ad884` |
| Actual CI checkout, from checkout logs and artifact attribution | `33e474e69f4708ba57f488c1f6bb6d7e36070999` — GitHub PR synthetic merge |
| CI checkout parents | Base `5a1272f756256fa5b53d3a284fd0c8fd4c66c96f`, then candidate `88d43890773f7d9c562dbe4aeca66159d96ad884` |
| Merged main commit | `654f0c5db7d0cfb5e548cc44e90c24bfeae21b11` |
| Identical candidate, CI-checkout and merged-main tree | `a0581a6e952049614ac0411100f9ec488fcd309f` |
| Pinned FerroUI submodule | `67abfe779f0ac28186d65dfd500565cb545fe765` |
| Pinned Rust toolchain | `1.99.0` |

The candidate and CI-checkout trees were checked through Git commit metadata; the merged-main tree was checked in the repository. These are candidate workflow results with equivalent merged source, not a claim that these run IDs executed against the final main commit or published deployment. Complete attribution, observed outcomes, hashes and limits are retained in [android-verification.json](android-verification.json) and [ios-verification.json](ios-verification.json).

## Candidate gates

| Workflow / exact run | Exact job | Passed scope |
| --- | --- | --- |
| [Verify Android hosts — 46248313380](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313380) | [android — 141300437536](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313380/job/141300437536) | **135 Java contract assertions, 8 Python tests, 8 Rust library tests.** ARM64 application and separate HOME-launcher debug APKs; embedding without default features; manifests, package/role/SDK declarations, `JNI_OnLoad`, ELF and APK ZIP 16 KiB alignment. All 20 job steps succeeded. |
| [Verify Android mounted UI — 46248313429](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313429) | [android-ui — 141300437494](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313429/job/141300437494) | **135 Java contract assertions, 57 Python tests, 8 Rust library tests; 13 MMS codec assertions with 0 RF requests.** Both x86_64 APK variants mounted in a private API 36 emulator with software graphics. Native geometry, Start/Wallet/Back, HOME reentry, cold-Start SMS badge, notification bootstrap/revocation, restored access and incoming-call ownership passed. All 23 job steps succeeded. |
| [Verify iOS host — 46248313428](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313428) | [ios — 141300437517](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313428/job/141300437517) | **11 smoke-verifier and 11 failure-collector Python tests; 12 Rust library tests in each of the standard and optional-carrier configurations.** Both UIKit builds, physical-target Swift typecheck and both Objective-C feature modes passed. **1 native XCTest** exercised 6 system-open activations and 4 actual navigation taps; **7 simulator device checks** passed. All 17 job steps succeeded. |

Counts describe each gate. Repeated Android contract/package/Rust checks and the two iOS feature configurations must not be summed as distinct test cases. Android's 19 screenshots and 30 listed observation JSON files are evidence-file counts. iOS ran with Xcode **26.6 / 17F113**, an iPhone 11 simulator on **iOS 26.5**, and target `aarch64-apple-ios-sim`. Native iOS smoke used the optional-carrier simulator bundle; hardware taps were **Search → Back → Search → Start**. No workflow rerun or failing-test retry was observed in these records.

## Artifacts and integrity

| Artifact / exact ID | Expires, UTC | Integrity review |
| --- | --- | --- |
| [phone-android-arm64-debug — 15305034557](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313380/artifacts/15305034557) | 2026-12-02 09:49:26 | GitHub digest and producing-job evidence; APK archive not downloaded. |
| [phone-android-x86_64-debug — 15304559731](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313429/artifacts/15304559731) | 2026-12-02 09:54:28 | GitHub digest and producing-job evidence; APK archive not downloaded. |
| [phone-android-x86_64-ui — 15305790208](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313429/artifacts/15305790208) | 2026-12-02 09:54:37 | Downloaded ZIP SHA-256 independently matched GitHub's digest; result, source head, selected observations, restoration evidence and two screenshots reviewed. |
| [ios-verification — 15305487188](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313428/artifacts/15305487188) | 2026-12-06 09:58:10 | Downloaded ZIP SHA-256 independently matched GitHub's digest; logs, runtime observations, device results and seven screenshots reviewed. |
| [phone-ios-simulator — 15305293310](https://github.com/FerroUI/WindowsPhone/actions/runs/46248313428/artifacts/15305293310) | 2026-12-02 09:58:12 | Artifact API and upload-log digest; application archive not downloaded. |

Full SHA-256 digests, byte sizes, creation/expiry timestamps and the distinction between downloaded verification archives and uninspected application archives are preserved in the JSON records. Artifact filenames inside those records refer to each extracted artifact root. Review-machine download and extraction paths have been removed; the source-report hashes preserve attribution to the original review records. Download links remain subject to the recorded expiry times.

## Observed rendering and runtime evidence

The Android visual sample comprises `app-start.png` and `device-action-center.png`. Start tiles and the notification fixture are visible within Android-owned safe areas at **360 × 720 logical points**, scale **2**. Separately inspected observations show the SMS unread badge, notification grant/revocation, active and ended call ownership, and restoration of HOME/SMS/dialer roles and notification-listener authority.

The iOS visual sample comprises Start, Cortana Search, the Back button, device settings, the populated Phone dialer, People device panorama and Start after the final native tap. The reviewed frames show mounted, legible surfaces at **414 × 896 logical points**, scale **2**. A separate pixel check confirms nonempty Back/Start/Search ink in all 11 retained full-screen captures; it does not measure original-system visual equivalence. Runtime observations retain one process, launch and scene identity throughout the activation/navigation sequence. Contacts create/read/update/delete completed without cleanup errors, and the simulator correctly refused a physical-brightness write.

## Limits

- These native flows do **not** exercise the newly added Apps-list search, recents swipe gestures, now-playing mini-player pointer scenarios or app-bar opacity pixel matrix. Their browser and headless evidence belongs to separate gates.
- Android ARM64 has build/package evidence only. Mounted execution uses an API 36 x86_64 emulator, not OEM hardware or a physical SIM/carrier network. Private-emulator role selection does not establish human chooser consent/denial or OEM permission behavior. Incoming-call teardown used simulated remote hangup, not the native End button. MMS coverage is a bounded codec contract with no RF requests, not real carrier send/receive qualification.
- iOS coverage is Simulator evidence. The physical-target Swift typecheck and optional-carrier build do not establish signed-entitlement or physical-iPhone qualification. Carrier roles remained unavailable; physical brightness remains `requires_device_qualification`. No calls or messages were sent.
- Neither gate establishes broad physical-device lifecycle, Bluetooth/headset behavior, store distribution readiness or complete Windows Phone 8.1 Update visual, timing and behavioral parity. Android and iOS retain their host system authority and safe areas. The screenshot samples establish mounted rendering only.

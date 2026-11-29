# Windows Phone reference and fidelity specification

## Target release

The visual and interaction target is **Windows Phone 8.1 Update (2014)**, including live folders. The original `system` / `applications` Settings pivots are retained. Update 2 and Windows 10 Mobile introduced later designs, and are not the target. This document describes requirements and reference evidence; it does **not** certify complete visual or feature parity.

The [Metro design evidence](metro-design.md) adds exact primary-source metrics, a 480→400 coordinate conversion, animation constants and an acceptance matrix. The [original emulator guide](original-emulator.md) records the current environment probe and a Windows/Hyper-V capture procedure. No original Windows Phone emulator was run in this session; current rendered implementation verification is tracked separately in [parity.md](parity.md#metro-and-outlook-refinement).

## Original behavior

| Surface | Reference behavior | Implementation consequence |
| --- | --- | --- |
| Start | An optional image shows through supported transparent tiles. | Keep the dark/light background visible between tiles; align one image across tile interiors and preserve opaque branded tiles. [1][29] |
| Live folders | Drag a tile over another, name the folder, then expand it to arrange and resize children. Children keep their live content. | Preserve child identity and data; expand folders inside Start rather than in a generic modal. [2] |
| Pinned content | Folders can include apps, people, websites, maps, notes and other pinned items. | Model destinations separately from tile presentation. [3] |
| Navigation | Start and the alphabetical Apps list are adjacent horizontal views; Apps offers search and letter jumps. Grouped lists retain a header until the following header pushes it away. Back traverses history; holding Back exposes recent apps. | Keep a navigation journal and per-app state; derive letter jumps and sticky push-off from measured native layout. [4][27] |
| Tiles | Small, medium and wide; holding enables move, resize and unpin. Press/selection tilt supplies location-sensitive feedback. | Keep layout/input bounds stable while projecting content; validate motion against original-device traces. [4][26] |
| Live tile content | Photos cycle through pictures, People tiles change individual contact images, and wide tiles expose app-specific information. | Use stable keyed content and bounded, staggered updates. Disable animation for reduced motion and Battery Saver; this does not recreate an OS background-agent service. [21] |
| Lock | Drag upward to unlock; a photo background, five quick-status slots and one detailed-status provider are configurable. | Implement reversible drag and provider-driven status. A locked camera originally restricted gallery viewing/deletion until unlock; that behavior remains a fidelity gap. [4][19] |
| Action Center | Pull down from the top; partial opening exposes quick actions. Notifications support app-group dismissal and a two-finger clear gesture. | Keep the drawer separate from navigation history, preserve deep links and distinguish per-app Action Center/banner/sound/vibration preferences. [5][19] |
| Volume | Hardware keys open volume controls; an arrow expands them. Ringer/notifications and media/apps have independent channels, icon-based mute and a vibration toggle. | Retain independent stored levels while muted and map only supported application audio behavior to the host. [18] |
| Messaging | Conversations support contact selection, held-message forwarding/deletion and thread selection. Unfinished messages can be revisited. | Preserve recipient identity and draft state; separate local thread operations from host SMS handoff and delivery. [17][20] |
| Mail | Unread messages use a distinct color; tapping the left side of rows exposes selection checkboxes. Details offer reply/forward/delete. | Share reusable selection behavior while keeping mail mutations atomic. Account synchronization is a separate service boundary. [17] |
| Application bar | One to four primary icon actions sit at the bottom; a separate ellipsis exposes labels and text commands. Default and Mini extents are 72 and 30 reference units. | Keep command slots separate from ellipsis, overlay expansion without activating content below, and close it through shared Back handling. [6][41] |
| Pivot and Panorama | In-app sections are reached horizontally, with strong typographic hierarchy. Pivot is cyclic; Panorama uses independently moving title/background/content layers. | Give native pivot panes separate finite vertical scrollers, avoid competing horizontal recognizers, and preserve layered Panorama composition as a distinct requirement. [6][42] |
| Browser | IE11 offers unlimited tabs, frequent sites, favorites, history, Reading View and pinned sites. The address-bar button can be assigned to tabs, favorites or refresh. | Persist local tabs and app-initiated navigation journals; expose the address shortcut and external-open path. Explicitly document local bounds and the host's cross-origin navigation boundary. [7][22] |
| Keyboard | Word Flow includes gesture trails, suggestions, contextual correction and contact names. | A host keyboard is a compatibility choice, not full Word Flow parity. [8] |
| Files | Browse phone/SD content, search, create folders, copy/move files, rename/delete and share. Folder properties report storage use; the guide explicitly excludes copying/moving folders. | Preserve selected-file actions and hierarchy. Label local document measurements accurately; folder copy/move is not an original parity requirement. [15][16][17] |
| Calendar | Daily, weekly, monthly and yearly views; period swipes; month/day drill-down. More details includes duration, reminder, recurrence and availability. | Share occurrence queries between native views, Start and lock; preserve single-occurrence versus series edits. Account colors/sync, tasks and calendar weather remain separate gaps. [17][24][25] |
| Alarms | Change snooze duration while an alert is visible; Back snoozes an alarm for two minutes. | Keep transient alert/snooze state separate from stored definitions, and preserve the interrupted draft. Foreground app timing cannot reproduce OS wake-up. [17] |
| Pickers | Windows Phone date/time pickers have phone-specific presentation and interaction, distinct from desktop Windows. | Retain native selection and binding while tracking full-screen phone composition as unfinished; styling a WinUI popup is not visual parity. [28] |
| Office | Recent/places views; New offers Word and Excel. PowerPoint opens existing presentations for text and note edits. | Preserve the original creation boundary; provide real package interchange and explicitly identify unsupported structures/cloud services. [17][31] |
| Excel | Select a range and choose AutoSum sum/average/max/min/count; an aggregate result follows the selection. Formatting, charts and worksheet navigation also exist. | Implement validated native range commands and document remaining touch handles, formatting/chart and selection-gesture gaps. [17][30] |

## Visual implementation principles

The user's supplied *UI Design and Interaction Guide for Windows Phone 7*, July 2010 Version 2.0, was inspected on 29 November 2026. Its [provenance and printed/PDF page map](verification/metro-guide-interactions/reference.md) records the exact attachment hash and the application-bar, scroller, zoom and hardware-button contracts used in the next implementation pass. This is prerelease WP7 evidence; later WP8/WP8.1 behavior takes precedence where versions differ. The original PDF and its extracted text are not redistributed in this repository.

Microsoft's Metro guidance emphasizes content, typography, negative space and consistent navigation. The original design templates include Segoe WP. [6][9] The app uses a dedicated Metro theme over FerroUI's WinUI control infrastructure. Square surfaces, monochrome icon geometry, large lightweight headings, neighboring pivot labels and bottom application commands should remain consistent across apps.

Exact pixel parity requires comparison at the same logical resolution, font availability and scaling as original hardware. Screenshots, original device captures and measured interaction traces should be used before describing any surface as pixel-identical. The cited material establishes behavior; it does not establish an exhaustive metric table for every model and release.

### Measured source baseline and current adaptation

The Microsoft Windows Phone Toolkit source examined is the August 2013 release at commit `4e4fd5d36c769c004f7ccc7daf78a5ffb8ef18df`. It supplies authentic WP7/WP8 control/motion evidence, not the private WP8.1 shell implementation. [39] The current adaptation uses its position-dependent tilt formula, 25-reference-unit maximum depression and default 200 ms delay/100 ms linear return. Plain incoming turnstiles use a left-edge rotation center, a centered camera, forward −80°/backward +50° and 350 ms exponential-out factor 6. Silverlight's camera is 1000 units from the element plane independently of the rotation center. [43]

Theme resources establish Segoe WP variants, reference font sizes, margin/overhang values and 3-unit borders. [40] At the recreation's 400-unit design width, the explicit conversion is 5/6; durations and rotation angles do not scale. The exact default CheckBox/RadioButton templates and TextBox ARGB state values have not been recovered here. Native control semantics and measured Toolkit switch geometry improve the implementation but do not establish those missing visual details.

Only incoming page turnstiles are implemented in this pass. Outgoing-page retention/choreography and complete Panorama remain open. The native cyclic Pivot integrations in Battery Saver, Data Sense and Games, shared application-bar overlays and native selection bindings are undergoing current build/rendered verification. Outlook's explicit local draft save/reopen/delete flow is a useful `AppStorage` feature; it is not evidence of original Exchange, IMAP or Microsoft account behavior. Historical test totals continue to apply to their cited revisions.

## Browser and service boundaries

The shell and local data workflows can be reproduced as an application. A browser application is not the Windows Phone operating system. The following distinctions remain explicit:

| Feature | Boundary |
| --- | --- |
| Phone and messaging | Local history, drafts and composition can persist. Host `tel:` / `sms:` handoff does not provide an internal cellular stack or delivery confirmation. |
| Radios and system controls | Wi-Fi, Bluetooth, flight mode and related settings inside the shell do not manage the host operating system's radios. |
| Store | Bundled app enable/disable is distinct from original Store downloads or execution of arbitrary XAP/APPX packages. Microsoft ended Windows Phone support and stopped distributing updates to Windows Phone 8.x. [10][11] |
| Cortana and accounts | Local search and commands must be distinguished from live external assistants, account authentication and cloud synchronization. |
| Camera | Actual capture uses browser media access; HTTPS and permission are required. Denial, missing hardware and an unanswered prompt are handled states. [12] |
| Contacts | Local contact data is independent from the host address book. Browser Contact Picker support is limited and only shares entries selected by the user. [13] |
| Web pages | A site may prohibit embedding using `X-Frame-Options` or CSP; opening externally remains available. [14] |
| Alarms and lock | Shared Rust foreground checks and an in-app lock do not replace OS background alarms or device authentication. Browser alerts use a synthetic ringer-scaled tone; the desktop audio adapter is absent. |
| Notification preferences | Action Center filtering is active. Saved per-app banner, sound and vibration flags do not currently produce independent host alerts. |
| Battery and storage | Optional host battery observations may be unavailable. Local JSON document sizes are not physical phone capacity, per-app power usage or carrier data usage. |

## Interaction verification

- Scroll Start vertically without activating a horizontal navigation gesture.
- Move between Start and Apps repeatedly and retain scroll positions.
- Pin, hold, resize, reorder and unpin a tile; reload and verify persistence.
- Create, expand, rename and dissolve a folder without losing child destinations.
- Search Apps, clear the query and use a letter jump.
- Navigate inside an app, press Start, reopen it and retain its state.
- Open recent apps with a held Back key; switch or close a card; validate the remaining journal.
- Open Action Center above Start, an app and the lock screen; dismiss it without extra navigation.
- Activate a notification and select the intended destination.
- Scroll a pivot page and use its inputs without gesture interception.
- Press Back while an app-bar menu is open; close the menu before leaving the page.
- Cancel a partial unlock drag and complete a subsequent one.
- Resize with the keyboard open; retain access to controls and navigation.
- Deny camera access and test unavailable persistence without breaking the rest of the shell.
- Verify keyboard focus, readable contrast and reduced-motion behavior.
- Pull Action Center partway for quick actions, expand it, swipe one app's group and clear all with two parallel fingers. A stationary or oppositely moving second finger must not clear all.
- Pan an Excel worksheet horizontally without activating Office hub pivots.
- Open two browser tabs, navigate independently, go Back and branch history; close the last tab and verify the old host page stops.
- Resize with a browser tab list or menu open and keep that state intact.
- Mute and unmute each volume channel without changing the other's level; keep the panel open during a slider drag.
- Change a lock status provider, close the settings page and verify the selected content on the lock screen.
- Hide one app's Action Center items without deleting them, then show and dismiss that app's group.
- Select several local mail items, delete them, restore one from deleted items and permanently delete another.
- Compose a multiline Outlook draft, explicitly save, edit/cancel/discard, switch apps and reload; verify the saved copy and imported mailbox folders remain intact. Opening the host mail app must not create a sent-mail entry or delete the local draft.
- Compare center/edge/corner tilt, incoming forward/backward turnstiles, native checkbox/radio/switch keyboard and drag behavior, and cyclic pivot wrap with vertical scrolling. Keep Toolkit-constant checks separate from original WP8.1 device comparison.
- Search a thread by body text, forward a held message, cancel composition and delete only that message.
- Pan day/week/month/year Calendar periods; inspect inline month appointments and separate overlapping day-view hit regions.
- Edit one recurring occurrence without changing its neighbors; cancel native picker/editor changes; reload all-day/repeat/reminder preferences.
- Interrupt a draft with an alarm, snooze using Back and the duration chooser, then restore the exact draft; open a recurring reminder on its actual date.
- Scroll a long Start layout and compare shared wallpaper alignment; press different tile positions without changing input bounds, including reduced-motion/Battery Saver cases.
- Select an Excel range, create an aggregate outside it, find across sheets, sort values with a retained header, and reject formula relocation atomically.
- Inspect a generated document's actual package size; share a selected set without mutating its identifiers or silently including a stale selection.

## SDK, app data and Games reference boundaries

Windows Phone 8.1 supported both Windows Runtime and Phone Silverlight application models. Their lifecycle and system-task APIs should not be treated as a single source-compatible API. The FerroUI SDK borrows application concepts while defining its own Rust registration, retained UI and host contracts; it does not implement the original ABI or package runtime.

| Original concept | FerroUI phone implementation | Remaining boundary |
| --- | --- | --- |
| App lifecycle/state | Registration hooks for activation, deactivation, suspension, resume, closing and reset; app-private typed transient state. | No process tombstoning, OS scheduler or original PhoneApplicationService/WinRT ABI. |
| Application data | Bounded, versioned JSON namespaces included in the phone's portable backup. | No OneDrive roaming or separate Local/LocalCache/Temporary directory service. Original 8.1 backup distinguished those data locations. |
| Primary/secondary tiles | Manifest metadata, persistent app/path links and custom retained tile renderers; targets and content data restore together. | No original package restore queue, push channels or background-task registration. Apps must handle missing or obsolete path data explicitly. |
| User-selected files | Typed cancellable `choose_file`, bounded owned bytes and separate save/copy operations. | No original StorageFile ABI, future-access token service or provider continuation activation. The source selection is not an arbitrary write grant. |
| Games collection | Registry-based category discovery and separately compiled playable games. | The original Xbox pane, avatars, Gamerscore, achievements, friends, messages and service synchronization are separate features. |

Microsoft's original app-data and Start-screen backup guidance explicitly discusses restored games/settings and secondary tiles whose associated data may be missing. Those cases motivate the shared backup validation, canonical launch links and app-owned schema validation here. They do not establish equivalence with Microsoft's automatic cloud backup service. See references 32–36 below.

The original Microsoft Minesweeper was distributed as a downloadable Xbox game, with achievements, leaderboards and cross-device features. This repository's local Minesweeper and Tic tac toe are independent SDK applications; their presence is not a claim that these exact games were bundled in Windows Phone or that the original Microsoft Minesweeper interface/services have been reproduced. See references 37–38.

## Primary references

1. [Microsoft: Deep dive into Windows Phone 8.1 Start screen backgrounds, 29 April 2014](https://blogs.windows.com/devices/2014/04/29/deep-dive-windows-phone-8-1-start-screen-backgrounds/)
2. [Microsoft: Windows Phone 8.1 Update, 30 July 2014](https://blogs.windows.com/windowsexperience/2014/07/30/windows-phone-8-1-update-brings-cortana-to-new-markets-new-features/)
3. [Microsoft: Windows Phone folders, 5 August 2014](https://blogs.windows.com/windowsexperience/2014/08/05/windows-phone-folders-a-new-way-to-organize-your-start-screen/)
4. [Microsoft Mobile: Lumia with Windows Phone 8.1 Update 2 user guide, 2015](https://www.bhphotovideo.com/lit_files/294643.pdf), printed pages 11–17 and 32–35. Shared 8.1 behavior is used; the later Settings taxonomy is excluded.
5. [Microsoft: Action Center, 14 April 2014](https://blogs.windows.com/devices/2014/04/14/put-your-lumia-at-the-heart-of-windows-phone-action-center/)
6. [Microsoft MSDN Magazine: Windows Phone design and navigation, December 2011](https://learn.microsoft.com/en-us/archive/msdn-magazine/2011/december/windows-phone-how-to-translate-common-design-principles-to-the-windows-phone)
7. [Microsoft: Internet Explorer 11 for Windows Phone, 7 May 2014](https://blogs.windows.com/windowsexperience/2014/05/07/a-closer-look-at-internet-explorer-11-for-windows-phone/)
8. [Microsoft: Word Flow, 9 May 2014](https://blogs.windows.com/devices/2014/05/09/worlds-fastest-texting-word-flow/)
9. [Microsoft: Windows Phone design resources, 27 July 2010](https://blogs.windows.com/windowsdeveloper/2010/07/27/windows-phone-7-design-resources-ui-guide-and-design-templates/)
10. [Microsoft: Windows Phone 8.1 support ended](https://learn.microsoft.com/en-us/lifecycle/announcements/windows-phone-8-1-end-of-support)
11. [Microsoft: Windows Phone Store package and update lifecycle](https://blogs.windows.com/windowsdeveloper/2018/08/20/important-dates-regarding-apps-with-windows-phone-8-x-and-earlier-and-windows-8-8-1-packages-submitted-to-microsoft-store/)
12. [MDN: MediaDevices.getUserMedia](https://developer.mozilla.org/en-US/docs/Web/API/MediaDevices/getUserMedia)
13. [MDN: Contact Picker API](https://developer.mozilla.org/en-US/docs/Web/API/Contact_Picker_API)
14. [MDN: X-Frame-Options](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/X-Frame-Options)

15. [Microsoft: Introducing Files for Windows Phone 8.1, 30 May 2014](https://blogs.windows.com/windowsexperience/2014/05/30/introducing-files-a-file-management-app-for-windows-phone-8-1/)
16. [Microsoft Devices: Files official file manager, 9 June 2014](https://blogs.windows.com/devices/2014/06/09/files-official-file-manager-windows-phone-8-1/)
17. [Microsoft Mobile: Lumia with Windows Phone 8.1 Update user guide, 2015](https://www.bhphotovideo.com/lit_files/294642.pdf), printed pages 48–50 (alarms/calendar), 63 and 68–70 (contacts/messages), 74–76 (mail), 108–110 (Office) and 124 (Files). This is the Update guide, distinct from the Update 2 guide above.
18. [Microsoft: 4 ways to personalize the sounds on your Windows Phone, 19 June 2014](https://blogs.windows.com/windowsexperience/2014/06/19/4-ways-to-personalize-the-sounds-on-your-windows-phone/)
19. [Microsoft: 6 tips for using Lock screen and Action Center, 7 November 2014](https://blogs.windows.com/windowsexperience/2014/11/07/fast-not-furious-6-tips-for-using-lock-screen-and-action-center-on-the-go/)
20. [Microsoft: Lumia 430 reviewer guide](https://news.microsoft.com/wp-content/uploads/prod/2016/04/Lumia_430-ReviewersGuide.pdf), PDF pages 8–11 (hardware buttons, Action Center, Battery Saver and SMS merge/forwarding).
21. [Microsoft Devices: Making the most of Live Tiles, 23 September 2014](https://blogs.windows.com/devices/2014/09/23/making-live-tiles/)
22. [Microsoft: What's new in Internet Explorer 10 for Windows Phone, 7 December 2012](https://blogs.windows.com/windowsexperience/2012/12/07/whats-new-in-internet-explorer-10-for-windows-phone/), address-bar shortcut behavior retained in the 8.1 target.

23. [Microsoft Selawik source and known differences](https://github.com/microsoft/Selawik) and [release 1.01](https://github.com/microsoft/Selawik/releases/tag/1.01), the open Segoe UI replacement used as the portable font. Original Segoe WP metrics are a separate comparison target.

24. [Microsoft: Windows Phone 8.1 announcement, 2 April 2014](https://blogs.windows.com/windowsexperience/2014/04/02/cortana-yes-and-many-many-other-great-features-coming-in-windows-phone-8-1/), including the new week view and calendar period panning.
25. [Microsoft Devices: Get more out of your Windows Phone 8.1 calendar for Lumia, 15 May 2015](https://blogs.windows.com/devices/2015/05/15/get-more-out-of-your-windows-phone-8-1-calendar-for-lumia/), original month/inline-day screenshots and account calendar colors/synchronization. These images inform the target; they do not certify the recreated layout.
26. [Microsoft Visual Basic team: Windows Phone control tilt effect, 2 March 2011](https://devblogs.microsoft.com/vbteam/visual-basic-windows-phone-7-series-5-how-to-create-a-control-tilt-effect-application-for-windows-phone-7/), original platform interaction technique rather than a measured 8.1 device timing specification.
27. [Microsoft: Windows Phone 8 XAML LongListSelector, 23 May 2013](https://blogs.windows.com/windowsdeveloper/2013/05/23/windows-phone-8-xaml-longlistselector/), sticky headers, push-off and inactive jump groups.
28. [Microsoft: Tips and tricks for XAML controls in universal Windows apps, 22 July 2014](https://blogs.windows.com/windowsdeveloper/2014/07/22/tips-and-tricks-for-using-xaml-controls-in-your-universal-windows-apps/), Windows Phone jump-list and date/time picker behavior.
29. [Microsoft: Make your tiles transparent for Windows Phone 8.1, 19 May 2014](https://blogs.windows.com/windowsdeveloper/2014/05/19/developers-make-your-tiles-transparent-for-windows-phone-8-1/), the transparency requirement for Start backgrounds.
30. [Microsoft Devices: How and why — Excel Mobile on your Lumia, 4 June 2013](https://blogs.windows.com/devices/2013/06/04/how-and-why-excel-mobile-on-your-lumia/), range selection, five AutoSum choices, formatting and chart capabilities.
31. [Microsoft Devices: PowerPoint Mobile on your Nokia Lumia, 8 July 2013](https://blogs.windows.com/devices/2013/07/08/powerpoint-mobile-on-your-nokia-lumia/), existing-presentation editing and the absence of phone-side presentation creation.
32. [Microsoft: Back up and restore your app on Windows Phone 8.1, Part 2: App data, 6 June 2014](https://blogs.windows.com/windowsdeveloper/2014/06/06/back-up-and-restore-your-app-on-windows-phone-8-1-part-2-app-data/), both app models and app-data restoration.
33. [Microsoft: Common questions and answers about files and app data, Part 1, 19 June 2014](https://blogs.windows.com/windowsdeveloper/2014/06/19/common-questions-and-answers-about-files-and-app-data-part-1-app-data/), Local, LocalCache, Temporary and roaming distinctions.
34. [Microsoft: Common questions and answers about files and app data, Part 2, 20 June 2014](https://blogs.windows.com/windowsdeveloper/2014/06/20/common-questions-and-answers-about-files-and-app-data-part-2-files/), picker consent, read access and storage abstractions.
35. [Microsoft: Backup and restore your app on Windows Phone 8.1, Part 1: Start screen, 4 June 2014](https://blogs.windows.com/windowsdeveloper/2014/06/04/backup-and-restore-your-app-on-windows-phone-8-1-part-1-start-screen/), primary/secondary tile metadata and missing restored data.
36. [Microsoft: PhoneApplicationService](https://learn.microsoft.com/en-us/previous-versions/windows/apps/ff707299(v=vs.105)), Phone Silverlight lifetime/state APIs; this is not the separate Windows Runtime application ABI.
37. [Microsoft: What's new for gamers in Windows Phone 8, 12 December 2012](https://blogs.windows.com/windowsexperience/2012/12/12/whats-new-for-gamers-in-windows-phone-8/), Games Hub collection, Xbox pane, avatars, achievements, friends and notifications.
38. [Microsoft: Gaming classics arrive on Windows Phone, 27 December 2013](https://blogs.windows.com/windowsexperience/2013/12/27/microsoft-gaming-classics-solitaire-mahjong-and-minesweeper-arrive-on-windows-phone/), downloadable Minesweeper, Solitaire and Mahjong, including their original connected Xbox features.
39. [Microsoft Windows Phone Toolkit, pinned August 2013 source](https://github.com/microsoftarchive/WindowsPhoneToolkit/tree/4e4fd5d36c769c004f7ccc7daf78a5ffb8ef18df), control templates, tilt and transition storyboards. This predates the WP8.1 Update target.
40. [Microsoft: Theme resources for Windows Phone](https://learn.microsoft.com/en-us/previous-versions/windows/apps/ff769552(v=vs.105)), typography, thickness, brush identities and text styles.
41. [Microsoft: Application bar guidelines](https://learn.microsoft.com/en-us/previous-versions/windows/apps/ff431813(v=vs.105)), command/menu behavior; [DefaultSize](https://learn.microsoft.com/en-us/previous-versions/windows/apps/hh312738(v=vs.105)) and [MiniSize](https://learn.microsoft.com/en-us/previous-versions/windows/apps/hh312716(v=vs.105)) give original extents.
42. [Microsoft: Pivot guidelines](https://learn.microsoft.com/en-us/previous-versions/windows/apps/hh202919(v=vs.105)) and [Panorama guidelines](https://learn.microsoft.com/en-us/previous-versions/windows/apps/hh202912(v=vs.105)), cyclic sections, gesture constraints and independent panorama layers.
43. [Microsoft MSDN Magazine: Projection Transforms Sans Math, April 2010](https://learn.microsoft.com/en-us/archive/msdn-magazine/2010/april/ui-frontiers-projection-transforms-sans-math), Silverlight rotation order, separate rotation center and centered 1000-unit camera.
44. [Microsoft: Windows SDK archive](https://learn.microsoft.com/en-us/windows/apps/windows-sdk/downloads-archive), original phone SDK/emulator package listings and prerequisite references. Listing availability does not establish that every installer payload still works or that an image has booted.
45. [Microsoft BUILD2011: Windows Phone user experience design](https://learn.microsoft.com/en-us/shows/build-build2011/app-832t), original design rationale. Selected caption ranges and one actual video frame were inspected; see the precise [inspection record](metro-design.md#video-inspection-record).

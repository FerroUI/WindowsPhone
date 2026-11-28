# Metro display orientation and retained Photos hub

This pass continues the Windows Phone 8.1 Update recreation from `e4b6ab9`.
That predecessor's [main build and Pages deployment](https://github.com/FerroUI/WindowsPhone/actions/runs/45993575202) succeeded. Its evidence remains separate from the changes here.

## Implemented behavior

- Application registrations declare portrait or portrait/landscape support, with a route-specific callback taking precedence over the app default. Existing registrations remain portrait. Photos opts in its selected-photo viewer; Office opts in document routes; the SDK example demonstrates the public contract. People Panorama and shell pages retain portrait coordinates.
- A shared SDK layout resolver distinguishes a real handheld browser/native host from the desktop device frame. Optional host observations identify the physical steering edge. Width alone does not choose left or right.
- Eligible landscape pages use a 60-unit side application bar beside the steering buttons. Mini requests use Default in landscape. Expansion retains native command instances, reserves stable content space, and reveals inward captions and bounded scrollable commands. Shared `content_page`, `page` and `panorama_page` own the layout and dismissal surface.
- Portrait-only pages use one native layout transform for the screen, chrome and input. Rotation keeps retained application state and retires old gesture/capture coordinates. Full-page pickers cancel staged values when their orientation changes. Ordinary same-axis resize keeps the existing picker transaction.
- Browser observation uses Screen Orientation and legacy iOS facts; Android uses foreground display rotation; iOS uses the unambiguous foreground key-window scene's interface orientation. Unsupported or ambiguous observations stay unknown. Runtime replacement retires stale orientation facts.
- Photos uses a native cyclic Pivot with separate all/albums/favorites panes and bounded retained scroll anchors. Album content, membership editing and the chooser stay outside hub paging. Viewer zoom measures the actual image aperture; changing orientation or command expansion does not discard photo state.

## Source facts and adaptations

Microsoft's [Application Bar guidance](https://learn.microsoft.com/en-us/previous-versions/windows/apps/ff431813(v=vs.105)) specifies a vertical landscape bar, fixed 72-reference-pixel extent, Default mode in landscape, and content reservation for opaque bars. At this project's existing 400/480 scale, that extent is 60 units. Microsoft's [Panorama guidance](https://learn.microsoft.com/en-us/previous-versions/windows/apps/hh202912(v=vs.105)) specifies portrait-only Panorama pages.

The host observation contract, whole-tree transform, caption/menu lane widths and fallback behavior are implementation choices. No recovered private WP8.1 orientation, system-tray or application-bar resource implementation is claimed. Naturally landscape displays without an observed portrait reference, older hosts and ambiguous multi-scene iOS observations do not invent a physical steering edge. Device-specific rotation animations, exact Segoe WP metrics, original spring physics and wide Panorama items remain separate fidelity work.

## Verification

The source includes mounted native regressions for side-rail geometry, compact-height commands, retained command/editor identity across both directions, native transformed hit testing, portrait Panorama/Start, Photos pane/album restoration, editor gesture exclusion and measured zoom aperture. Browser fixtures exercise host orientation observations through Chromium device emulation and deliver native keyboard/touch input.

Local JavaScript boundary suite: **90 passed, zero failed**. The new Android geometry helper's **nine assertions passed** using the installed Java compiler module. Local Rust compilation was terminated by memory pressure in the pinned framework before compiling these changes; these attempts are not passing Rust results. Candidate CI and rendered validation are recorded below once completed.

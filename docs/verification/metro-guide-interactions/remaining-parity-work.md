# Remaining work after guide interactions

The [implementation record](README.md) and [source map](reference.md) describe this pass. This list identifies remaining gaps; it is not a percentage estimate or an assertion that an original device has been qualified.

## 1. Wide Panorama sections

The guide's printed pages 164–169 / PDF pages 83–85 distinguish wide horizontal sections from narrow vertically scrolling sections. The current native Carousel uses uniform section extents. True support needs per-section extent, snap and wrap contracts before migrating additional hubs. Widening a child alone would leave incorrect paging geometry. The current title placement, crop and layer-travel ratios still need matched original captures.

## 2. Locale-aware Apps grouping and ordering

Both shared and native catalogs still use ASCII initial groups, a fixed A–Z/# jump grid and lowercased-string sorting. They need one culture-aware provider for collation, group identity and jump labels while preserving virtualization, sticky headings, search and scroll restoration. The supplied guide's localization guidance supports allowing expanded text; it does not specify each locale's alphabet or ordering. Representative original locale captures remain necessary.

## 3. Original motion and manipulation physics

Photos now has functional double tap, pinch and native pan; application bars have upward reveal, and Start/Apps have transient indicators. Exact original recognizer thresholds, elastic limits, inertial curves, pinch-to-one-finger continuation, reveal animation, Pivot/Panorama springs, folder choreography and continuum remain unqualified. The source map records which constants are documented and which are chosen. Native host physics and matched screenshot geometry do not substitute for measured original frame sequences.

## 4. Original fonts, brushes and control states

Licensed Segoe WP resources and matching SDK theme values are needed to qualify exact line breaks, baselines, clipping, glyph rasterization and neutral/pressed/disabled colors. Bundled Selawik remains a documented fallback. The supplied PDF is design evidence, not permission to extract or redistribute proprietary fonts or illustrations. Compare at the same build, logical resolution, scale, locale and theme before making pixel-parity claims.

## 5. Camera and operating-system boundaries

Restricted capture now preserves the in-app lock and covered draft. Half-press autofocus, original Lumia capture controls, video/lenses, physical shutter timings and sensor/provider behavior still require implementation or actual device qualification. Simulated Power does not manage host-device power; explicit in-app unlock does not authenticate the user. This app does not supply the Windows Phone package runtime, process tombstoning, carrier privileges, retired Microsoft account/Store services or original background agents.

The [main parity matrix](../../parity.md) records these platform and service boundaries alongside implemented app workflows. Subsequent work should retain separate source, native, rendered, physical-device and publication evidence.

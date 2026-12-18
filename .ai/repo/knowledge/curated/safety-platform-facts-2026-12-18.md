---
schema: knowledge/v1
id: safety-platform-facts-2026-12-18
kind: knowledge
class: fact
title: "Safety Sessions: platform facts (browser, iOS, Android, Watch, MapLibre, tiles, GeoJSON)"
description: "What the browser Geolocation API, iOS Core Location, Android Geofencing, Apple Watch and Wear OS fall detection, MapLibre, OSM and PMTiles tile sources and RFC 7946 allow, each fact with its primary source, read on 2026-12-18."
status: verified
epistemics: observed
date: 2026-12-18
tags: [safety, geofencing, platform, research]
route: project
provenance:
  origin: authored
---

# Safety Sessions: platform facts

Compiled by a research agent, then four claims re-read at their sources by the integrator the same
day: the Android limit (100 geofences) and minimum radius (100-150 m), RFC 7946 coordinate order and
antimeridian cut, the MapLibre BSD licence, and the CMFallDetectionManager entitlement.

Read on 2026-12-18 from primary sources: vendor docs, specs and licence files. Apple's
documentation pages show no dates; the platform versions quoted come from the page metadata
(`developer.apple.com/tutorials/data/documentation/<path>.json`). "Not settled" means that the
sources read do not answer the question. Those gaps are left open, not filled from memory.

## 1. Browser Geolocation API

- **Spec status:** W3C Candidate Recommendation Draft, 18 November 2026. The change log says it
  was last a W3C Recommendation in 2022 and returned to Candidate Recommendation in March 2026.
  https://www.w3.org/TR/geolocation/
- **Background behaviour in the spec (§6.5 "Request a position"):**
  - Step 5: "If document's visibility state is "hidden", wait for the following page
    visibility change steps to run".
  - Step 7.5.2: "If document is not fully active or visibility state is not "visible", go back
    to the previous step".
  - Note: "Position updates are exclusively for fully-active visible documents".
  - Change log: "Request a position" now proceeds only when the document is visible or becomes
    visible.
  https://www.w3.org/TR/geolocation/
- **Chrome Page Lifecycle** (published 2023-12-01, updated 2026-10-16):
  - "In the *frozen* state the browser suspends execution of freezable tasks"; "JavaScript
    timers and fetch callbacks don't run".
  - The article does not say when Chrome freezes a hidden tab, gives no mobile-specific rule,
    and does not mention geolocation.
  https://developer.chrome.com/docs/web-platform/page-lifecycle-api
- **Not settled:** no vendor document read here says what iOS Safari or Android Chrome do with
  `watchPosition` while the screen is locked or the browser is suspended. MDN's `watchPosition`
  page (modified 2025-03-13) and its Geolocation API page (modified 2026-10-28) do not mention
  background tabs, hidden documents, a locked screen or suspension. The spec's rule (visible
  documents only) is the only normative answer.
- **Secure context:** "This feature is available only in secure contexts (HTTPS)". The spec
  returns `PERMISSION_DENIED` for a request "made from an non-secure context" (§10.1).
  https://developer.mozilla.org/en-US/docs/Web/API/Geolocation/watchPosition
- **Permission model:**
  - Geolocation "is a powerful feature that requires express permission from an end-user"
    (§3.1).
  - The permission name is "geolocation" (§3.4).
  - The spec RECOMMENDS "restricting the permission lifetime to a single session" (§3.4).
  - MDN: the user is prompted when `getCurrentPosition()` or `watchPosition()` is called,
    unless the permission is already `granted` or `denied`. "The lifetime of a granted
    permission depends on the user agent, and may be time based, session based, or even
    permanent." The state can be queried through the Permissions API.
  https://developer.mozilla.org/en-US/docs/Web/API/Geolocation_API
- **Permissions-Policy:**
  - Policy-controlled feature token "geolocation", default allowlist `['self']` (spec §11).
    The default "prevents third-party content from using the API" (§2.7).
  - When the policy blocks the feature, the callbacks get `PERMISSION_DENIED`.
  - A cross-origin iframe needs `allow="geolocation"`. MDN page modified 2026-01-27; it marks
    the header "not Baseline".
  https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Permissions-Policy/geolocation

## 2. iOS Core Location: region and condition monitoring

- **Which API:** `CLMonitor` is available from iOS/iPadOS 17.0 and macOS 14.0: "An object that
  monitors the conditions you add to it". Its circular condition is
  `CLMonitor.CircularGeographicCondition` (iOS 17.0).
  https://developer.apple.com/documentation/corelocation/clmonitor
- **Deprecations:** the page metadata marks `CLCircularRegion` and
  `CLLocationManager.startMonitoring(for:)` as deprecated in iOS/iPadOS/macOS/watchOS 27.3, with
  "Use CLCircularGeographicCondition instead" and "Use CLMonitor ... addCondition... instead".
  https://developer.apple.com/documentation/corelocation/clcircularregion
- **Limit:** "Core Location prevents any single app from monitoring more than 20 conditions of
  any type simultaneously". The legacy API says the same: "An app can register up to 20 regions
  at a time."
  https://developer.apple.com/documentation/corelocation/monitoring-the-user-s-proximity-to-geographic-regions
- **Wake and relaunch:**
  - "In iOS, the system monitors regions and wakes up your app as needed".
  - "If an iOS app isn't running when a condition is satisfied, the system tries to launch it.
    When the app relaunches, recreate the monitor with the same identifier."
  - "Monitoring can only occur after the user unlocks the device after a reboot."
  - "The system monitors your conditions until you explicitly ask it to stop or until the
    device reboots."
  - On macOS it works only while the app runs; the system does not launch Mac apps.
  (same page)
- **Latency and size** (legacy `startMonitoring(for:)` page; the only figures Apple publishes):
  - "the region monitoring service requires network connectivity".
  - "In iOS 6, regions with a radius between 1 and 400 meters work better on iPhone 4S or later
    devices."
  - Apps "can expect to receive the appropriate region entered or region exited notification
    within 3 to 5 minutes on average, if not sooner".
  - The Apple sample uses a 200 m radius.
  - The maximum radius is device-reported (`maximumRegionMonitoringDistance`, `-1` if
    unsupported).
  - **Not settled:** no minimum region size is documented.
  https://developer.apple.com/documentation/corelocation/cllocationmanager/startmonitoring(for:)
- **Authorization:**
  - When in Use: "No. The user must launch the app" to relaunch a terminated app.
  - Always: "Yes for significant location change, visits, and region monitoring services; no for
    others".
  - A When-in-Use app can request Always later, "only once".
  - Usage strings: `NSLocationWhenInUseUsageDescription` (always required) and
    `NSLocationAlwaysAndWhenInUseUsageDescription` (when requesting Always).
  https://developer.apple.com/documentation/corelocation/requesting-authorization-to-use-location-services
- **Background updates:**
  - Enable the "Location updates" background mode (`UIBackgroundModes`).
  - Use a `CLBackgroundActivitySession` and a `CLServiceSession` with `whenInUse` or `always`,
    created in the foreground and recreated on a background relaunch.
  - "Core Location sets When in Use authorization implicitly when you process events from
    CLMonitor" unless `NSLocationRequireExplicitServiceSession` is set.
  https://developer.apple.com/documentation/corelocation/handling-location-updates-in-the-background

## 3. Android Geofencing API (Google Play services)

Page last updated 2026-12-16:
https://developer.android.com/develop/sensors-and-location/location/geofencing

- **Limit:** "a limit of 100 per app, per device user". Geofences can carry an expiration, after
  which "Location Services automatically removes it".
- **Permissions:** `ACCESS_FINE_LOCATION`, plus `ACCESS_BACKGROUND_LOCATION` "if your app targets
  Android 10 (API level 29) or higher".
- **Latency:**
  - "Usually the latency is less than 2 minutes, even less when the device has been moving."
  - With Background Location Limits in effect (Android 8.0+), "about 2-3 minutes on average".
  - A device stationary for a long time "may increase (up to 6 minutes)".
  - Notification responsiveness is a power trade-off: a 5 s value "may take a bit longer".
- **Radius:** "the minimum radius of the geofence should be set between 100 - 150 meters". Wi-Fi
  accuracy is usually 20-50 m; without Wi-Fi it can be "several hundred meters to several
  kilometers".
- **Dependence on location services:**
  - "On most devices, the geofence service uses only network location for geofence triggering."
  - "If there is no reliable data connection, alerts might not be generated".
  - With Wi-Fi off, the app "might never get geofence alerts" (depending on radius, device and
    version).
- **Reboot:**
  - The app "must re-register geofences" after a device reboot (listen for boot complete),
    reinstall, app data clear, Play services data clear, or a `GEOFENCE_NOT_AVAILABLE` alert
    ("typically ... after NLP ... is disabled").
  - The system restores geofences itself after a Play services upgrade, restart or crash.
- **Wear OS:** "On Wear devices, the Geofencing APIs don't make efficient use of power. We don't
  recommend these APIs on Wear."

## 4. Apple Watch fall detection: CMFallDetectionManager

- **Availability:** watchOS 7.2 and later (page metadata; `isAvailable` is watchOS 7.2 too).
  "In Series 4 and later, Apple Watch can detect when a wearer falls".
  https://developer.apple.com/documentation/coremotion/cmfalldetectionmanager
- **Entitlement:**
  - "`CMFallDetectionManager` requires an entitlement from Apple. To apply for the entitlement,
    see" the Fall Detection Entitlement Request form:
    https://developer.apple.com/contact/request/fall-detection-api
  - The key is `com.apple.developer.health.fall-detection` (Boolean), described as "An
    entitlement that permits an app to receive fall-detection notifications from Apple Watch".
    Its metadata lists iOS 13.0, iPadOS 13.0 and watchOS 6.0.
  - The entitlement "allows the app to run in the background without requiring any additional
    capabilities".
  https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.health.fall-detection
- **Grant:** Apple decides on the form request. The documentation does not settle the criteria
  or the turnaround.
- **User consent:**
  - `NSFallDetectionUsageDescription` is required ("your app crashes" without it).
  - The app calls `requestAuthorization(handler:)`; the user can revoke it in Settings > Privacy
    > Fall Detection.
- **Delivery:**
  - The system "wakes your app in the background to respond to any new fall detection events"
    and gives it "a short amount of time" to call the completion handler.
  - The alternative is HealthKit `numberOfTimesFallen`. It updates with a delay and has no
    sample for a fall the user dismissed.
- **Device list:** the Apple Watch models supported beyond "Series 4 and later" are on
  https://support.apple.com/en-us/HT208944. That page was not read.

## 5. Android and Wear OS fall or crash detection for third parties

- **Wear OS:** a public API exists.
  - Health Services `HealthEvent.Type.FALL_DETECTED`: "Health Event signifying the device
    detected that the user fell" (androidx.health:health-services-client, added in 1.0.0; page
    updated 2026-12-08).
    https://developer.android.com/reference/androidx/health/services/client/data/HealthEvent.Type
  - Register through `PassiveListenerConfig.Builder.setHealthEventTypes(...)`.
    https://developer.android.com/reference/kotlin/androidx/health/services/client/data/PassiveListenerConfig.Builder
  - Support is per device: `PassiveMonitoringCapabilities.supportedHealthEventTypes`, "Set of
    supported HealthEvent.Types on this device".
    https://developer.android.com/reference/kotlin/androidx/health/services/client/data/PassiveMonitoringCapabilities
  - "Passive data registrations don't persist across reboots". Re-register through
    `BOOT_COMPLETED` and WorkManager (page updated 2026-10-23).
    https://developer.android.com/health-and-fitness/health-services/monitor-background
  - **Not settled:** which watch models report `FALL_DETECTED`, and which runtime permission
    fall events need. The reference pages name `ACTIVITY_RECOGNITION` only for
    `UserActivityState`.
- **Android phones:** no public fall or car-crash detection API was found on
  developer.android.com. A search turned up only Pixel's built-in feature and third-party SDKs.
  This is a negative search result; absence is not proven.

## 6. MapLibre GL JS

- **Licence:** `LICENSE.txt` on `main` (repo HEAD `ca668b1f1dd3`) is a 3-clause BSD text,
  "Copyright (c) 2023, MapLibre contributors". It "Contains code from mapbox-gl-js v1.13 and
  earlier", which is BSD-3-Clause, Copyright (c) 2020 Mapbox. The README says "licensed under the
  3-Clause BSD license" and a fork made "before their switch to a non-OSS license in December
  2020".
  https://github.com/maplibre/maplibre-gl-js/blob/main/LICENSE.txt
- **API key:**
  - The docs mention a key only for MapTiler data: "Get your own API key if you want to use
    MapTiler data in your project".
  - None of the pages read mention an access token or telemetry. That MapLibre needs no key is
    an inference from this, not a stated fact.
  - Current examples use `maplibre-gl@^6.22.0`, and v6 "ships as ES modules only".
  https://maplibre.org/maplibre-gl-js/docs/
- **Offline: GeoJSON:** a geojson source's "data" "can be a URL or inline GeoJSON".
  https://maplibre.org/maplibre-style-spec/sources/
- **Offline: glyphs:**
  - The `glyphs` URL must be absolute.
  - If it is unset, "font faces will be determined by the text-font property based on the local
    environment" (GL JS 5.11.0+).
  - So a style with no glyph server works for text, rendered in local fonts.
  https://maplibre.org/maplibre-style-spec/glyphs/
- **Offline: PMTiles:**
  - `maplibregl.addProtocol('pmtiles', protocol.tile)`, then a source `url:
    'pmtiles://<url>'`.
  - The style spec itself lists only `http:`/`https:` for `url`; custom schemes come through
    `addProtocol`.
  https://maplibre.org/maplibre-gl-js/docs/examples/pmtiles-source-and-protocol/
  - The pmtiles JS library has a `FileSource` that uses "the Browser's File API", so a local
    file chosen by the user is readable (source `js/src/index.ts`, repo HEAD `2a924423ca7d`).
  - **Not settled:** the docs show no end-to-end example of fully offline loading from a bundled
    file.
  https://github.com/protomaps/PMTiles/blob/main/js/src/index.ts

## 7. Tile sources

- **OSMF tile usage policy** (no date on the page):
  https://operations.osmfoundation.org/policies/tiles/
  - **Heavy use:** "heavy or inappropriate use harms others' ability to edit and view the map";
    access may be blocked without notice.
  - **Attribution:** "Show OpenStreetMap licence attribution clearly on the map (typically
    bottom-right)."
  - **Caching:** "Honour server caching headers (Cache-Control, Expires, Etag)"; otherwise cache
    each tile for at least 7 days. Sending no-cache headers by default is prohibited.
  - **User-Agent:** "Send a clear, unique User-Agent string that names your app". Do not
    masquerade as another app or rely on a library default. Browsers should send a valid
    Referer.
  - **Prefetch and offline:** "any pre-emptive fetching of tiles other than those a user is
    actively viewing" is prohibited. "Offline use is not permitted on tile.openstreetmap.org."
  - **No SLA.** The URL is `https://tile.openstreetmap.org/{z}/{x}/{y}.png`.
- **OSM data licence:**
  - ODbL, held by the OSMF.
  - Attribution "must be to 'OpenStreetMap'"; "© OpenStreetMap contributors" is also
    acceptable.
  - The text "OpenStreetMap" links to openstreetmap.org/copyright.
  - The credit sits in a map corner (any corner), visible without interaction. It may collapse
    after interaction if it stays findable, for example behind an "(i)".
  (guidelines page edited 2026-09-10)
  https://www.openstreetmap.org/copyright ·
  https://osmfoundation.org/wiki/Licence/Attribution_Guidelines
- **Protomaps PMTiles:**
  - Format: "a single-file archive format for pyramids of tiled data"; readers "use HTTP Range
    Requests to fetch only the relevant tile". Static hosting is enough.
    https://docs.protomaps.com/pmtiles/
  - Licence file: the spec is "public domain, or CC0", and the reference implementations are
    BSD-3.
    https://github.com/protomaps/PMTiles/blob/main/LICENSE
  - Basemap data is "distributed as an Open Database License Produced Work (OpenStreetMap
    attribution required)".
  - Daily builds are at maps.protomaps.com/builds, but "hotlinking ... discouraged". Copy them to
    your own storage, or cut a region with `pmtiles extract` (`--maxzoom` shrinks the file).
    https://docs.protomaps.com/basemaps/downloads
  - Basemap code is BSD-3, the style design CC0, and the tile schema MIT (from Tilezen).
    https://github.com/protomaps/basemaps/blob/main/LICENSE.md
- **OpenFreeMap:**
  - "no registration, no user database, no API keys, and no cookies"; the project is MIT; "You
    can either self-host or use our public instance."
  - "Attribution is required": "OpenFreeMap © OpenMapTiles Data from OpenStreetMap" (added
    automatically in MapLibre).
  - Offline downloads are capped at 3,000 tiles or 50 MB each, with 4 parallel requests and a
    unique User-Agent. No date on the page.
  https://openfreemap.org/

## 8. GeoJSON (RFC 7946, August 2016, Standards Track)

Source: https://www.rfc-editor.org/rfc/rfc7946

- **§3.1.1 Positions:**
  - "The first two elements are longitude and latitude ... precisely in that order"; an optional
    third element is altitude.
  - Implementations "SHOULD NOT extend positions beyond three elements", so do not put a
    timestamp in a position.
- **§4 CRS:**
  - WGS 84, "longitude and latitude units of decimal degrees", equivalent to
    `urn:ogc:def:crs:OGC::CRS84`.
  - Alternative CRSs were "removed from this version"; the 2008 `crs` member is no longer used
    (Appendix B.1).
- **§3.1.6 Linear rings:**
  - A linear ring is closed, with four or more positions, and its first and last positions are
    identical.
  - It "MUST follow the right-hand rule ... exterior rings are counterclockwise, and holes are
    clockwise", but "parsers SHOULD NOT reject Polygons that do not follow the right-hand rule".
- **§3.1.9 Antimeridian:** a geometry that crosses it "SHOULD be represented by cutting it in
  two". A bbox crossing it has a west longitude greater than its east one, for example
  `[177.0, -20.0, -178.0, -16.0]` (§5.2).
- **§11.2 Precision:** 6 decimal places "amounts to about 10 centimeters"; "consider the cost of
  using a greater precision than necessary".
- **No circle type:** the RFC defines none (searched the text). A circular geofence must be
  stored as a centre and radius in `properties`, or as a polygon approximation.

## Consequences for Grand Finale

- **A static web app cannot promise background monitoring.**
  - The spec delivers positions only to visible, fully active documents, and Chrome freezes
    hidden pages.
  - A browser-only session can promise tracking only while the page is open and visible.
  - A deadline missed while the page is hidden must be detected elsewhere, by a server-side
    timer or a peer, never by the page itself.
- **The web app needs HTTPS** and a user-gesture flow for the permission prompt. It should treat
  the grant as session-scoped, as the spec recommends, and keep geolocation out of third-party
  iframes (`Permissions-Policy: geolocation=(self)`).
- **An iOS adapter needs:**
  - `CLMonitor` (iOS 17+; the older region APIs are deprecated in 27.3) and Always
    authorization (with `NSLocationAlwaysAndWhenInUseUsageDescription`) to relaunch after
    termination;
  - at most 20 conditions per app;
  - a design for minutes of latency and network-dependent triggering, which also fails before
    the first unlock after a reboot.
- **An Android adapter needs:**
  - `ACCESS_FINE_LOCATION` and `ACCESS_BACKGROUND_LOCATION`, at most 100 geofences, and a radius
    of 100-150 m or more;
  - tolerance of 2-6 minutes of latency;
  - re-registration on `BOOT_COMPLETED` and on `GEOFENCE_NOT_AVAILABLE`;
  - no use of this API on Wear OS.
- **Fall detection is native only and gated:**
  - On Apple Watch it needs an entitlement granted by Apple on request (watchOS 7.2+, Series 4+).
  - On Wear OS it is Health Services `FALL_DETECTED`, only where the device lists it in its
    capabilities.
  - No public phone API was found. The web app must not claim fall or crash detection.
- **Geofences are stored as RFC 7946 data:** longitude first, WGS 84, CCW exterior rings, and
  antimeridian-cut geometry. A circle is a centre and radius in `properties`, because GeoJSON has
  no circle type. Timestamps go in `properties`, not in positions.
- **Tile setup for an offline, private demo:**
  - MapLibre GL JS (BSD-3, no key needed for its own code) with an inline GeoJSON source.
  - A regional Protomaps `.pmtiles` extract served from the app's own origin (or opened through
    `FileSource`).
  - Local glyphs, or no `glyphs` URL so local fonts render the text.
  - Then no third-party request leaks the user's position.
- **Never point the demo at `tile.openstreetmap.org`:** offline use and prefetch are forbidden
  there. Every map shows a visible "© OpenStreetMap" credit linked to
  openstreetmap.org/copyright (ODbL). OpenFreeMap (MIT, self-hostable, its own attribution
  string) is the online fallback.

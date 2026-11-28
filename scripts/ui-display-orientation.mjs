import assert from "node:assert/strict";
import { inputGeometryReady } from "./ui-input-geometry.mjs";

// Chromium changes its actual UA/display observations; the production browser
// adapter carries those observations to the shell. No app environment/layout
// export is written. All command activation below is native mouse/touch/key input.
export async function verifyDisplayOrientation(ctx) {
  const { page, check, state, snapshot, until, capture, clickLabel, isRoute } = ctx;
  const original = await state(), viewport = await snapshot();
  const originalDisplay = await page.evaluate("JSON.parse(phoneApp.hostState()).environment");
  const browser = await page.evaluate(`(async()=>({
    userAgent:navigator.userAgent,platform:navigator.platform,languages:navigator.languages,
    hints:navigator.userAgentData?await navigator.userAgentData.getHighEntropyValues(
      ['architecture','bitness','fullVersionList','model','platformVersion','uaFullVersion','wow64']):null,
    dpr:devicePixelRatio,maxTouchPoints:navigator.maxTouchPoints,
    orientation:screen.orientation?{type:screen.orientation.type,angle:screen.orientation.angle}:null
  }))()`);
  const fixture = structuredClone(original);
  Object.assign(fixture.settings, { lock_timeout: 0, reduced_motion: true,
    battery_saver: false, live_tiles: false, high_contrast: false, text_scale: 1, dark: true });
  fixture.alarms = []; fixture.events = [];
  fixture.installed = [...new Set([...fixture.installed, "Photos", "People"])];
  const photoId = fixture.next_id++;
  fixture.photos = [{ id: photoId, name: "Orientation photo", source: "forest", favorite: false }];
  fixture.app_data ||= {}; delete fixture.app_data["phone.photos"];
  const named = (view, name) => view.elements.find(element => element.name === name);
  const frame = () => page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))");
  const near = (actual, expected, label, tolerance = 1) => assert(Number.isFinite(actual)
    && Math.abs(actual - expected) <= tolerance, `${label}: ${actual} versus ${expected}`);
  const bounds = element => {
    assert(element?.renderedBounds, "native transformed bounds are observable");
    const value = element.renderedBounds;
    assert(["x", "y", "width", "height"].every(key => Number.isFinite(value[key])));
    return value;
  };
  const sameBounds = (actual, expected, label) => {
    for (const key of ["x", "y", "width", "height"]) near(actual[key], expected[key], `${label} ${key}`);
  };
  const send = async (method, parameters) => {
    const result = await page.send(method, parameters);
    assert(!result.error, `${method}: ${result.error?.message}`);
    return result;
  };
  const touch = (type, point) => send("Input.dispatchTouchEvent", { type,
    touchPoints: point ? [{ x: point[0], y: point[1], id: 1, radiusX: 2, radiusY: 2, force: 1 }] : [] });
  // A portrait-only page has rotated logical bounds in landscape. Use the
  // inspected native transformed rectangle and real hit-test receipt, not the
  // arithmetic centre of the logical width/height from a different axis.
  const target = name => until(async () => {
    const before = await snapshot();
    if (!inputGeometryReady(before)) return;
    const first = named(before, name);
    if (!first?.hit || first.enabled === false) return;
    await frame();
    const after = await snapshot(), next = named(after, name);
    if (!inputGeometryReady(after) || !next?.hit || next.enabled === false) return;
    const a = bounds(first), b = bounds(next);
    if (["x", "y", "width", "height"].some(key => Math.abs(a[key] - b[key]) > 0.1)) return;
    return next;
  }, `settled transformed target ${name}`);
  const tap = async name => {
    const box = bounds(await target(name));
    await touch("touchStart", [box.x + box.width / 2, box.y + box.height / 2]);
    await frame();
    await touch("touchEnd");
    await frame();
  };
  const mouse = async name => {
    const box = bounds(await target(name));
    await page.click(box.x + box.width / 2, box.y + box.height / 2);
  };
  const load = async data => {
    await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(data))})`);
    await isRoute("Start");
  };
  const orient = async (type, angle, width, height, observation) => {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1,
      mobile: true, screenOrientation: { type, angle } });
    await until(async () => {
      const host = await page.evaluate("JSON.parse(phoneApp.hostState()).environment");
      const view = await snapshot();
      return host?.display_is_handheld === true && host.display_orientation === observation
        && Math.abs(view.width - width) < 1 && Math.abs(view.height - height) < 1;
    }, `production display observer reports ${observation}`);
    await frame();
  };
  const viewer = () => until(async () => named(await snapshot(), "PhotosViewer"), "retained photo viewer");
  const rail = async (edge, expanded = false) => until(async () => {
    const view = await snapshot(), nav = named(view, "PhoneNavigationBar"), bar = named(view, "PhoneApplicationBar");
    if (!nav || !bar || !named(view, "PhotosViewer") || !inputGeometryReady(view)) return;
    const n = bounds(nav), b = bounds(bar), screen = bounds(named(view, "PhoneScreen"));
    near(screen.x, 0, "mobile surface left"); near(screen.y, 0, "mobile surface top");
    near(screen.width, 844, "wide mobile viewport is not converted to a desktop frame");
    near(screen.height, 390, "mobile surface height");
    near(n.width, 54, "steering rail width"); near(n.height, 390, "steering rail spans the physical edge");
    if (expanded) assert(b.width > 60 && b.width <= 844 - 54, "expanded commands stay within the page");
    else near(b.width, 60, "landscape application bar width");
    near(b.y, 26, "application bar follows the app's tray inset"); near(b.height, 364, "application bar fills the app edge");
    if (edge === "right") {
      near(n.x + n.width, 844, "right steering edge"); near(b.x + b.width, n.x, "right app bar touches steering rail");
    } else {
      near(n.x, 0, "left steering edge"); near(b.x, n.x + n.width, "left app bar touches steering rail");
    }
    return view;
  }, `${edge} landscape commands settle${expanded ? " expanded" : ""}`);
  let failure;
  try {
    await send("Network.setUserAgentOverride", {
      userAgent: "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/132.0.0.0 Mobile Safari/537.36",
      platform: "Linux armv8l", userAgentMetadata: { brands: [], fullVersionList: [],
        platform: "Android", platformVersion: "14.0.0", architecture: "arm", model: "Pixel 8", mobile: true },
    });
    await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
    await orient("portraitPrimary", 0, 390, 844, "portrait");
    await load(fixture);
    await check("reported handheld orientation gives Photos a full-width landscape viewer and the physical right steering rail", async () => {
      await page.evaluate('phoneApp.openApp("Photos")'); await isRoute({ App: "Photos" });
      await clickLabel("Orientation photo"); await viewer();
      await orient("landscapePrimary", 90, 844, 390, "landscape_right");
      await rail("right");
      await tap("AppBarAction-favorite");
      await until(async () => (await state()).photos.find(photo => photo.id === photoId)?.favorite === true,
        "touch activates the actual landscape favorite command");
      await capture("display-photos-landscape-right");
    });
    await check("landscape menu expansion and left/right rotation retain viewer geometry, native commands and dismissal", async () => {
      const closed = bounds(named(await rail("right"), "PhonePageContent"));
      await tap("AppBarMore");
      const expanded = await rail("right", true);
      sameBounds(bounds(named(expanded, "PhonePageContent")), closed, "opening a menu preserves the viewer aperture");
      assert(named(expanded, "AppBarDismiss"), "the expanded bar owns a dismissal surface");
      await capture("display-photos-landscape-expanded");
      await orient("landscapeSecondary", 270, 844, 390, "landscape_left");
      const leftExpanded = await rail("left", true);
      const after = bounds(named(leftExpanded, "PhonePageContent"));
      near(after.width, closed.width, "edge switch preserves viewer content width");
      near(after.height, closed.height, "edge switch preserves viewer content height");
      near(after.x, 114, "left viewer follows steering and command rails");
      assert(named(leftExpanded, "AppBarDismiss"), "rotation retains the expanded menu transaction");
      assert.equal((await state()).photos[0].favorite, true, "rotation invokes no application command");
      await page.press("Escape"); await rail("left"); await viewer();
      await tap("AppBarAction-remove favorite");
      await until(async () => (await state()).photos[0].favorite === false, "left-side touch command is wired");
      await mouse("AppBarMore"); await rail("left", true);
      await until(async () => named(await snapshot(), "AppBarMore")?.focused, "native ellipsis focus survives expansion");
      await page.press("Space"); await rail("left");
      await capture("display-photos-landscape-left");
      assert.deepEqual((await state()).photos, fixture.photos, "two native favorite actions preserve the fixture after round trip");
    });
    await check("portrait Panorama and Start retain their portrait coordinate system and transformed native touch targets on a wide handset", async () => {
      await page.evaluate('phoneApp.openApp("People")'); await isRoute({ App: "People" });
      const portrait = await until(async () => {
        const view = await snapshot(), panorama = named(view, "PeoplePanorama"), screen = named(view, "PhoneScreen");
        if (!panorama || !screen || !inputGeometryReady(view)) return;
        near(screen.width, 390, "portrait route keeps the short logical width");
        near(screen.height, 844, "portrait route keeps the long logical height");
        sameBounds(bounds(screen), { x: 0, y: 0, width: 844, height: 390 }, "whole portrait subtree rotates to the handheld surface");
        near(panorama.width, 390, "Panorama is not widened into a landscape section");
        near(named(view, "PhoneApplicationBar").height, 25, "portrait Panorama keeps Mini mode");
        return view;
      }, "portrait-only Panorama is rendered as one rotated native subtree");
      near(bounds(named(portrait, "PhoneNavigationBar")).width, 54, "portrait navigation rotates with content");
      await tap("AppBarMore");
      await until(async () => named(await snapshot(), "AppBarDismiss"), "rotated ellipsis receives transformed native touch");
      await tap("HardwareBack");
      await until(async () => !named(await snapshot(), "AppBarDismiss"), "rotated Back dismisses before navigating");
      await isRoute({ App: "People" });
      await capture("display-people-portrait-on-landscape-handset");
      await tap("HardwareStart"); await isRoute("Start");
      const start = await until(async () => {
        const view = await snapshot();
        return inputGeometryReady(view) && named(view, "StartTiles") && !named(view, "PeoplePanorama") ? view : undefined;
      }, "native Start content replaces the portrait Panorama");
      const screen = named(start, "PhoneScreen");
      near(screen.width, 390, "Start stays portrait");
      sameBounds(bounds(screen), { x: 0, y: 0, width: 844, height: 390 }, "Start covers the wide handset without a desktop frame");
      await capture("display-start-portrait-on-landscape-handset");
    });
  } catch (error) {
    failure = error;
    await capture("display-orientation-failure").catch(() => {});
    throw error;
  } finally {
    const cleanup = [];
    const restore = async action => { try { await action(); } catch (error) { cleanup.push(error); } };
    await restore(() => touch("touchCancel"));
    await restore(() => send("Emulation.setTouchEmulationEnabled", {
      enabled: browser.maxTouchPoints > 0, ...(browser.maxTouchPoints > 0 ? { maxTouchPoints: browser.maxTouchPoints } : {}),
    }));
    await restore(() => send("Network.setUserAgentOverride", {
      userAgent: browser.userAgent, platform: browser.platform, acceptLanguage: browser.languages.join(","),
      ...(browser.hints ? { userAgentMetadata: {
        brands: browser.hints.brands, fullVersionList: browser.hints.fullVersionList,
        fullVersion: browser.hints.uaFullVersion, platform: browser.hints.platform,
        platformVersion: browser.hints.platformVersion, architecture: browser.hints.architecture,
        model: browser.hints.model, mobile: browser.hints.mobile,
        bitness: browser.hints.bitness, wow64: browser.hints.wow64,
      } } : {}),
    }));
    const orientationTypes = { "portrait-primary": "portraitPrimary", "portrait-secondary": "portraitSecondary",
      "landscape-primary": "landscapePrimary", "landscape-secondary": "landscapeSecondary" };
    await restore(() => send("Emulation.setDeviceMetricsOverride", {
      width: viewport.width, height: viewport.height, deviceScaleFactor: browser.dpr,
      mobile: browser.hints?.mobile === true || /Android|iPhone|iPad|IEMobile/i.test(browser.userAgent),
      ...(orientationTypes[browser.orientation?.type] ? { screenOrientation: {
        type: orientationTypes[browser.orientation.type], angle: browser.orientation.angle,
      } } : {}),
    }));
    await restore(frame);
    await restore(() => load(original));
    await restore(() => until(async () => {
      const host = await page.evaluate("JSON.parse(phoneApp.hostState()).environment");
      const view = await snapshot();
      return (host?.display_is_handheld ?? null) === (originalDisplay?.display_is_handheld ?? null)
        && Math.abs(view.width - viewport.width) < 1 && Math.abs(view.height - viewport.height) < 1;
    }, "production display observer restores the original browser presentation"));
    if (cleanup.length) throw new AggregateError(failure ? [failure, ...cleanup] : cleanup,
      "Display-orientation fixture could not restore the browser/application state");
  }
}

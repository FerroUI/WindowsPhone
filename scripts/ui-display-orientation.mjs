import assert from "node:assert/strict";
import { inputGeometryReady } from "./ui-input-geometry.mjs";

// Chromium changes its actual UA/display observations; the production browser
// adapter carries those observations to the shell. No app environment/layout
// export is written. All command activation below is native mouse/touch/key input.
export async function verifyDisplayOrientation(ctx) {
  const { page, check, state, snapshot, until, capture, clickLabel, isRoute } = ctx;
  const original = await state(), viewport = await snapshot();
  const originalDisplay = await page.evaluate("JSON.parse(phoneApp.hostState()).environment");
  const browserState = () => page.evaluate(`(async()=>({
    userAgent:navigator.userAgent,platform:navigator.platform,languages:navigator.languages,
    hints:navigator.userAgentData?await navigator.userAgentData.getHighEntropyValues(
      ['architecture','bitness','fullVersionList','model','platformVersion','uaFullVersion','wow64']):null,
    dpr:devicePixelRatio,maxTouchPoints:navigator.maxTouchPoints,
    orientation:screen.orientation?{type:screen.orientation.type,angle:screen.orientation.angle}:null
  }))()`);
  const browser = await browserState();
  const fixture = structuredClone(original);
  Object.assign(fixture.settings, { lock_timeout: 0, reduced_motion: true,
    battery_saver: false, live_tiles: false, high_contrast: false, text_scale: 1, dark: true });
  fixture.alarms = []; fixture.events = [];
  fixture.installed = [...new Set([...fixture.installed, "Photos", "People"])];
  const photoId = fixture.next_id++;
  fixture.photos = [{ id: photoId, name: "Orientation photo", source: "forest", favorite: false }];
  fixture.tracks.push({id:fixture.next_id++,title:"Landscape player",artist:"Layout fixture",
    source:"media:volume-layout",duration_seconds:120,media_kind:"audio"});
  fixture.app_data ||= {}; delete fixture.app_data["phone.photos"];
  const contactNameCounts = new Map();
  for (const contact of fixture.contacts) contactNameCounts.set(contact.name, (contactNameCounts.get(contact.name) ?? 0) + 1);
  const contactsByName = new Map(fixture.contacts.filter(contact => contact.name?.trim()
    && contactNameCounts.get(contact.name) === 1)
    .map(contact => [contact.name, contact]));
  assert(contactsByName.size, "the original fixture supplies a uniquely named real contact");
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
  let touchActive = false;
  const touch = async (type, point) => {
    await send("Input.dispatchTouchEvent", { type,
      touchPoints: point ? [{ x: point[0], y: point[1], id: 1, radiusX: 2, radiusY: 2, force: 1 }] : [] });
    // Chromium rejects touchCancel after a completed touchEnd. Keep receipt
    // state only after a successful protocol dispatch so finally cancels an
    // interrupted held sequence without inventing a new idle sequence.
    touchActive = type === "touchStart" || type === "touchMove";
  };
  // A portrait-only page has rotated logical bounds in landscape. Use the
  // inspected native transformed rectangle and real hit-test receipt, not the
  // arithmetic centre of the logical width/height from a different axis.
  const targetFor = (find, label) => until(async () => {
    const before = await snapshot();
    if (!inputGeometryReady(before)) return;
    const first = find(before);
    if (!first?.hit || first.enabled === false) return;
    await frame();
    const after = await snapshot(), next = find(after);
    if (!inputGeometryReady(after) || !next?.hit || next.enabled === false) return;
    if (["type", "name", "automationName"].some(key => first[key] !== next[key])) return;
    const a = bounds(first), b = bounds(next);
    if (["x", "y", "width", "height"].some(key => Math.abs(a[key] - b[key]) > 0.1)) return;
    return next;
  }, `settled transformed target ${label}`);
  const target = name => targetFor(view => named(view, name), name);
  const tapElement = async element => {
    const box = bounds(element);
    await frame();
    // Pipeline touchEnd immediately behind touchStart so slow SwiftShader frames
    // cannot trip the 300 ms Holding recognizer (e.g., long-press HardwareBack).
    const started = touch("touchStart", [box.x + box.width / 2, box.y + box.height / 2]);
    const ended = touch("touchEnd");
    await started;
    await ended;
    await frame();
  };
  const tap = async name => tapElement(await target(name));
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
  const fullFavoriteCaption = view => {
    const label = named(view, "AppBarLabel-remove favorite"), box = bounds(label);
    assert.equal(label.text, "remove favorite");
    assert(label.hit && label.opacity === 1 && box.width > 76 && box.width <= 100,
      "the complete native caption uses its landscape lane beyond the old 76-unit portrait cap");
    assert.equal(named(view, "AppBarAction-remove favorite")?.automationName, "remove favorite");
  };
  const inside = (child, parent) => child.width > 0 && child.height > 0
    && parent.width > 0 && parent.height > 0 && child.x >= parent.x - 1 && child.y >= parent.y - 1
    && child.x + child.width <= parent.x + parent.width + 1
    && child.y + child.height <= parent.y + parent.height + 1;
  const visibleText = (view, value, parent) => view.elements.find(text => text.type === "TextBlock"
    && text.text === value && text.opacity === 1 && inside(bounds(text), parent));
  const paintedText = async (view, text, name) => {
    const box = bounds(text), image = await capture(name);
    const sx = image.width / view.width, sy = image.height / view.height;
    const left = Math.ceil(box.x * sx), top = Math.ceil(box.y * sy);
    const right = Math.floor((box.x + box.width) * sx), bottom = Math.floor((box.y + box.height) * sy);
    assert(left >= 0 && top >= 0 && right <= image.width && bottom <= image.height
      && right > left && bottom > top, "the exact contact text has positive captured bounds");
    let white = 0;
    for (let y = top; y < bottom; y++) for (let x = left; x < right; x++)
      if (image.pixel(x, y).every(channel => channel >= 180)) white++;
    assert(white >= 24 * sx * sy && white < (right - left) * (bottom - top) / 2,
      `${name}: the exact contact text paints distinct white ink inside its native bounds (${white} pixels)`);
  };
  const visibleContact = view => {
    const list = named(view, "PeopleAllList");
    if (!list) return;
    const viewport = bounds(list);
    return view.elements.find(row => {
      if (!/Button$/.test(row.type) || !row.hit || row.enabled === false
        || !contactsByName.has(row.automationName) || !inside(bounds(row), viewport)) return false;
      // `hit` reports the native centre-point winner, not whether text paints.
      // A row Button can own that input while its visible TextBlock does not.
      // Require input on the real row and verify its exact label in PNG pixels.
      const text = visibleText(view, row.automationName, bounds(row));
      return text && inside(bounds(text), viewport);
    });
  };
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
      fullFavoriteCaption(expanded);
      sameBounds(bounds(named(expanded, "PhonePageContent")), closed, "opening a menu preserves the viewer aperture");
      assert(named(expanded, "AppBarDismiss"), "the expanded bar owns a dismissal surface");
      await capture("display-photos-landscape-expanded");
      await orient("landscapeSecondary", 270, 844, 390, "landscape_left");
      const leftExpanded = await rail("left", true);
      fullFavoriteCaption(leftExpanded);
      const after = bounds(named(leftExpanded, "PhonePageContent"));
      near(after.width, closed.width, "edge switch preserves viewer content width");
      near(after.height, closed.height, "edge switch preserves viewer content height");
      near(after.x, 54, "left viewer follows the steering rail beneath translucent commands");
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
    await check("expanded playback volume stays bounded and its close command can be reached by native scrolling in landscape", async () => {
      // Controlled paused host observation for geometry; no decoder or audio
      // playback is involved in this layout-only scenario.
      await page.evaluate('phoneApp.mediaChanged("Landscape player","media:volume-layout",false);phoneApp.hardwareKey("volume")');
      const expand=await targetFor(view=>view.elements.find(element=>element.automationName==="Expand volume controls"),"expand landscape volume");
      await tapElement(expand);
      const expanded=await until(async()=>{
        const view=await snapshot(),panel=named(view,"PhoneVolumePanel"),scroll=named(view,"PhoneVolumeScroll");
        if(!panel||!scroll||!named(view,"VolumeTrackArtist"))return;
        const area=bounds(named(view,"PhoneScreen"));
        assert(inside(bounds(panel),area),"expanded volume panel fits the actual landscape surface");
        assert(inside(bounds(scroll),area),"volume scroll aperture fits the actual landscape surface");
        return view;
      },"bounded landscape volume layout");
      const box=bounds(named(expanded,"PhoneVolumeScroll"));
      await page.wheel(box.x+box.width/2,box.y+box.height/2,0,1000);await frame();
      const close=await targetFor(view=>view.elements.find(element=>element.automationName==="Close volume controls"),"reachable volume close command");
      assert(inside(bounds(close),bounds(named(await snapshot(),"PhoneScreen"))));
      await capture("display-landscape-volume-player-scroll");
      await tapElement(close);
      await until(async()=>!named(await snapshot(),"PhoneVolumePanel"),"volume closes without navigating");
      await isRoute({App:"Photos"});
      await page.evaluate('phoneApp.mediaChanged("","",false)');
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
      const row = await targetFor(visibleContact, "real contact text and row inside the rotated People list");
      const selectedContact = contactsByName.get(row.automationName);
      const rowView = await snapshot();
      await paintedText(rowView, visibleText(rowView, selectedContact.name, bounds(row)),
        "display-people-visible-contact-on-landscape-handset");
      await tapElement(row);
      await isRoute({ Contact: selectedContact.id });
      const detail = await until(async () => {
        const view = await snapshot(), page = named(view, "PhonePage");
        if (!page || !inputGeometryReady(view) || named(view, "PeoplePanorama")) return;
        const text = visibleText(view, selectedContact.name, bounds(page));
        return text ? { view, text } : undefined;
      }, "rotated native row opens the exact visible contact detail");
      await paintedText(detail.view, detail.text, "display-people-contact-detail-on-landscape-handset");
      await tap("HardwareBack"); await isRoute({ App: "People" });
      const restoredRow = await targetFor(visibleContact, "real contact rows restored after rotated Back");
      const restoredView = await snapshot();
      await paintedText(restoredView, visibleText(restoredView, restoredRow.automationName, bounds(restoredRow)),
        "display-people-portrait-on-landscape-handset");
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
    const restore = async (label, action) => {
      try { await action(); }
      catch (error) { cleanup.push(new Error(`${label}: ${error.message ?? error}`, { cause: error })); }
    };
    if (touchActive) await restore("cancel held native touch", () => touch("touchCancel"));
    await restore("restore touch capabilities", () => send("Emulation.setTouchEmulationEnabled", {
      enabled: browser.maxTouchPoints > 0, ...(browser.maxTouchPoints > 0 ? { maxTouchPoints: browser.maxTouchPoints } : {}),
    }));
    await restore("restore UA and UA-CH", () => send("Network.setUserAgentOverride", {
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
    await restore("restore device metrics and orientation", () => send("Emulation.setDeviceMetricsOverride", {
      width: viewport.width, height: viewport.height, deviceScaleFactor: browser.dpr,
      mobile: browser.hints?.mobile === true || /Android|iPhone|iPad|IEMobile/i.test(browser.userAgent),
      ...(orientationTypes[browser.orientation?.type] ? { screenOrientation: {
        type: orientationTypes[browser.orientation.type], angle: browser.orientation.angle,
      } } : {}),
    }));
    await restore("render restored metrics", frame);
    await restore("restore application data", () => load(original));
    await restore("verify restored browser observations", async () => {
      assert.deepEqual(await browserState(), browser, "UA, UA-CH, languages, DPR, touch and orientation round-trip exactly");
    });
    await restore("verify production display observation", () => until(async () => {
      const host = await page.evaluate("JSON.parse(phoneApp.hostState()).environment");
      const view = await snapshot();
      return (host?.display_is_handheld ?? null) === (originalDisplay?.display_is_handheld ?? null)
        && (host?.display_orientation ?? null) === (originalDisplay?.display_orientation ?? null)
        && Math.abs(view.width - viewport.width) < 1 && Math.abs(view.height - viewport.height) < 1;
    }, "production display observer restores the original browser presentation"));
    if (cleanup.length) throw new AggregateError(failure ? [failure, ...cleanup] : cleanup,
      `Display-orientation fixture could not restore the browser/application state: ${cleanup.map(error => error.message).join("; ")}`);
  }
}

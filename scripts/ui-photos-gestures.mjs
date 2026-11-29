import assert from "node:assert/strict";

// The guide's double-tap and midpoint-anchored pinch contracts are exercised
// through Chromium input into the retained native photo viewer. Fixture data
// and a decoded local PNG are the only inputs supplied through host APIs.
export async function verifyPhotosGestures(ctx) {
  const { page, check, state, snapshot, until, capture, control,
    clickName, clickLabel, isRoute } = ctx;
  const original = await state(), viewport = await snapshot();
  const touchPoints = await page.evaluate("navigator.maxTouchPoints");
  const fixture = structuredClone(original);
  Object.assign(fixture.settings, { lock_timeout: 0, reduced_motion: true,
    battery_saver: false, live_tiles: false, high_contrast: false, text_scale: 1, dark: true });
  fixture.alarms = []; fixture.events = [];
  fixture.installed = [...new Set([...fixture.installed, "Photos"])];
  fixture.app_data ||= {}; delete fixture.app_data["phone.photos"];
  const names = ["Guide photo one", "Guide photo two", "Guide photo three"];
  const named = (view, name) => view.elements.find(element => element.name === name);
  const frame = () => page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))");
  const near = (actual, expected, label, tolerance = 1.2) => assert(Number.isFinite(actual)
    && Math.abs(actual - expected) <= tolerance, `${label}: ${actual} versus ${expected}`);
  const box = element => {
    assert(element?.renderedBounds, "native transformed photo bounds are observed");
    return element.renderedBounds;
  };
  const send = async (method, parameters) => {
    const result = await page.send(method, parameters);
    assert(!result?.error, `${method}: ${JSON.stringify(result)}`);
  };
  let touching = false, source, failure;
  const touch = async (type, points = []) => {
    await send("Input.dispatchTouchEvent", { type,
      touchPoints: points.map(([x, y], id) => ({ x, y, id, radiusX: 3, radiusY: 3, force: 1 })) });
    touching = type === "touchStart" || type === "touchMove";
    await frame();
  };
  const tap = async point => { await touch("touchStart", [point]); await touch("touchEnd"); };
  const doubleTap = async point => { await tap(point); await tap(point); };
  const geometry = view => {
    const aperture = box(named(view, "PhotosViewerImage"));
    const content = named(view, "PhotosZoomContent"), scroll = named(view, "PhotosZoomScroll");
    assert(content && scroll, "the native content and ScrollViewer remain mounted at every zoom level");
    const scale = content.width / aperture.width;
    near(content.height, aperture.height * scale, "photo scale is uniform");
    assert(scale >= 1 - 0.002 && scale <= 3 + 0.002, "the app's zoom range is bounded");
    for (const [axis, extent] of [["x", aperture.width], ["y", aperture.height]]) {
      assert(Number.isFinite(scroll.scrollOffset[axis]) && scroll.scrollOffset[axis] >= -0.01
        && scroll.scrollOffset[axis] <= extent * (scale - 1) + 1.2, "native offsets remain finite and bounded");
    }
    return { aperture, content, scroll, scale };
  };
  const zoom = value => until(async () => {
    const result = geometry(await snapshot());
    return Math.abs(result.scale - value) <= 0.004 ? result : null;
  }, `native Photos zoom reaches ${value}`);
  const selected = name => until(async () => {
    const view = await snapshot();
    return named(view, "PhotosViewer") && view.elements.some(element => element.type === "TextBlock"
      && element.text === name && element.opacity > 0) ? view : null;
  }, `native viewer displays ${name}`);
  const at = (rect, x, y) => [rect.x + rect.width * x, rect.y + rect.height * y];
  const pixel = (image, view, point, expected, label) => {
    const sx = image.width / view.width, sy = image.height / view.height;
    for (let y = -2; y <= 2; y++) for (let x = -2; x <= 2; x++) {
      const observed = image.pixel(Math.round((point[0] + x) * sx), Math.round((point[1] + y) * sy));
      assert(observed.every((channel, index) => Math.abs(channel - expected[index]) <= 5),
        `${label}: expected ${expected}, observed ${observed}`);
    }
  };
  const load = async () => {
    await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(fixture))})`);
    await isRoute("Start");
    await page.evaluate('phoneApp.openApp("Photos")'); await isRoute({ App: "Photos" });
    await clickLabel(names[0]); await selected(names[0]); await zoom(1);
    await until(async () => {
      const view = await snapshot(), rect = geometry(view).aperture;
      pixel(await page.screenshot(), view, at(rect, 0.5, 0.5), [35, 94, 152], "decoded PNG readiness");
      return true;
    }, "the ordinary native image decoder paints the fixture");
  };
  const drag = async (rect, from, to) => {
    const a = at(rect, ...from), b = at(rect, ...to);
    await touch("touchStart", [a]);
    for (let step = 1; step <= 6; step++) {
      await touch("touchMove", [[a[0] + (b[0] - a[0]) * step / 6, a[1] + (b[1] - a[1]) * step / 6]]);
    }
    await touch("touchEnd");
  };
  const beginPinch = async rect => {
    const a = at(rect, 0.30, 0.32), b = at(rect, 0.70, 0.32);
    await touch("touchStart", [a]); await touch("touchStart", [a, b]);
    return [a, b];
  };
  try {
    source = await page.evaluate(`(async()=>{
      const canvas=document.createElement("canvas");canvas.width=1200;canvas.height=1600;
      const context=canvas.getContext("2d");
      for(const [index,color]of ["#146A81","#235E98","#694E9B"].entries()){
        context.fillStyle=color;context.fillRect(index*400,0,400,1600);
      }
      const blob=await new Promise(resolve=>canvas.toBlob(resolve,"image/png"));
      const key="media:photos-guide-"+crypto.randomUUID();
      const {putAssets}=await import("./phone-storage.js");
      await putAssets([{key,name:"Guide gesture fixture",kind:"image",mime:"image/png",bytes:await blob.arrayBuffer()}]);
      return key;
    })()`);
    fixture.photos = names.map(name => ({ id: fixture.next_id++, name, source, favorite: false }));
    await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 3 });
    await page.resize(360, 740); await frame();
    await check("Photos double tap keeps the touched image point fixed and native panning remains independent of fit paging", async () => {
      await load();
      const initial = geometry(await snapshot()), point = at(initial.aperture, 0.28, 0.30);
      await capture("photos-guide-fit");
      await doubleTap(point);
      const enlarged = await zoom(2);
      near(enlarged.scroll.scrollOffset.x, initial.aperture.width * 0.28, "double tap anchors horizontal offset");
      near(enlarged.scroll.scrollOffset.y, initial.aperture.height * 0.30, "double tap anchors vertical offset");
      const view = await snapshot(), image = await capture("photos-guide-double-tap");
      pixel(image, view, point, [20, 106, 129], "the touched image point stays beneath the finger");
      await drag(enlarged.aperture, [0.65, 0.56], [0.48, 0.44]);
      await until(async () => geometry(await snapshot()).scroll.scrollOffset.y > enlarged.scroll.scrollOffset.y + 10,
        "the native ScrollViewer pans an enlarged photograph");
      await selected(names[0]);
      await doubleTap(at(enlarged.aperture, 0.5, 0.4));
      const fitted = await zoom(1);
      assert.deepEqual(fitted.scroll.scrollOffset, { x: 0, y: 0 }, "fitting resets native offset without removing its owner");
      await drag(fitted.aperture, [0.82, 0.42], [0.18, 0.42]);
      await selected(names[1]); await zoom(1);
      await capture("photos-guide-fit-paged");
      assert.deepEqual((await state()).photos, fixture.photos, "zoom, pan and paging do not change saved photos");
    });

    await check("Photos pinch follows the moving midpoint and covered or cancelled contacts cannot continue zooming", async () => {
      await load();
      const initial = geometry(await snapshot()), rect = initial.aperture;
      const [a, b] = await beginPinch(rect), movedA = at(rect, 0.22, 0.32), movedB = at(rect, 0.82, 0.38);
      await touch("touchMove", [movedA, b]); await touch("touchMove", [movedA, movedB]);
      const scale = Math.hypot(rect.width * 0.60, rect.height * 0.06) / (rect.width * 0.40);
      const pinched = await zoom(scale);
      near(pinched.scroll.scrollOffset.x, rect.width * (0.50 * scale - 0.52), "moving midpoint horizontal anchor");
      near(pinched.scroll.scrollOffset.y, rect.height * (0.32 * scale - 0.35), "moving midpoint vertical anchor");
      await capture("photos-guide-pinch-midpoint");
      await touch("touchCancel"); await zoom(scale); await selected(names[0]);
      await doubleTap(at(rect, 0.5, 0.4)); await zoom(1);

      await beginPinch(rect); await touch("touchMove", [movedA, b]);
      const coveredScale = geometry(await snapshot()).scale;
      await clickName("AppBarMore");
      // The dismissal layer covers the page, but its centre can be behind
      // the expanded bar on a compact handset. Observe the cover's presence
      // and the menu's actual input target instead of clicking that centre.
      await until(async () => {
        const view = await snapshot(), dismiss = named(view, "AppBarDismiss");
        return dismiss?.enabled && dismiss.hitTestVisible && dismiss.height > 0;
      }, "native Photos command dismissal layer");
      await control(element => element.name === "AppBarMenuScroll", "expanded native Photos command menu");
      await touch("touchMove", [at(rect, 0.12, 0.25), at(rect, 0.90, 0.45)]);
      await touch("touchEnd"); await zoom(coveredScale); await selected(names[0]);
      await clickName("HardwareBack");
      await until(async () => !named(await snapshot(), "AppBarDismiss"), "Back dismisses the covering menu");
      await capture("photos-guide-cancelled-pinch");
      assert.deepEqual((await state()).photos, fixture.photos);
    });

    await check("compact light Photos preserves zoom on resize and retires old contacts across a replaced document", async () => {
      fixture.settings.dark = false;
      await page.resize(320, 740); await load();
      const rect = geometry(await snapshot()).aperture;
      const [a, b] = await beginPinch(rect);
      await touch("touchMove", [at(rect, 0.22, 0.32), b]);
      const scale = geometry(await snapshot()).scale;
      await page.resize(360, 640); await frame();
      await touch("touchMove", [at(rect, 0.12, 0.25), at(rect, 0.90, 0.45)]); await touch("touchEnd");
      await zoom(scale); await selected(names[0]);
      await capture("photos-guide-resized-light");
      await doubleTap(at(geometry(await snapshot()).aperture, 0.5, 0.4)); await zoom(1);
      const replacementRect = geometry(await snapshot()).aperture;
      await beginPinch(replacementRect);
      await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(fixture))})`);
      await isRoute("Start");
      await page.evaluate('phoneApp.openApp("Photos")'); await isRoute({ App: "Photos" });
      await clickLabel(names[0]); await selected(names[0]); await zoom(1);
      // Deliver the retired contacts after the replacement viewer is mounted.
      // Selecting a photo resets its zoom, so releasing on Start first would
      // hide a stale write behind that legitimate selection reset.
      await touch("touchMove", [at(replacementRect, 0.10, 0.20), at(replacementRect, 0.90, 0.50)]);
      await touch("touchEnd"); await zoom(1); await selected(names[0]);
      await doubleTap(at(geometry(await snapshot()).aperture, 0.5, 0.4)); await zoom(2);
      await capture("photos-guide-replacement-rearmed");
      assert.deepEqual((await state()).photos, fixture.photos, "old pointer tails cannot mutate the replacement document");
    });
  } catch (error) {
    failure = error; await capture("photos-guide-gesture-failure").catch(() => {}); throw error;
  } finally {
    const cleanup = [], restore = async action => { try { await action(); } catch (error) { cleanup.push(error); } };
    if (touching) await restore(() => touch("touchCancel"));
    await restore(() => page.resize(viewport.width, viewport.height));
    await restore(() => send("Emulation.setTouchEmulationEnabled", { enabled: touchPoints > 0,
      ...(touchPoints > 0 ? { maxTouchPoints: touchPoints } : {}) }));
    await restore(async () => {
      await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(original))})`); await isRoute("Start");
    });
    if (source) await restore(() => page.evaluate(`(async()=>{
      const {deleteAsset}=await import("./phone-storage.js");await deleteAsset(${JSON.stringify(source)});return true;
    })()`));
    if (cleanup.length) throw new AggregateError(failure ? [failure, ...cleanup] : cleanup,
      "Photos gesture fixture restoration failed");
  }
}

import assert from "node:assert/strict";

// Fixtures only provide ordinary overflowing content. Native wheel/touch input
// drives the existing Start/Apps ScrollViewers; the overlay has no input role.
// Mounted tests cover exact delay/extent math and virtualized ListBox identity.
export async function verifyScrollIndicators(ctx) {
  const { page, check, state, snapshot, until, capture, control, centre,
    clickName, edit, isRoute } = ctx;
  const original = await state(), viewport = await snapshot();
  const touchPoints = await page.evaluate("navigator.maxTouchPoints");
  const fixture = structuredClone(original);
  const source = fixture.tiles.find(tile => tile.app === "Phone" && !tile.target && !tile.children.length);
  assert(source, "scroll-indicator verification requires a Phone tile");
  Object.assign(fixture.settings, { lock_timeout: 0, reduced_motion: true,
    live_tiles: false, battery_saver: false, high_contrast: false,
    dark: true, text_scale: 1, more_tiles: false });
  fixture.alarms = []; fixture.events = [];
  fixture.installed = ["Alarms", "BatterySaver", "Calculator", "Calendar", "Camera", "Cortana",
    "DataSense", "Files", "Games", "InternetExplorer", "Maps", "Messaging", "Music", "Office",
    "OneNote", "Outlook", "People", "Phone", "Photos", "Settings", "Store", "Video", "Weather"];
  fixture.tiles = Array.from({ length: 18 }, (_, index) => ({ ...structuredClone(source),
    id: fixture.next_id++, label: `Scroll phone ${index + 1}`, size: "Medium",
    target: null, children: [], folder_tiles: [] }));
  const named = (view, name) => view.elements.find(element => element.name === name);
  const frame = () => page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))");
  const pause = milliseconds => page.evaluate(`new Promise(resolve=>setTimeout(()=>resolve(true),${milliseconds}))`);
  const visible = element => !!element && element.opacity > 0.95;
  const send = async (method, parameters) => {
    const result = await page.send(method, parameters);
    assert(!result?.error, `${method}: ${JSON.stringify(result)}`);
  };
  let touching = false, darkInk;
  const touch = async (type, points = []) => {
    await send("Input.dispatchTouchEvent", { type,
      touchPoints: points.map(([x, y], id) => ({ x, y, id, radiusX: 3, radiusY: 3, force: 1 })) });
    touching = type === "touchStart" || type === "touchMove";
    await frame();
  };
  const load = async data => {
    await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(data))})`);
    await isRoute("Start"); await frame();
    await control(element => element.name === "StartScroll", "native Start scroller");
  };
  const short = dark => {
    const data = structuredClone(fixture);
    data.tiles = data.tiles.slice(0, 2); data.settings.dark = dark;
    return data;
  };
  const sameViewport = (actual, expected) => {
    for (const key of ["x", "y", "width", "height"]) {
      assert(Math.abs(actual[key] - expected[key]) <= 0.6,
        `an indicator reserves no native viewport space (${key})`);
    }
  };
  const geometry = (view, prefix, scrollName) => {
    const scroll = named(view, scrollName), thumb = named(view, `${prefix}IndicatorVertical`);
    assert(scroll && visible(thumb), `${prefix} has a visible indicator while native content moves`);
    assert.equal(thumb.hit, false, "the native hit target is beneath the indicator");
    assert.equal(thumb.hitTestVisible, false, "the thumb never owns pointer input");
    assert.equal(thumb.focusable, false, "the thumb never enters keyboard traversal");
    assert(Math.abs(thumb.width - 3) <= 0.6, "the adapted overlay thickness stays constant");
    assert(Math.abs(thumb.x + thumb.width - (scroll.x + scroll.width - 2)) <= 0.6,
      "the indicator follows the existing viewport's trailing edge");
    assert(thumb.y >= scroll.y + 2 - 0.6 &&
      thumb.y + thumb.height <= scroll.y + scroll.height - 2 + 0.6,
      "the native thumb is bounded by its own scroller, excluding the Apps header");
    assert(!named(view, `${prefix}IndicatorHorizontal`), "a vertical surface has no horizontal indicator");
    return { scroll, thumb };
  };
  const moved = (prefix, scrollName, offset) => until(async () => {
    const view = await snapshot(), scroll = named(view, scrollName);
    return scroll?.scrollOffset.y > offset + 1 && visible(named(view, `${prefix}IndicatorVertical`)) ? view : null;
  }, `${prefix} native scroll movement exposes its indicator`);
  const hidden = prefix => until(async () => {
    const thumb = named(await snapshot(), `${prefix}IndicatorVertical`);
    return !thumb || thumb.opacity < 0.01;
  }, `${prefix} indicator retires after the native content settles`, 4000);
  let failure;
  try {
    await check("Start indicators overlay native content, pass wheel input through and disappear after movement", async () => {
      await load(fixture);
      const initial = await snapshot(), before = named(initial, "StartScroll");
      assert(!visible(named(initial, "StartIndicatorVertical")), "overflow alone does not keep an indicator visible");
      const document = await state();
      await page.wheel(...centre(before), 0, 180);
      let observed = geometry(await moved("Start", "StartScroll", before.scrollOffset.y), "Start", "StartScroll");
      sameViewport(observed.scroll, before); darkInk = observed.thumb.background;
      assert(darkInk, "the indicator uses a real theme brush");
      await capture("guide-start-scroll-indicator");

      // Send actual native wheel input at the painted thumb, not a test setter.
      const offset = observed.scroll.scrollOffset.y;
      await page.wheel(...centre(observed.thumb), 0, 180);
      observed = geometry(await moved("Start", "StartScroll", offset), "Start", "StartScroll");
      sameViewport(observed.scroll, before);
      await pause(450);
      assert(visible(named(await snapshot(), "StartIndicatorVertical")),
        "the indicator remains visible during the one-second idle delay");
      await hidden("Start");
      assert.deepEqual(await state(), document, "native scrolling and indicator timing preserve the saved document");
      await capture("guide-start-scroll-indicator-hidden");

      await page.wheel(...centre(observed.scroll), 0, 150);
      await moved("Start", "StartScroll", observed.scroll.scrollOffset.y);
      // The shell may restore a native Start offset on load. Replacing the
      // active tall document with a short one gives an unambiguous no-overflow
      // assertion; the mounted epoch test covers retained-view cancellation.
      await load(short(true));
      assert(!named(await snapshot(), "StartIndicatorVertical"),
        "a replacement nonoverflowing Start document does not inherit the earlier thumb");
    });

    await check("narrow light Apps indicators follow real touch inertia and disappear for short search results", async () => {
      await page.resize(320, 740); await frame();
      await load(short(false)); await clickName("AllApps"); await isRoute("Apps");
      const before = await control(element => element.name === "AppsScroll", "native Apps scroller");
      const document = await state();
      await page.wheel(...centre(before), 0, 180);
      const observed = geometry(await moved("Apps", "AppsScroll", before.scrollOffset.y), "Apps", "AppsScroll");
      sameViewport(observed.scroll, before);
      assert.notEqual(observed.thumb.background, darkInk, "light theme updates the indicator's native ink");
      await capture("guide-apps-scroll-indicator-light");

      await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 2 });
      const scroll = await control(element => element.name === "AppsScroll", "Apps touch viewport");
      const x = scroll.x + scroll.width * 0.7, y = scroll.y + scroll.height * 0.8;
      const distance = Math.min(260, scroll.height * 0.5);
      const touchOffset = scroll.scrollOffset.y;
      await touch("touchStart", [[x, y]]);
      for (let step = 1; step <= 5; step++) {
        await touch("touchMove", [[x, y - distance * step / 5]]);
      }
      geometry(await moved("Apps", "AppsScroll", touchOffset), "Apps", "AppsScroll");
      await touch("touchEnd");
      let previous = named(await snapshot(), "AppsScroll").scrollOffset.y;
      let lastMovement = Date.now(), inertiaSamples = 0, missedActivity = false;
      await until(async () => {
        const view = await snapshot(), offset = named(view, "AppsScroll").scrollOffset.y;
        if (Math.abs(offset - previous) > 0.05) {
          inertiaSamples++; lastMovement = Date.now();
          missedActivity ||= !visible(named(view, "AppsIndicatorVertical"));
        }
        previous = offset;
        return Date.now() - lastMovement > 250;
      }, "the native Apps scroller completes its inertial movement", 5000);
      assert(inertiaSamples > 0, "native touch release produced observed inertial movement");
      assert.equal(missedActivity, false, "every observed inertial scroll step retains a visible indicator");
      await hidden("Apps"); await isRoute("Apps");
      assert.deepEqual(await state(), document, "flicking the app list never launches a row or alters data");
      await clickName("AppSearchOpen"); await edit("AppSearch", "Phone");
      await control(element => element.name === "App-phone", "Phone search result");
      const result = await snapshot();
      assert(!named(result, "AppsIndicatorVertical") && !named(result, "AppsIndicatorHorizontal"),
        "the shorter filtered native extent removes both scroll indicators");
      await capture("guide-apps-search-no-scroll-indicator");
    });
  } catch (error) {
    failure = error; await capture("guide-scroll-indicator-failure").catch(() => {}); throw error;
  } finally {
    const cleanup = [], restore = async action => { try { await action(); } catch (error) { cleanup.push(error); } };
    if (touching) await restore(() => touch("touchCancel"));
    await restore(() => page.resize(viewport.width, viewport.height));
    await restore(() => send("Emulation.setTouchEmulationEnabled", { enabled: touchPoints > 0,
      ...(touchPoints > 0 ? { maxTouchPoints: touchPoints } : {}) }));
    await restore(async () => {
      await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(original))})`); await isRoute("Start");
    });
    if (cleanup.length) throw new AggregateError(failure ? [failure, ...cleanup] : cleanup,
      "scroll-indicator fixture restoration failed");
  }
}

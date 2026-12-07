import assert from "node:assert/strict";
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";

// Fixtures only provide ordinary overflowing content. Native wheel/touch input
// drives the existing Start/Apps ScrollViewers; the overlay has no input role.
// Mounted tests cover exact delay/extent math and virtualized ListBox identity.
export async function verifyScrollIndicators(ctx) {
  const { page, check, state, snapshot, until, capture, control, centre,
    clickName, edit, isRoute, output } = ctx;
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
  let touching = false, observingFlick = false, darkInk;
  const touch = async (type, points = []) => {
    if (type === "touchStart" || type === "touchMove") touching = true;
    await send("Input.dispatchTouchEvent", { type,
      touchPoints: points.map(([x, y], id) => ({ x, y, id, radiusX: 3, radiusY: 3, force: 1 })) });
    if (type === "touchEnd" || type === "touchCancel") touching = false;
  };
  const observeFlick = async () => {
    await page.evaluate(`(() => {
      const events = [], frames = [];
      let resolve, timer, animation, complete = false, released = false;
      let previous, lastMovement, releasedAt;
      const result = new Promise(done => { resolve = done; });
      const finish = extra => {
        if (complete) return;
        complete = true;
        clearTimeout(timer); cancelAnimationFrame(animation);
        for (const type of ["pointerdown", "pointermove", "pointerup", "pointercancel"])
          window.removeEventListener(type, pointer);
        resolve({ events, frames, ...extra });
      };
      const sample = (time, phase) => {
        const elements = JSON.parse(phoneApp.inspectView()).elements;
        const scroll = elements.find(element => element.name === "AppsScroll");
        const thumb = elements.find(element => element.name === "AppsIndicatorVertical");
        if (!scroll) throw new Error("Apps scroller disappeared during the native flick");
        const value = { time, phase, offset: scroll.scrollOffset.y, opacity: thumb?.opacity ?? 0 };
        frames.push(value);
        return value;
      };
      const tick = time => {
        try {
          const current = sample(time, "inertia");
          if (Math.abs(current.offset - previous) > 0.05) lastMovement = time;
          previous = current.offset;
          if (time - lastMovement >= 250) finish({ settled: true });
          else if (time - releasedAt >= 5000) finish({ timedOut: true });
          else animation = requestAnimationFrame(tick);
        } catch (error) { finish({ error: String(error) }); }
      };
      const pointer = event => {
        if (event.pointerType !== "touch") return;
        events.push({ type: event.type, time: event.timeStamp, observedAt: performance.now(),
          x: event.clientX, y: event.clientY, trusted: event.isTrusted });
        if (event.type === "pointercancel") finish({ cancelled: true });
        if (event.type !== "pointerup" || released) return;
        released = true;
        // Sample at release before the next animation frame. Reading the
        // tree before dispatching release ages the flick instead.
        queueMicrotask(() => {
          if (complete) return;
          try {
            releasedAt = lastMovement = performance.now();
            previous = sample(releasedAt, "release").offset;
            animation = requestAnimationFrame(tick);
          } catch (error) { finish({ error: String(error) }); }
        });
      };
      for (const type of ["pointerdown", "pointermove", "pointerup", "pointercancel"])
        window.addEventListener(type, pointer);
      timer = setTimeout(() => finish({ timedOut: true }), 6500);
      globalThis.__phoneScrollIndicatorFlickProbe = { result, stop: () => finish({ stopped: true }) };
      return true;
    })()`);
    observingFlick = true;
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
      let inertia, touchOffset, distance, moving = [];
      for (let attempt = 0; attempt < 3; attempt++) {
        const scroll = await control(element => element.name === "AppsScroll", "Apps touch viewport");
        if (attempt > 0) {
          await page.wheel(...centre(scroll), 0, -10000);
          await frame();
        }
        const currentScroll = await control(element => element.name === "AppsScroll", "Apps touch viewport");
        const x = currentScroll.x + currentScroll.width * 0.7, y = currentScroll.y + currentScroll.height * 0.8;
        distance = Math.min(260, currentScroll.height * 0.5);
        touchOffset = currentScroll.scrollOffset.y;
        await observeFlick();
        // The native velocity tracker treats a 40 ms gap as a stopped finger.
        // Pipeline touchStart/touchMove/touchEnd dispatch so slow SwiftShader
        // repaints cannot insert >40 ms gaps between physical flick samples.
        const events = [touch("touchStart", [[x, y]])];
        for (let step = 1; step <= 8; step++) {
          await new Promise(resolve => setTimeout(resolve, 12));
          events.push(touch("touchMove", [[x, y - distance * step / 8]]));
        }
        await new Promise(resolve => setTimeout(resolve, 12));
        events.push(touch("touchEnd"));
        await Promise.all(events);
        inertia = await page.evaluate("globalThis.__phoneScrollIndicatorFlickProbe.result");
        moving = inertia.frames.filter((value, index, frames) => index > 0 &&
          value.offset > frames[index - 1].offset + 0.05);
        if (inertia.settled && !inertia.error && moving.length > 0 &&
          Math.max(...inertia.frames.map(value => value.offset)) > touchOffset + distance + 1) break;
      }
      if (output) {
        await mkdir(output, { recursive: true });
        await writeFile(path.join(output, "guide-apps-scroll-inertia-frames.json"),
          JSON.stringify({ touchOffset, distance, ...inertia }, null, 2));
      }
      assert(inertia.settled && !inertia.error, `native flick observation completed: ${JSON.stringify(inertia)}`);
      assert(inertia.events.some(event => event.type === "pointerup" && event.trusted),
        "the observed release came through Chromium's native touch input");
      assert(moving.length > 0, "native touch release produced observed inertial movement");
      assert(Math.max(...inertia.frames.map(value => value.offset)) > touchOffset + distance + 1,
        "native inertia advances beyond the entire physical drag distance");
      assert(moving.every(value => value.opacity > 0.95),
        "every observed inertial scroll step retains a visible indicator");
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
    if (observingFlick) await restore(() => page.evaluate(`(() => {
      globalThis.__phoneScrollIndicatorFlickProbe?.stop();
      delete globalThis.__phoneScrollIndicatorFlickProbe;
      return true;
    })()`));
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

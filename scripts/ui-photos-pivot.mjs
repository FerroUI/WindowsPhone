import assert from "node:assert/strict";
import { sleep } from "../FerroUI/scripts/browser/harness.mjs";

// Isolated local images exercise native paging and virtualized-list restoration.
// All taps, keyboard events and pans use host input; inspection is read-only.
export async function verifyPhotosPivot(ctx) {
  const { page, check, state, snapshot, until, capture, centre, control,
    clickName, clickLabel, isRoute } = ctx;
  const original = await state(), viewport = await snapshot();
  const fixture = structuredClone(original);
  Object.assign(fixture.settings, { lock_timeout: 0, reduced_motion: false,
    battery_saver: false, live_tiles: false, high_contrast: false, text_scale: 1, dark: true });
  fixture.alarms = []; fixture.events = [];
  fixture.installed = [...new Set([...fixture.installed, "Photos"])];
  fixture.photos = Array.from({ length: 90 }, (_, index) => ({ id: fixture.next_id++,
    name: `Pivot photo ${String(index).padStart(3, "0")}`, source: "forest", favorite: index % 2 === 0 }));
  fixture.app_data ||= {};
  fixture.app_data["phone.photos"] = { version: 1, albums: { next_id: 17,
    groups: Array.from({ length: 16 }, (_, index) => ({ id: index + 1,
      name: `Pivot album ${String(index).padStart(2, "0")}`, items: fixture.photos.map(photo => photo.id) })) } };
  const named = (view, name) => view.elements.find(element => element.name === name);
  const frame = () => page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))");
  const load = async data => {
    await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(data))})`);
    await isRoute("Start");
    await page.evaluate('phoneApp.openApp("Photos")');
    await isRoute({ App: "Photos" });
  };
  const selected = index => until(async () => {
    const pivot = named(await snapshot(), "PhotosPivot");
    return /Pivot$/.test(pivot?.type || "") && pivot.selectedIndex === index;
  }, `native Photos section ${index}`);
  const row = async (name, prefix) => {
    const list = await control(element => element.name === name, `${name} visible viewport`);
    return until(async () => (await snapshot()).elements.filter(element => /Button$/.test(element.type) &&
      element.hit && element.automationName?.startsWith(prefix) && element.x >= list.x - 1 &&
      element.x + element.width <= list.x + list.width + 1 && element.y >= list.y &&
      element.y + element.height <= list.y + list.height).sort((a, b) => a.y - b.y || a.x - b.x)[0],
    `complete visible row in ${name}`);
  };
  const settledRow = async (name, prefix) => {
    let previous, stable = 0;
    return until(async () => {
      const current = await row(name, prefix);
      stable = previous?.automationName === current.automationName && Math.abs(previous.y - current.y) < 0.2 ? stable + 1 : 0;
      previous = current;
      await frame();
      return stable >= 2 ? current : undefined;
    }, `${name} finishes scrolling/restoration`);
  };
  const sameRow = (actual, expected, message) => {
    assert.equal(actual.automationName, expected.automationName, message);
    assert(Math.abs(actual.y - expected.y) < 2, `${message}: within-row position is restored`);
  };
  const touch = (type, point) => page.send("Input.dispatchTouchEvent", { type,
    touchPoints: point ? [{ x: point[0], y: point[1], id: 1, radiusX: 2, radiusY: 2, force: 1 }] : [] });
  const pan = async name => {
    const list = await control(element => element.name === name, `${name} touch viewport`);
    const y = list.y + list.height * 0.55, start = list.x + list.width - 28, end = list.x + 28;
    await touch("touchStart", [start, y]);
    for (let step = 1; step <= 10; step++) {
      await touch("touchMove", [start + (end - start) * step / 10, y]);
      await sleep(16);
    }
    await touch("touchEnd");
  };
  try {
    await page.resize(320, 640);
    await load(fixture);
    await check("Photos native Pivot preserves independent photo/album anchors and owns keyboard and touch paging", async () => {
      await selected(0);
      const initial = await row("PhotosAllList", "Pivot photo ");
      await page.wheel(...centre(await control(element => element.name === "PhotosAllList", "all photo list")), 0, 330);
      await until(async () => (await row("PhotosAllList", "Pivot photo ")).automationName !== initial.automationName,
        "all photos scroll vertically");
      const all = await settledRow("PhotosAllList", "Pivot photo ");
      await clickLabel("albums"); await selected(1);
      await page.press("ArrowRight"); await selected(2);
      await page.wheel(...centre(await control(element => element.name === "PhotosFavoritesList", "favorites list")), 0, 190);
      const favorites = await settledRow("PhotosFavoritesList", "Pivot photo ");
      await control(element => element.name === "HeaderClipper" && element.focused, "Photos header has keyboard focus");
      await page.press("ArrowRight"); await selected(0);
      sameRow(await settledRow("PhotosAllList", "Pivot photo "), all, "cyclic keyboard navigation keeps the all-photo anchor");
      await page.send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 1 });
      await pan("PhotosAllList"); await selected(1);
      assert(!named(await snapshot(), "PhotosViewer"), "a horizontal pan never opens its starting photo");
      await page.send("Emulation.setTouchEmulationEnabled", { enabled: false });
      await page.wheel(...centre(await control(element => element.name === "PhotosAlbumsList", "albums list")), 0, 230);
      const albumRow = await settledRow("PhotosAlbumsList", "Pivot album ");
      await page.click(...centre(albumRow));
      await control(element => element.name === "PhotosAlbumList", "standalone album page");
      assert(!named(await snapshot(), "PhotosPivot"), "album detail has no hidden native Pivot");
      await clickName("HardwareBack"); await selected(1);
      sameRow(await settledRow("PhotosAlbumsList", "Pivot album "), albumRow, "album Back restores the albums list");
      await clickLabel("favorites"); await selected(2);
      sameRow(await settledRow("PhotosFavoritesList", "Pivot photo "), favorites, "favorites keeps its independent anchor");
      const photo = await row("PhotosFavoritesList", "Pivot photo ");
      await page.click(...centre(photo));
      await control(element => element.name === "PhotosViewer", "selected photo viewer");
      assert(!named(await snapshot(), "PhotosPivot"));
      await clickName("HardwareBack"); await selected(2);
      sameRow(await settledRow("PhotosFavoritesList", "Pivot photo "), favorites, "photo Back restores the exact favorite position");
      await capture("photos-native-pivot-restored");
      assert.deepEqual((await state()).photos, fixture.photos, "native navigation does not mutate photos");
      assert.deepEqual((await state()).app_data["phone.photos"], fixture.app_data["phone.photos"]);
    });
    await check("Photos reduced-motion panes retain scroll and album selection remains outside paging", async () => {
      const reduced = structuredClone(fixture); reduced.settings.reduced_motion = true;
      await load(reduced);
      await page.wheel(...centre(await control(element => element.name === "PhotosAllList", "static all list")), 0, 270);
      const all = await settledRow("PhotosAllList", "Pivot photo ");
      await clickLabel("favorites");
      await control(element => element.name === "PhotosFavoritesList", "static favorites list");
      await clickLabel("all");
      sameRow(await settledRow("PhotosAllList", "Pivot photo "), all, "reduced-motion pane replacement restores its photo rows");
      assert(!/Pivot$/.test(named(await snapshot(), "PhotosPivot")?.type || ""));
      await clickLabel("albums"); await clickLabel("Pivot album 00");
      await clickLabel("more"); await clickLabel("add or remove photos");
      await control(element => element.name === "PhotosSelectionList", "album selection grid");
      assert(!named(await snapshot(), "PhotosPivot"), "selection has no competing section navigation");
      await capture("photos-album-selection-page");
      await clickName("HardwareBack");
      await control(element => element.name === "PhotosAlbumList", "cancel returns to album");
      assert.deepEqual((await state()).app_data["phone.photos"], fixture.app_data["phone.photos"], "cancelling selection preserves membership");
    });
  } catch (error) {
    await capture("photos-pivot-failure").catch(() => {});
    throw error;
  } finally {
    await touch("touchCancel").catch(() => {});
    await page.send("Emulation.setTouchEmulationEnabled", { enabled: false });
    await page.resize(viewport.width, viewport.height);
    await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(original))})`);
    await isRoute("Start");
  }
}

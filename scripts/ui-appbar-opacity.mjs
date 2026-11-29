import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import path from "node:path";

// A real Photos viewer exercises the SDK policy in the published composition.
// A local PNG uses the ordinary asset store/decoder; every application command
// comes from native input. Framebuffer samples independently establish alpha.
export async function verifyApplicationBarOpacity(ctx) {
  const { page, check, state, snapshot, until, capture, clickName, clickLabel,
    control, centre, isRoute, output } = ctx;
  const original = await state(), viewport = await snapshot(), evidence = [];
  const fixture = structuredClone(original), title = "Application bar color study";
  Object.assign(fixture.settings, { lock_timeout: 0, reduced_motion: true,
    battery_saver: false, live_tiles: false, high_contrast: false, text_scale: 1 });
  fixture.alarms = []; fixture.events = [];
  fixture.installed = [...new Set([...fixture.installed, "Photos"])];
  fixture.app_data ||= {}; delete fixture.app_data["phone.photos"];
  const id = fixture.next_id++;
  const named = (view, name) => view.elements.find(element => element.name === name);
  const box = element => {
    assert(element?.renderedBounds, "the real native element has transformed bounds");
    return element.renderedBounds;
  };
  const near = (actual, expected, label, tolerance = 1) => assert(Number.isFinite(actual)
    && Math.abs(actual - expected) <= tolerance, `${label}: ${actual} versus ${expected}`);
  const sameBox = (actual, expected, label) => {
    for (const key of ["x", "y", "width", "height"]) near(actual[key], expected[key], `${label} ${key}`);
  };
  const frame = () => page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))");
  const closed = () => until(async () => {
    const view = await snapshot();
    return !named(view, "AppBarDismiss") && named(view, "AppBarMore")?.hit ? view : null;
  }, "native application bar collapses");
  const load = async dark => {
    fixture.settings.dark = dark;
    await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(fixture))})`);
    await isRoute("Start");
    await page.evaluate('phoneApp.openApp("Photos")');
    await isRoute({ App: "Photos" });
    await control(element => element.name === "PhotosAllList", "native Photos library");
  };
  const viewer = async () => {
    await clickLabel(title);
    await control(element => element.name === "AppBarAction-favorite", "native photo favorite command");
    await until(async () => {
      const view = await snapshot(), aperture = box(named(view, "PhotosViewerImage"));
      const image = await page.screenshot();
      pixelPatch(image, view, { x: aperture.x + aperture.width / 2, y: aperture.y + aperture.height / 2 },
        [35, 94, 152], "decoded photo readiness");
      return true;
    }, "the decoded local PNG paints its known middle color band");
    await frame();
  };
  const rgb = value => {
    assert(/^#[0-9a-f]{8}$/i.test(value), `a solid native ARGB brush is observed: ${value}`);
    return [3, 5, 7].map(index => Number.parseInt(value.slice(index, index + 2), 16));
  };
  const geometry = (view, overlay) => {
    const root = box(named(view, "PhoneContentPage"));
    const content = box(named(view, "PhonePageContent"));
    const bar = box(named(view, "PhoneApplicationBar"));
    sameBox(content, { ...root, height: root.height - (overlay ? 0 : 60) }, "collapsed page reservation");
    near(bar.x, root.x, "bar aligns with the page's left edge");
    near(bar.width, root.width, "bar fills the page width");
    near(bar.height, 60, "collapsed command extent");
    near(bar.y + bar.height, root.y + root.height, "bar keeps its bottom edge");
    assert.equal(named(view, "PhoneApplicationBar").opacity, 1,
      "background alpha never fades the native command tree");
    return { root, content, bar, aperture: overlay ? box(named(view, "PhotosViewerImage")) : null };
  };
  const pixelPatch = (image, view, point, expected, label) => {
    const sx = image.width / view.width, sy = image.height / view.height, pixels = [];
    for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++) {
      const x = Math.round((point.x + dx) * sx), y = Math.round((point.y + dy) * sy);
      assert(x >= 0 && x < image.width && y >= 0 && y < image.height, `${label}: framebuffer sample is bounded`);
      const actual = image.pixel(x, y);
      assert(actual.every((channel, index) => Math.abs(channel - expected[index]) <= 5),
        `${label}: expected ${expected}, observed ${actual}`);
      pixels.push(actual);
    }
    return { point, expected, pixels };
  };
  const opaqueInk = (image, view, name, dark) => {
    const glyph = named(view, name), bounds = box(glyph);
    assert.equal(glyph.opacity, 1, "the native glyph remains fully opaque");
    const sx = image.width / view.width, sy = image.height / view.height;
    const left = Math.max(0, Math.ceil(bounds.x * sx)), top = Math.max(0, Math.ceil(bounds.y * sy));
    const right = Math.min(image.width, Math.floor((bounds.x + bounds.width) * sx));
    const bottom = Math.min(image.height, Math.floor((bounds.y + bounds.height) * sy));
    let ink = 0;
    for (let y = top; y < bottom; y++) for (let x = left; x < right; x++) {
      if (image.pixel(x, y).every(channel => dark ? channel >= 245 : channel <= 10)) ink++;
    }
    assert(ink >= 6 * sx * sy, `${name}: full-contrast command ink is visible (${ink} pixels)`);
    return ink;
  };
  const paint = async (name, dark) => {
    const view = await closed(), layout = geometry(view, true), image = await capture(name);
    const surface = rgb(named(view, "PhoneApplicationBar").background), color = [35, 94, 152];
    const x = layout.aperture.x + layout.aperture.width / 2;
    // The tall PNG fits the aperture's height; its middle color band reaches
    // the bottom. Sample below the 40-unit circles, inside the 60-unit bar.
    const point = { x, y: layout.bar.y + layout.bar.height - 6 };
    assert(point.y > layout.aperture.y && point.y < layout.aperture.y + layout.aperture.height,
      "the measured sample is inside the native image aperture beneath commands");
    const uncovered = pixelPatch(image, view, { x, y: layout.bar.y - 8 }, color, `${name}: uncovered image`);
    const overlay = pixelPatch(image, view, point,
      surface.map((channel, index) => Math.round(0.5 * channel + 0.5 * color[index])), name);
    const ink = opaqueInk(image, view, "AppBarGlyph-favorite", dark);
    evidence.push({ name, opacity: 0.5, dark, layout, uncovered, overlay, ink });
    return layout;
  };
  const expand = async (before, dark, captureName) => {
    await clickName("AppBarMore");
    await control(element => element.name === "AppBarAction-favorite", "expanded favorite command");
    const view = await snapshot();
    assert(named(view, "AppBarDismiss"), "expanded commands own their native dismissal surface");
    sameBox(box(named(view, "PhonePageContent")), before.content, "menu expansion retains the page viewport");
    sameBox(box(named(view, "PhotosViewerImage")), before.aperture, "menu expansion retains the image aperture");
    if (captureName) {
      const image = await capture(captureName), bar = box(named(view, "PhoneApplicationBar"));
      const sample = pixelPatch(image, view, { x: bar.x + 9, y: bar.y + 25 },
        rgb(named(view, "PhoneApplicationBar").background), captureName);
      const ink = opaqueInk(image, view, "AppBarGlyph-favorite", dark);
      evidence.push({ name: captureName, expanded: true, sample, ink });
    }
  };
  const favorite = async value => {
    await clickName(value ? "AppBarAction-favorite" : "AppBarAction-remove favorite");
    await until(async () => (await state()).photos.find(photo => photo.id === id)?.favorite === value,
      "the real native favorite command persists its photo change");
    await closed(); await isRoute({ App: "Photos" });
  };
  let source;
  try {
    source = await page.evaluate(`(async()=>{
      const canvas=document.createElement("canvas");canvas.width=300;canvas.height=1200;
      const context=canvas.getContext("2d");
      for(const [index,color]of ["#146A81","#235E98","#694E9B"].entries()){
        context.fillStyle=color;context.fillRect(index*100,0,100,1200);
      }
      const blob=await new Promise(resolve=>canvas.toBlob(resolve,"image/png"));
      const key="media:appbar-opacity-"+crypto.randomUUID();
      const {putAssets}=await import("./phone-storage.js");
      await putAssets([{key,name:${JSON.stringify(title)},kind:"image",mime:"image/png",bytes:await blob.arrayBuffer()}]);
      return key;
    })()`);
    fixture.photos = [{ id, name: title, source, favorite: false }];
    await check("Photos retains opaque library reservation and overlays its native viewer with measured half-transparent commands", async () => {
      await load(true);
      const hub = await closed(), layout = geometry(hub, false), image = await capture("appbar-photos-library-opaque");
      const sample = pixelPatch(image, hub, { x: layout.bar.x + 9, y: layout.bar.y + 30 },
        rgb(named(hub, "PhoneApplicationBar").background), "opaque library");
      evidence.push({ name: "appbar-photos-library-opaque", opacity: 1, layout, sample });
      await viewer();
      const before = await paint("appbar-photos-translucent-dark", true);
      await expand(before, true, "appbar-photos-expanded-dark");
      await clickName("HardwareBack"); geometry(await closed(), true);
      await favorite(true);
      await clickName("AppBarMore"); await favorite(false);
      sameBox(box(named(await snapshot(), "PhotosViewerImage")), before.aperture,
        "collapsed and expanded native actions preserve the image aperture");
      assert.deepEqual((await state()).photos, fixture.photos, "favorite round trip preserves the local fixture");
    });
    await check("Compact light Photos commands retain full ink, real zoom input and stable content through menu dismissal", async () => {
      await page.resize(320, 740);
      await until(async () => (await snapshot()).width === 320, "compact native viewport");
      await load(false); await viewer();
      const before = await paint("appbar-photos-translucent-light", false);
      await expand(before, false, "appbar-photos-expanded-light");
      await clickLabel("zoom in"); await closed();
      const scroll = await control(element => element.name === "PhotosZoomScroll", "native photo zoom surface");
      const zoomed = named(await snapshot(), "PhotosZoomContent");
      near(zoomed.width, before.aperture.width * 1.5, "zoom uses the full overlaid width");
      near(zoomed.height, before.aperture.height * 1.5, "zoom uses the full overlaid height");
      await page.wheel(...centre(scroll), 0, 80);
      const offset = await until(async () => {
        const value = named(await snapshot(), "PhotosZoomScroll").scrollOffset;
        return value.y > 0 ? value : null;
      }, "native viewer scrolls the zoomed image");
      await expand(before, false);
      assert.deepEqual(named(await snapshot(), "PhotosZoomScroll").scrollOffset, offset,
        "opening the menu retains the native zoom scroll position");
      await clickName("HardwareBack"); await closed();
      assert.deepEqual(named(await snapshot(), "PhotosZoomScroll").scrollOffset, offset,
        "Back dismisses commands without scrolling the photograph");
      await clickName("AppBarMore"); await clickLabel("zoom out"); await closed();
      const fitted = await snapshot();
      const fittedScroll = named(fitted, "PhotosZoomScroll");
      const fittedContent = box(named(fitted, "PhotosZoomContent"));
      assert(fittedScroll, "fitted viewing retains its native input and scrolling owner");
      assert.deepEqual(fittedScroll.scrollOffset, { x: 0, y: 0 }, "the real zoom-out command restores the fitted origin");
      assert(Math.abs(fittedContent.width - before.aperture.width) < 1 && Math.abs(fittedContent.height - before.aperture.height) < 1,
        "the real zoom-out command restores fitted image geometry");
      sameBox(box(named(await snapshot(), "PhotosViewerImage")), before.aperture,
        "zoom and command dismissal keep the same content aperture");
      assert.deepEqual((await state()).photos, fixture.photos, "viewing commands preserve photo data");
    });
  } catch (error) {
    await capture("appbar-opacity-failure").catch(() => {});
    throw error;
  } finally {
    try {
      await page.resize(viewport.width, viewport.height);
      await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(original))})`);
      await isRoute("Start");
    } finally {
      if (source) await page.evaluate(`import("./phone-storage.js").then(storage=>storage.deleteAsset(${JSON.stringify(source)}))`);
      await writeFile(path.join(output, "appbar-opacity-pixels.json"), JSON.stringify(evidence, null, 2));
    }
  }
}

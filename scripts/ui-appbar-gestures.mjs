import assert from "node:assert/strict";

// Actual OneNote and People command surfaces exercise the published input path.
// The fixture imports data only; every reveal, cancellation and command uses
// native pointer/key input. WP7 guide pp.30–37 supports portrait upward reveal.
export async function verifyApplicationBarGestures(ctx) {
  const { page, check, state, snapshot, until, capture, control, centre,
    clickName, isRoute } = ctx;
  const original = await state(), viewport = await snapshot();
  const touchPoints = await page.evaluate("navigator.maxTouchPoints");
  const fixture = structuredClone(original);
  Object.assign(fixture.settings, { lock_timeout: 0, reduced_motion: true,
    battery_saver: false, live_tiles: false, high_contrast: false, text_scale: 1, dark: true });
  fixture.alarms = []; fixture.events = []; fixture.notes = [];
  fixture.contacts = [{ id: fixture.next_id++, name: "Ada Bar Gesture", phone: "+12025550118",
    email: "bar-gesture@example.test", company: "Local gesture fixture", favorite: false, color: "#1BA1E2" }];
  fixture.installed = [...new Set([...fixture.installed, "OneNote", "People"])];
  fixture.app_data ||= {}; delete fixture.app_data["phone.onenote"]; delete fixture.app_data["phone.people"];
  const named = (view, name) => view.elements.find(element => element.name === name);
  const frame = () => page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))");
  const send = async (method, parameters) => {
    const result = await page.send(method, parameters);
    assert(!result?.error, `${method}: ${JSON.stringify(result)}`);
  };
  let touching = false;
  const touch = async (type, points = []) => {
    await send("Input.dispatchTouchEvent", { type,
      touchPoints: points.map(([x, y], id) => ({ x, y, id, radiusX: 3, radiusY: 3, force: 1 })) });
    touching = type === "touchStart" || type === "touchMove";
    await frame();
  };
  const load = async app => {
    await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(fixture))})`);
    await isRoute("Start");
    await page.evaluate(`phoneApp.openApp(${JSON.stringify(app)})`);
    await isRoute({ App: app });
    await control(element => element.name === "AppBarMore", `${app} native application bar`);
    await frame();
  };
  const closed = () => until(async () => {
    const view = await snapshot();
    return named(view, "AppBarMore")?.hit && !named(view, "AppBarDismiss") ? view : null;
  }, "native application bar is collapsed");
  const opened = () => until(async () => {
    const view = await snapshot();
    return named(view, "AppBarDismiss")?.hit ? view : null;
  }, "native upward gesture reveals application commands");
  const box = element => {
    assert(element?.renderedBounds, "native transformed control bounds are available");
    return element.renderedBounds;
  };
  const sameBox = (actual, expected, label) => {
    for (const key of ["x", "y", "width", "height"]) {
      assert(Math.abs(actual[key] - expected[key]) <= 0.75, `${label}: ${key} stays stable`);
    }
  };
  const stroke = async (name, dx, dy) => {
    const [x, y] = centre(await control(element => element.name === name, name));
    await touch("touchStart", [[x, y]]);
    for (let step = 1; step <= 6; step++) {
      await touch("touchMove", [[x + dx * step / 6, y + dy * step / 6]]);
    }
    await touch("touchEnd");
  };
  const noDialog = async () => {
    assert(!named(await snapshot(), "FormField0"), "a rejected/reveal gesture never invokes the native new command");
  };
  let failure;
  try {
    await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 3 });
    await check("Default application bar distinguishes upward reveal, rejected strokes, cancellation and real command taps", async () => {
      await load("OneNote");
      const before = box(named(await closed(), "PhonePageContent"));
      for (const [dx, dy] of [[0, -16], [0, 16], [16, 0], [16, -16]]) {
        await stroke("AppBarAction-new", dx, dy); await closed(); await noDialog();
      }
      const [x, y] = centre(await control(element => element.name === "AppBarAction-new", "new note command"));
      await touch("touchStart", [[x, y]]); await touch("touchMove", [[x, y - 90]]);
      await noDialog(); await closed();
      await touch("touchCancel"); await closed(); await noDialog();
      await touch("touchStart", [[x, y]]); await touch("touchMove", [[x, y - 16]]);
      await touch("touchStart", [[x, y - 16], [x + 20, y]]);
      await touch("touchMove", [[x, y - 100], [x + 20, y - 50]]);
      await touch("touchEnd"); await closed(); await noDialog();

      await stroke("AppBarAction-new", 0, -90);
      const expanded = await opened(); await noDialog();
      sameBox(box(named(expanded, "PhonePageContent")), before, "opening commands preserves page content");
      assert(named(expanded, "AppBarLabel-new")?.hit, "reveal exposes the primary command's text hint");
      await capture("appbar-guide-default-revealed");
      await clickName("HardwareBack"); await closed(); await isRoute({ App: "OneNote" });
      sameBox(box(named(await snapshot(), "PhonePageContent")), before, "Back preserves page content");
      await clickName("AppBarAction-new");
      await control(element => element.name === "FormField0", "native new-note dialog");
      await capture("appbar-guide-default-command");
      await clickName("DialogCancel"); await closed();
      assert.deepEqual((await state()).notes, fixture.notes, "cancelled native editing preserves data");
    });

    await check("Mini application bar reveals typed commands and retires held input across route, document and viewport changes", async () => {
      await load("People");
      // Establish a different real section so closing the menu alone cannot
      // impersonate the typed command's actual show-all callback.
      const panorama = box(await control(element => element.name === "PeoplePanorama", "native People Panorama"));
      const panX = panorama.x + panorama.width * 0.82, panY = panorama.y + panorama.height * 0.65;
      await touch("touchStart", [[panX, panY]]);
      for (let step = 1; step <= 8; step++) {
        await touch("touchMove", [[panX - panorama.width * 0.64 * step / 8, panY]]);
      }
      await touch("touchEnd");
      await until(async () => {
        const value = named(await snapshot(), "PeoplePanorama");
        return value?.selectedIndex === 1 && !value.isSwiping;
      }, "native horizontal input selects favorites before the typed command");
      const initial = await closed(), before = box(named(initial, "PhonePanoramaContent"));
      assert(Math.abs(box(named(initial, "PhoneApplicationBar")).height - 25) <= 0.75,
        "Mini begins at its original 30-reference-pixel extent");
      await stroke("AppBarMore", 0, -90);
      const expanded = await opened();
      sameBox(box(named(expanded, "PhonePanoramaContent")), before, "Mini expansion preserves the Panorama viewport");
      const showAll = await control(element => element.name === "PeopleShowAllContacts", "typed native menu command");
      assert.equal(showAll.automationName, "show all contacts");
      await capture("appbar-guide-mini-revealed");
      await clickName("PeopleShowAllContacts");
      const collapsed = await closed(); await isRoute({ App: "People" });
      assert(Math.abs(box(named(collapsed, "PhoneApplicationBar")).height - 25) <= 0.75);
      await until(async () => named(await snapshot(), "PeoplePanorama")?.selectedIndex === 0,
        "the typed native menu callback switches favorites back to all contacts");
      sameBox(box(named(collapsed, "PhonePanoramaContent")), before, "a menu action keeps the retained Panorama");
      await capture("appbar-guide-mini-command-return");

      let [x, y] = centre(await control(element => element.name === "AppBarMore", "Mini command rail"));
      await touch("touchStart", [[x, y]]); await touch("touchMove", [[x, y - 16]]);
      await page.evaluate('phoneApp.openApp("OneNote")'); await isRoute({ App: "OneNote" }); await frame();
      await touch("touchMove", [[x, y - 100]]); await touch("touchEnd");
      await closed(); await noDialog();

      [x, y] = centre(await control(element => element.name === "AppBarAction-new", "replacement page command"));
      await touch("touchStart", [[x, y]]); await touch("touchMove", [[x, y - 16]]);
      await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(fixture))})`);
      await isRoute("Start"); await touch("touchEnd");
      assert(!named(await snapshot(), "AppBarDismiss"), "document replacement cannot inherit pending expansion");
      await load("People");
      [x, y] = centre(await control(element => element.name === "AppBarMore", "restored Mini rail"));
      await touch("touchStart", [[x, y]]); await touch("touchMove", [[x, y - 16]]);
      await page.resize(360, 740); await frame();
      // Complete a sufficient upward stroke after the display transaction;
      // a merely short release would pass even without cancellation.
      await touch("touchMove", [[x, y - 100]]); await touch("touchEnd");
      await closed(); await isRoute({ App: "People" });
      await page.resize(viewport.width, viewport.height); await frame();
      await stroke("AppBarMore", 0, -90); await opened();
      await clickName("HardwareBack"); await closed();
      assert.deepEqual((await state()).contacts, fixture.contacts, "gesture and typed command paths preserve contact data");
    });
  } catch (error) {
    failure = error; await capture("appbar-guide-gesture-failure").catch(() => {}); throw error;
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
      "application-bar gesture fixture restoration failed");
  }
}

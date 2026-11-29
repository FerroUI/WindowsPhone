import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import path from "node:path";

// WP7 guide pp.112–117 supplies Power/Camera button timing. Restricted gallery
// admission is the separately sourced WP8.1 policy. A synthetic browser video
// track exercises the real media adapter, JPEG save and native command path;
// this scenario never requests access to a person's physical camera.
export async function verifyHardwareCamera(ctx) {
  const { page, check, state, snapshot, until, capture, button, centre, control,
    clickName, clickLabel, edit, isRoute, output } = ctx;
  const original = await state(), viewport = await snapshot();
  const touchPoints = await page.evaluate("navigator.maxTouchPoints");
  const fixture = structuredClone(original);
  Object.assign(fixture.settings, { lock_timeout: 0, reduced_motion: true,
    battery_saver: false, live_tiles: false, high_contrast: false, text_scale: 1, dark: true });
  fixture.alarms = []; fixture.events = [];
  fixture.installed = [...new Set([...fixture.installed, "Camera", "Office", "Photos"])];
  const savedKeys = new Set(), draft = "Private Office draft retained through Camera";
  const named = (view, name) => view.elements.find(element => element.name === name);
  const frame = () => page.evaluate("new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(()=>resolve(true))))");
  const send = async (method, parameters) => {
    const result = await page.send(method, parameters);
    assert(!result?.error, `${method}: ${JSON.stringify(result)}`);
  };
  let touching = false, failure;
  const touch = async (type, points = []) => {
    // If dispatch succeeds but its acknowledgement or the rendered-frame wait
    // fails, cleanup must still retire the native contact.
    if (type === "touchStart" || type === "touchMove") touching = true;
    await send("Input.dispatchTouchEvent", { type,
      touchPoints: points.map(([x, y], id) => ({ x, y, id, radiusX: 2, radiusY: 2, force: 1 })) });
    touching = type === "touchStart" || type === "touchMove";
    await frame();
  };
  const restricted = () => control(element => element.name === "RestrictedCamera", "registered restricted Camera overlay");
  const locked = () => control(element => button(element) && element.automationName === "Unlock", "visible lock screen");
  const off = () => control(element => element.name === "PhoneScreenOff", "simulated black screen-off cover");
  const requests = () => page.evaluate("globalThis.__hardwareCameraFixture.requests");
  const preview = () => until(() => page.evaluate(`(() => {
    const surface = document.getElementById('camera-surface'), video = surface?.querySelector('video');
    return !!video && !surface.hidden && video.videoWidth > 0 && !video.paused
      && video.srcObject.getTracks().every(track => track.readyState === 'live');
  })()`), "real video preview from the synthetic local camera track");
  const diagnose = async (name, extra = {}) => {
    const evidence = await page.evaluate(`(() => {
      const fixture = globalThis.__hardwareCameraFixture;
      const surface = document.getElementById('camera-surface'), video = surface?.querySelector('video');
      const box = surface?.getBoundingClientRect(), notice = document.getElementById('host-notice');
      const view = JSON.parse(phoneApp.inspectView());
      const native = view?.elements.filter(element =>
        ['CameraViewport', 'CameraPage', 'RestrictedCamera', 'PhonePage', 'PhoneScreenOff'].includes(element.name));
      return {
        time: performance.now(), route: JSON.parse(phoneApp.currentRoute()),
        requests: fixture?.requests, events: fixture?.events,
        streams: fixture?.streams.map(stream => stream.getTracks().map(track => ({
          id: track.id, readyState: track.readyState, enabled: track.enabled, muted: track.muted,
        }))),
        surface: surface && { hidden: surface.hidden, children: surface.childElementCount,
          x: box.x, y: box.y, width: box.width, height: box.height },
        video: video && { paused: video.paused, readyState: video.readyState,
          width: video.videoWidth, height: video.videoHeight, error: video.error?.message ?? null },
        notice: notice && { hidden: notice.hidden, text: notice.textContent }, native,
      };
    })()`);
    await writeFile(path.join(output, `${name}-camera.json`), JSON.stringify({ ...evidence, ...extra }, null, 2));
  };
  const capturePreview = async name => {
    await preview();
    const image = await capture(name), view = await snapshot(), aperture = named(view, 'CameraViewport');
    assert(aperture?.hit, "the live preview owns an admitted native viewfinder");
    const x = Math.round((aperture.x + aperture.width / 2) * image.width / view.width);
    const y = Math.round((aperture.y + aperture.height / 2) * image.height / view.height);
    // The synthetic source's central patch stays blue through every frame and
    // object-fit:contain. Check the composited screenshot, not just video DOM
    // metadata: a hidden, covered or unpainted preview cannot satisfy this.
    const expected = [27, 161, 226], pixels = [];
    for (let dy = -2; dy <= 2; dy++) for (let dx = -2; dx <= 2; dx++)
      pixels.push({ x: x + dx, y: y + dy, rgb: image.pixel(x + dx, y + dy) });
    await diagnose(name, { previewPixels: { expected, tolerance: 8, pixels } });
    for (const pixel of pixels) assert(pixel.rgb.every((channel, index) => Math.abs(channel - expected[index]) <= 8),
      `${name}: the live synthetic frame must paint the native aperture at ${pixel.x},${pixel.y}: ${pixel.rgb}`);
  };
  const stopped = () => until(() => page.evaluate(
    "globalThis.__hardwareCameraFixture.streams.every(stream=>stream.getTracks().every(track=>track.readyState==='ended'))"),
  "retired camera tracks are stopped");
  const load = async data => {
    await page.evaluate(`phoneApp.importData(${JSON.stringify(JSON.stringify(data))})`);
    await isRoute("Start"); await frame();
  };
  const rememberPhotos = async () => {
    for (const photo of (await state()).photos) {
      if (!original.photos.some(item => item.source === photo.source) && photo.source.startsWith("media:"))
        savedKeys.add(photo.source);
    }
  };
  const restoreUnlocked = async () => {
    await page.evaluate("phoneApp.hostVisibility(true)"); await frame();
    if (named(await snapshot(), "PhoneScreenOff")) {
      await page.evaluate('phoneApp.hardwareKey("power")');
      await until(async () => !named(await snapshot(), "PhoneScreenOff"), "restored simulated screen is awake");
    }
    if (named(await snapshot(), "RestrictedCamera")) {
      await page.evaluate("phoneApp.goBack()");
      await until(async () => !named(await snapshot(), "RestrictedCamera"), "restricted Camera has retired during restoration");
    }
    const view = await snapshot();
    if (view.elements.some(element => button(element) && element.automationName === "Unlock")) {
      await clickLabel("Unlock"); await frame();
    }
    await until(async () => {
      const view = await snapshot();
      return !named(view, "PhoneScreenOff") && !named(view, "RestrictedCamera") &&
        !view.elements.some(element => button(element) && element.automationName === "Unlock");
    }, "fixture restoration leaves an awake, unlocked shell");
  };
  const holdCamera = async () => {
    const point = centre(await control(element => element.name === "HardwareCamera", "physical Camera frame button"));
    await touch("touchStart", [point]);
    await restricted();
    await touch("touchEnd");
    await preview();
  };
  try {
    await page.resize(1280, 936);
    await control(element => element.name === "HardwareCamera", "desktop Camera frame button");
    await send("Emulation.setTouchEmulationEnabled", { enabled: true, maxTouchPoints: 3 });
    await page.evaluate(`(() => {
      const devices = navigator.mediaDevices;
      if (!devices || !HTMLCanvasElement.prototype.captureStream)
        throw new Error('Synthetic camera requires the browser media APIs.');
      const own = Object.getOwnPropertyDescriptor(devices, 'getUserMedia');
      const canvas = document.createElement('canvas'); canvas.width = 320; canvas.height = 192;
      const paint = canvas.getContext('2d'); let phase = 0;
      const draw = () => {
        paint.fillStyle = '#1BA1E2'; paint.fillRect(0, 0, 320, 192);
        paint.fillStyle = '#FFFFFF'; paint.fillRect(24 + (++phase % 16), 24, 100, 144);
        paint.fillStyle = '#0E3850'; paint.fillRect(152, 24, 144, 64);
      };
      draw();
      const value = { devices, own, canvas, streams: [], requests: 0, events: [], timer: setInterval(draw, 80) };
      Object.defineProperty(devices, 'getUserMedia', { configurable: true, value: async constraints => {
        if (constraints.audio !== false) throw new Error('Camera unexpectedly requested microphone input.');
        const request = ++value.requests;
        value.events.push({ kind: 'request', request, time: performance.now(), constraints, stack: new Error().stack });
        const stream = canvas.captureStream(15); value.streams.push(stream);
        for (const track of stream.getTracks()) {
          const stop = track.stop.bind(track);
          track.stop = () => {
            // Never inspect the native tree from this callback: StopCamera can
            // be called inside WASM rendering. The stack and track state are
            // sufficient here; diagnose() samples native state separately.
            value.events.push({ kind: 'stop', request, time: performance.now(),
              readyState: track.readyState, stack: new Error().stack });
            stop();
          };
        }
        return stream;
      } });
      globalThis.__hardwareCameraFixture = value;
    })()`);
    await restoreUnlocked(); await load(fixture);

    await check("Power switches off and wakes locked while Start, short Camera and app launch preserve an unsaved form", async () => {
      await page.evaluate('phoneApp.openApp("Office")'); await isRoute({ App: "Office" });
      await clickLabel("recent"); await clickLabel("new"); await clickLabel("Word document.docx");
      await edit("FormField0", draft);
      for (let cycle = 0; cycle < 2; cycle++) {
        await clickLabel("Power and lock"); await off();
        await page.evaluate('phoneApp.goHome();phoneApp.goBack();phoneApp.openApp("Photos");phoneApp.hardwareKey("camera")');
        await isRoute({ App: "Office" });
        const view = await snapshot();
        assert(!view.elements.some(element => element.hit && element.name?.startsWith("FormField")),
          "screen-off coverage makes the retained draft unreachable");
        assert(named(view, "PhoneScreenOff")?.hit);
        assert(!named(view, "RestrictedCamera"));
        if (cycle === 0) await capture("hardware-power-screen-off", { expectedScreenOff: true });
        await clickLabel("Power and lock"); await locked();
        await clickName("HardwareCamera"); await locked();
        await page.evaluate('phoneApp.goHome();phoneApp.openApp("Photos")');
        await isRoute({ App: "Office" });
        assert.equal(await requests(), 0, "short Camera cannot request a sensor while locked or off");
      }
      await capture("hardware-power-wakes-locked");
    });

    await check("Held Camera admits restricted capture without gallery, recents or another app escaping the lock", async () => {
      const before = await state();
      await clickLabel("Power and lock"); await off();
      await holdCamera(); await isRoute({ App: "Office" });
      assert.equal(await requests(), 1, "one completed hold starts one registered Camera provider");
      assert.equal((await state()).photos.length, before.photos.length, "held launch release does not take a second action");
      let view = await snapshot();
      const roll = named(view, "AppBarAction-camera roll");
      assert(roll && roll.enabled === false, "restricted camera roll command is visibly disabled");
      await page.click(...centre(roll));
      await clickName("HardwareStart"); await clickName("HardwareSearch");
      await page.evaluate('phoneApp.openApp("Photos");phoneApp.launchApp("phone.settings","")');
      await restricted(); await isRoute({ App: "Office" });
      const [x, y] = centre(await control(element => element.name === "HardwareBack", "Back frame navigation"));
      await send("Input.dispatchMouseEvent", { type: "mousePressed", x, y, button: "right", clickCount: 1 });
      await send("Input.dispatchMouseEvent", { type: "mouseReleased", x, y, button: "right", clickCount: 1 });
      await frame(); view = await snapshot();
      assert(!named(view, "AppSwitcherScroll"), "recents cannot expose covered applications during restricted capture");
      await restricted();
      await capturePreview("hardware-restricted-camera-gallery-disabled");
      await clickName("HardwareCamera");
      await until(async () => (await state()).photos.length === before.photos.length + 1, "one hardware shutter saves one local JPEG");
      await rememberPhotos();
      await isRoute({ App: "Office" }); await restricted();
      assert(!named(await snapshot(), "CameraStatus"),
        "restricted Camera never exposes the global status channel of the covered app");
      assert.deepEqual((await state()).documents, before.documents, "capturing does not commit the covered Office form");
      await capture("hardware-restricted-photo-saved");
      await clickName("AppBarMore");
      await control(element => element.name === "AppBarDismiss", "restricted Camera's expanded native commands");
      await clickName("HardwareBack"); await locked(); await stopped();
      await clickLabel("Unlock");
      await control(element => element.name === "FormField0" && element.text === draft, "exact unsaved form restored after explicit unlock");
      assert(!named(await snapshot(), "AppBarDismiss"), "Camera expansion does not leak into the restored app");
      await capture("hardware-unlock-restores-covered-draft");
      await clickLabel("cancel");
      await page.evaluate('phoneApp.openApp("Photos")'); await isRoute({ App: "Photos" });
      assert(!named(await snapshot(), "RestrictedCamera"));
    });

    await check("Canceled and suspended native Camera holds cannot launch later; ordinary Camera presses launch then capture once", async () => {
      await load(fixture);
      await page.evaluate("phoneApp.lockPhone()"); await locked();
      const initialRequests = await requests();
      let [x, y] = centre(await control(element => element.name === "HardwareCamera", "Camera hold cancellation target"));
      await touch("touchStart", [[x, y]]);
      await touch("touchMove", [[x - 30, y]]);
      await touch("touchEnd");
      await touch("touchStart", [[x, y]]); await touch("touchCancel");
      await touch("touchStart", [[x, y]]);
      await page.evaluate("phoneApp.hostVisibility(false)");
      await touch("touchEnd");
      await page.evaluate("new Promise(resolve=>setTimeout(resolve,1150))");
      assert(!named(await snapshot(), "RestrictedCamera"));
      assert.equal(await requests(), initialRequests, "rejected holds have no delayed native provider activation");
      await page.evaluate("phoneApp.hostVisibility(true)"); await locked();
      await clickLabel("Unlock"); await isRoute("Start");
      const before = await state();
      await clickName("HardwareCamera"); await isRoute({ App: "Camera" }); await preview();
      assert.equal(await requests(), initialRequests + 1);
      await clickName("HardwareCamera");
      await until(async () => (await state()).photos.length === before.photos.length + 1, "ordinary hardware Camera is a shutter inside Camera");
      await rememberPhotos(); await capturePreview("hardware-unlocked-camera-shutter");
      await clickName("HardwareBack"); await isRoute("Start"); await stopped();
    });

    await check("Document replacement retires restricted capture and never resumes its sensor on the replacement Start page", async () => {
      await page.evaluate("phoneApp.lockPhone()"); await locked();
      await holdCamera(); const started = await requests();
      await load(fixture); await locked(); await stopped();
      assert(!named(await snapshot(), "RestrictedCamera"));
      await clickLabel("Unlock"); await isRoute("Start"); await frame();
      assert.equal(await requests(), started, "replacement document cannot replay an old Camera activation");
      assert.deepEqual((await state()).documents, fixture.documents);
    });
    await diagnose("hardware-camera-completed");
  } catch (error) {
    failure = error;
    await diagnose("hardware-camera-failure", { failure: String(error) }).catch(() => {});
    try {
      await capture("hardware-camera-failure", {
        expectedScreenOff: !!named(await snapshot(), "PhoneScreenOff"),
      });
    } catch { /* Preserve the scenario failure if diagnostic capture also fails. */ }
    throw error;
  } finally {
    const cleanup = [], restore = async action => { try { await action(); } catch (error) { cleanup.push(error); } };
    if (touching) await restore(() => touch("touchCancel"));
    // Retire pending holds and restricted sensor ownership before replacing
    // either the media adapter or document. Keep these repairs independent so a
    // failed assertion or one cleanup error cannot strand later modules locked.
    await restore(() => page.evaluate("phoneApp.cancelInput();phoneApp.hostVisibility(false)"));
    await restore(rememberPhotos);
    await restore(() => page.evaluate(`(async () => {
      const fixture = globalThis.__hardwareCameraFixture;
      if (fixture) {
        clearInterval(fixture.timer); fixture.streams.forEach(stream => stream.getTracks().forEach(track => track.stop()));
        if (fixture.own) Object.defineProperty(fixture.devices, 'getUserMedia', fixture.own);
        else delete fixture.devices.getUserMedia;
        delete globalThis.__hardwareCameraFixture;
      }
      const media = await import('./media.js'); media.stopCamera();
      for (const key of ${JSON.stringify([...savedKeys])}) await media.removeMedia(key);
    })()`));
    await restore(() => page.resize(viewport.width, viewport.height));
    await restore(() => send("Emulation.setTouchEmulationEnabled", { enabled: touchPoints > 0,
      ...(touchPoints > 0 ? { maxTouchPoints: touchPoints } : {}) }));
    await restore(() => load(original));
    await restore(restoreUnlocked);
    await restore(() => isRoute("Start"));
    if (cleanup.length) throw new AggregateError(failure ? [failure, ...cleanup] : cleanup,
      "hardware Camera fixture restoration failed");
  }
}

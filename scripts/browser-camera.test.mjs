import assert from "node:assert/strict";
import test from "node:test";

// Exercise the real browser adapter across each asynchronous capture boundary.
// Synthetic tracks/canvas/IndexedDB isolate lifetime behavior from a webcam or
// user permission, while the production module owns every generation check.
test("retired camera work cannot publish or retain a photo across capture, save, hide or close", async () => {
  class Player extends EventTarget {
    src = ""; paused = true; videoWidth = 640; videoHeight = 480;
    async play() { this.paused = false; }
    pause() { this.paused = true; }
    removeAttribute(name) { if (name === "src") this.src = ""; }
    load() {}
  }
  const originals = new Map(["Audio", "navigator", "indexedDB", "document"]
    .map(key => [key, Object.getOwnPropertyDescriptor(globalThis, key)]));
  const assign = (key, value) => Object.defineProperty(globalThis, key, { value, configurable: true, writable: true });
  const turn = () => new Promise(resolve => setImmediate(resolve));
  const deferred = () => {
    let resolve;
    const promise = new Promise(done => { resolve = done; });
    return { promise, resolve };
  };
  const tracks = [], blobs = [], writes = [], assets = new Map(), imports = [], notices = [];
  let permission, holdWrite = false;
  const surface = {
    children: [],
    replaceChildren(...children) { this.children = children; },
    querySelector() { return this.children[0]; },
  };
  const connection = {
    transaction() {
      const pending = [], transaction = {
        objectStore: () => ({
          put: value => pending.push(() => assets.set(value.key, value)),
          delete: key => pending.push(() => assets.delete(key)),
        }),
      };
      queueMicrotask(() => {
        const complete = () => { pending.forEach(action => action()); transaction.oncomplete?.(); };
        if (holdWrite) { holdWrite = false; writes.push(complete); } else complete();
      });
      return transaction;
    },
  };
  assign("Audio", Player);
  assign("navigator", { mediaDevices: { async getUserMedia() {
    if (permission) { const pending = permission; permission = undefined; return pending.promise; }
    const track = { stopped: 0, stop() { this.stopped++; } }; tracks.push(track);
    return { getTracks: () => [track] };
  } } });
  assign("document", {
    getElementById: () => surface,
    createElement: kind => kind === "canvas" ? {
      getContext: () => ({ drawImage() {} }),
      toBlob: callback => blobs.push(callback),
    } : new Player(),
  });
  assign("indexedDB", { open() {
    const request = {};
    queueMicrotask(() => { request.result = connection; request.onsuccess(); });
    return request;
  } });
  let media;
  try {
    media = await import("../crates/phone-browser/wwwroot/media.js");
    const runtime = {
      photoImported: (name, key) => imports.push({ name, key }),
      mediaChanged() {}, clearImages() {},
      hostState: () => JSON.stringify({ settings: { volume: 15, media_muted: false } }),
      exportData: () => JSON.stringify({ tracks: [] }),
    };
    media.attachMedia(runtime, message => notices.push(message));

    permission = deferred(); const latePermission = permission;
    const pendingOpen = media.startCamera(surface);
    media.stopCamera();
    const retiredTrack = { stopped: 0, stop() { this.stopped++; } };
    latePermission.resolve({ getTracks: () => [retiredTrack] }); await pendingOpen;
    assert.equal(retiredTrack.stopped, 1, "late permission result releases its native track");
    assert.equal(surface.children.length, 0, "a retired permission request cannot restore the preview");

    await media.startCamera(surface);
    let pending = media.capturePhoto(surface);
    assert.equal(blobs.length, 1);
    await assert.rejects(media.capturePhoto(surface), /still being captured or saved/);
    media.stopCamera(); blobs.shift()(new Blob(["retired"], { type: "image/jpeg" })); await pending;
    assert.equal(imports.length, 0, "late toBlob completion cannot enter the document");
    assert.equal(assets.size, 0);

    await media.startCamera(surface);
    pending = media.capturePhoto(surface);
    const bytes = deferred();
    blobs.shift()({ type: "image/jpeg", arrayBuffer: () => bytes.promise }); await turn();
    media.stopCamera(); bytes.resolve(new Uint8Array([1, 2, 3]).buffer); await pending;
    assert.equal(assets.size, 0, "retired byte conversion never starts a persistent write");
    assert.equal(imports.length, 0);

    await media.startCamera(surface);
    holdWrite = true; pending = media.capturePhoto(surface);
    blobs.shift()(new Blob(["retired during save"], { type: "image/jpeg" })); await turn();
    assert.equal(writes.length, 1, "the IndexedDB commit is still pending");
    media.stopCamera(); writes.shift()(); await pending;
    assert.equal(imports.length, 0, "late commit cannot attach a photo to another route or document");
    assert.equal(assets.size, 0, "a committed but retired capture removes its orphaned binary");

    await media.startCamera(surface);
    const old = media.capturePhoto(surface), finishOld = blobs.shift();
    media.stopCamera(); await media.startCamera(surface);
    const current = media.capturePhoto(surface), finishCurrent = blobs.shift();
    finishOld(new Blob(["old generation"])); await old;
    await assert.rejects(media.capturePhoto(surface), /still being captured or saved/,
      "old completion must not clear the new camera's in-flight shutter");
    finishCurrent(new Blob(["current frame"], { type: "image/jpeg" })); await current;
    assert.equal(imports.length, 1, "one admitted shutter publishes exactly one photo");
    assert.equal(assets.size, 1);
    assert.equal(assets.get(imports[0].key).kind, "image");
    assert.equal(notices.filter(message => message === "Photo saved to camera roll.").length, 1);

    pending = media.capturePhoto(surface);
    const finishClosing = blobs.shift();
    media.disposeMedia(); finishClosing(new Blob(["after close"])); await pending;
    assert.equal(imports.length, 1, "closed host callbacks cannot publish a late photo");
    assert.equal(assets.size, 1);
    assert(tracks.every(track => track.stopped === 1), "every acquired camera stream is stopped exactly once");
  } finally {
    media?.disposeMedia();
    for (const [key, descriptor] of originals) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor); else delete globalThis[key];
    }
  }
});

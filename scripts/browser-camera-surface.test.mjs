import assert from 'node:assert/strict';
import { getEventListeners } from 'node:events';
import test from 'node:test';
import { waitForCameraSurface } from '../crates/phone-browser/wwwroot/camera-surface.js';

// Only native inspection snapshots and the browser's frame scheduler are
// substituted. AbortController is real; Node's clock controls timeout cleanup.
function frames() {
  let next = 0;
  const pending = new Map(), cancelled = [];
  return {
    requestFrame(callback) { const id = next++; pending.set(id, callback); return id; },
    cancelFrame(id) { cancelled.push(id); pending.delete(id); },
    tick() {
      const batch = [...pending.values()]; pending.clear();
      for (const callback of batch) callback(16);
    },
    peek() { return [...pending.values()][0]; },
    get pending() { return pending.size; },
    cancelled,
  };
}
const rectangle = (name, changes = {}) => ({ name, x: 0, y: 26, width: 320, height: 600,
  hit: true, enabled: true, hitTestVisible: true, opacity: 1, projection: null, ...changes });
const camera = changes => rectangle('CameraViewport', changes);
const page = changes => rectangle('PhonePage', changes);
const view = (...elements) => ({ elements });
const ready = () => view(page(), camera());
const listeners = signal => getEventListeners(signal, 'abort').length;

test('camera readiness always defers inspection to RAF and releases completed work', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const cleared = t.mock.method(globalThis, 'clearTimeout');
  const animation = frames(), controller = new AbortController();
  let reads = 0;
  const pending = waitForCameraSurface({ ...animation, signal: controller.signal,
    readView() { reads++; return ready(); } });
  assert.equal(reads, 0, 'starting during a native render cannot inspect inline');
  await Promise.resolve();
  assert.equal(reads, 0, 'a microtask is not a replacement for the first RAF');
  assert.equal(animation.pending, 1);
  assert.equal(listeners(controller.signal), 1);
  animation.tick();
  assert.equal(await pending, undefined);
  assert.equal(reads, 1);
  assert.equal(animation.pending, 0);
  assert.equal(listeners(controller.signal), 0);
  assert.equal(cleared.mock.callCount(), 1, 'the timeout is cleared on readiness');
  t.mock.timers.tick(5000); controller.abort(); animation.tick();
  assert.equal(reads, 1, 'completed readiness has no later inspection');
});

test('missing, unarranged, covered and moving native camera surfaces remain pending', async () => {
  const animation = frames();
  const waiting = [
    ['missing snapshot', undefined], ['missing elements', {}], ['empty tree', view()],
    ['missing viewport', view(page())], ['missing page', view(camera())],
    ['zero width', view(page(), camera({ width: 0 }))],
    ['negative height', view(page(), camera({ height: -1 }))],
    ['nonfinite width', view(page(), camera({ width: Infinity }))],
    ['nonfinite position', view(page(), camera({ x: NaN }))],
    ['covered viewport', view(page(), camera({ hit: false }))],
    ['disabled viewport', view(page(), camera({ enabled: false }))],
    ['noninteractive viewport', view(page(), camera({ hitTestVisible: false }))],
    ['transparent viewport', view(page(), camera({ opacity: 0 }))],
    ['nonfinite opacity', view(page(), camera({ opacity: Infinity }))],
    ['covered page', view(page({ hit: false }), camera())],
    ['disabled page', view(page({ enabled: false }), camera())],
    ['fading page', view(page({ opacity: 0.9 }), camera())],
    ['moving page', view(page({ projection: { kind: 'slide', translateX: 20 } }), camera())],
    ['unobserved projection', view(page({ projection: undefined }), camera())],
  ];
  let current, settled = false;
  const pending = waitForCameraSurface({ ...animation, readView: () => current });
  pending.then(() => { settled = true; });
  for (const [name, snapshot] of waiting) {
    current = snapshot; animation.tick(); await Promise.resolve();
    assert.equal(settled, false, name);
    assert.equal(animation.pending, 1, `${name}: one next-frame inspection`);
  }
  current = ready(); animation.tick(); await pending;
  assert.equal(animation.pending, 0);
});

test('only an admitted restricted overlay can ignore its covered retained PhonePage', async () => {
  const animation = frames();
  const coveredPage = page({ hit: false, enabled: false, hitTestVisible: false,
    opacity: 0, projection: { kind: 'turnstile', angleY: 90 } });
  let overlay = rectangle('RestrictedCamera', { hit: false });
  const pending = waitForCameraSurface({ ...animation,
    readView: () => view(coveredPage, camera(), overlay) });
  animation.tick();
  assert.equal(animation.pending, 1, 'merely naming an overlay does not admit it');
  overlay = rectangle('RestrictedCamera', { width: 0 }); animation.tick();
  assert.equal(animation.pending, 1, 'an unarranged overlay cannot admit capture');
  overlay = rectangle('RestrictedCamera'); animation.tick(); await pending;
  assert.equal(animation.pending, 0);
});

test('an already aborted request preserves its reason without scheduling or inspection', async () => {
  for (const reason of [new Error('retired host request'), null]) {
    const animation = frames(), controller = new AbortController();
    controller.abort(reason);
    await assert.rejects(waitForCameraSurface({ ...animation, signal: controller.signal,
      readView() { assert.fail('aborted requests cannot inspect native state'); } }), error => error === reason);
    assert.equal(animation.pending, 0);
    assert.equal(listeners(controller.signal), 0);
  }
});

test('aborting a pending wait cancels RAF, timeout and listener, including late callbacks', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const cleared = t.mock.method(globalThis, 'clearTimeout');
  const animation = frames(), controller = new AbortController();
  let reads = 0;
  const pending = waitForCameraSurface({ ...animation, signal: controller.signal,
    readView() { reads++; return view(); } });
  animation.tick();
  const late = animation.peek();
  controller.abort();
  await assert.rejects(pending, error => error === controller.signal.reason && error.name === 'AbortError');
  assert.equal(animation.pending, 0);
  assert.deepEqual(animation.cancelled, [1]);
  assert.equal(cleared.mock.callCount(), 1);
  assert.equal(listeners(controller.signal), 0);
  late(); t.mock.timers.tick(5000);
  assert.equal(reads, 1, 'a retired frame callback cannot read native state');
});

test('aborting from the native inspection wins over the returned ready snapshot', async () => {
  const animation = frames(), controller = new AbortController();
  const reason = new Error('document replaced during inspection');
  const pending = waitForCameraSurface({ ...animation, signal: controller.signal,
    readView() { controller.abort(reason); return ready(); } });
  animation.tick();
  await assert.rejects(pending, error => error === reason);
  assert.equal(animation.pending, 0);
  assert.equal(listeners(controller.signal), 0);
});

test('default and explicit timeouts fail with the user-facing message and release queued work', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  for (const timeoutMs of [undefined, 25]) {
    const animation = frames(), controller = new AbortController();
    const pending = waitForCameraSurface({ ...animation, signal: controller.signal, timeoutMs,
      readView() { assert.fail('a timed-out frame cannot inspect'); } });
    const rejected = assert.rejects(pending, { message: 'The camera viewfinder is unavailable.' });
    t.mock.timers.tick((timeoutMs ?? 5000) - 1);
    assert.equal(animation.pending, 1, 'the bounded wait has not expired early');
    t.mock.timers.tick(1); await rejected;
    assert.equal(animation.pending, 0);
    assert.deepEqual(animation.cancelled, [0], 'RAF handle zero is a cancellable handle');
    assert.equal(listeners(controller.signal), 0);
  }
});

test('native inspection failures are preserved and retire the wait', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const cleared = t.mock.method(globalThis, 'clearTimeout');
  const animation = frames(), controller = new AbortController();
  const failure = new TypeError('native inspection failed');
  const pending = waitForCameraSurface({ ...animation, signal: controller.signal,
    readView() { throw failure; } });
  animation.tick();
  await assert.rejects(pending, error => error === failure);
  assert.equal(animation.pending, 0);
  assert.equal(listeners(controller.signal), 0);
  assert.equal(cleared.mock.callCount(), 1);
});

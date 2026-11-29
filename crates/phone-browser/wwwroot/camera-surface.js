const unavailable = () => new Error('The camera viewfinder is unavailable.');

function admitted(element) {
  return !!element && element.hit === true && element.enabled !== false &&
    element.hitTestVisible !== false &&
    ['x', 'y', 'width', 'height', 'opacity'].every(key => Number.isFinite(element[key])) &&
    element.width > 0 && element.height > 0 && element.opacity > 0;
}

function ready(view) {
  const elements = view?.elements;
  if (!Array.isArray(elements) || !elements.some(element =>
    element?.name === 'CameraViewport' && admitted(element))) return false;
  // The restricted camera is a foreground overlay; its retained PhonePage is
  // deliberately covered and must not determine the overlay's admission.
  return elements.some(element => element?.name === 'RestrictedCamera' && admitted(element)) ||
    elements.some(element => element?.name === 'PhonePage' && admitted(element) &&
      element.opacity === 1 && element.projection === null);
}

// readView returns the parsed native inspection snapshot. Even a ready view is
// first inspected on an animation frame: this can be called from a host request
// raised while the shell is rendering, when synchronous WASM re-entry is unsafe.
export function waitForCameraSurface({ readView, signal,
  requestFrame = callback => globalThis.requestAnimationFrame(callback),
  cancelFrame = handle => globalThis.cancelAnimationFrame(handle), timeoutMs = 5000 }) {
  return new Promise((resolve, reject) => {
    const abortReason = () => signal?.reason !== undefined ? signal.reason :
      new DOMException('The camera request was cancelled.', 'AbortError');
    if (signal?.aborted) { reject(abortReason()); return; }

    let frame = null, timer, complete = false;
    const finish = (success, error) => {
      if (complete) return;
      complete = true;
      if (frame !== null) { cancelFrame(frame); frame = null; }
      clearTimeout(timer);
      signal?.removeEventListener('abort', aborted);
      if (success) resolve(); else reject(error);
    };
    const aborted = () => finish(false, abortReason());
    const inspect = () => {
      frame = null;
      if (complete) return;
      try {
        const view = readView();
        // Reading may itself retire this host request. A late ready snapshot
        // must not win over the AbortSignal that already ended the wait.
        if (complete) return;
        if (ready(view)) finish(true);
        else frame = requestFrame(inspect);
      } catch (error) { finish(false, error); }
    };
    signal?.addEventListener('abort', aborted, { once: true });
    timer = setTimeout(() => finish(false, unavailable()), timeoutMs);
    try { frame = requestFrame(inspect); }
    catch (error) { finish(false, error); }
  });
}

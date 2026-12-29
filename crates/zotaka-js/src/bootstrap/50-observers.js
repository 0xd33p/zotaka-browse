  let frameCallbacks = new Map();
  let frameSequence = 1;

  globalThis.requestAnimationFrame = function requestAnimationFrame(callback) {
    if (typeof callback !== "function") {
      throw new TypeError("requestAnimationFrame requires a function");
    }
    const id = frameSequence++;
    frameCallbacks.set(id, callback);
    return id;
  };

  globalThis.cancelAnimationFrame = function cancelAnimationFrame(id) {
    frameCallbacks.delete(Number(id));
  };

  function reportCallbackError(error) {
    native.report_callback_error(formatArg(error));
  }

  function observerBox(rect) {
    return { inlineSize: rect.width, blockSize: rect.height };
  }

  const resizeObservers = new Set();

  class ResizeObserver {
    constructor(callback) {
      if (typeof callback !== "function") {
        throw new TypeError("ResizeObserver callback must be a function");
      }
      this.__callback = callback;
      this.__targets = new Map();
    }
    observe(target) {
      if (!(target instanceof Element)) {
        throw new TypeError("ResizeObserver.observe requires an Element");
      }
      if (!this.__targets.has(target)) {
        this.__targets.set(target, { delivered: false, width: 0, height: 0 });
      }
      resizeObservers.add(this);
    }
    unobserve(target) {
      this.__targets.delete(target);
      if (this.__targets.size === 0) resizeObservers.delete(this);
    }
    disconnect() {
      this.__targets.clear();
      resizeObservers.delete(this);
    }
  }

  globalThis.ResizeObserver = ResizeObserver;

  function collectResizeBatches() {
    const batches = [];
    for (const observer of Array.from(resizeObservers)) {
      const entries = [];
      for (const targetState of Array.from(observer.__targets.entries())) {
        const target = targetState[0];
        const state = targetState[1];
        const rect = target.getBoundingClientRect();
        if (state.delivered && state.width === rect.width && state.height === rect.height) {
          continue;
        }
        state.delivered = true;
        state.width = rect.width;
        state.height = rect.height;
        const contentRect = rectOf(rect.x, rect.y, rect.width, rect.height);
        const box = observerBox(contentRect);
        entries.push({
          target,
          contentRect,
          borderBoxSize: [box],
          contentBoxSize: [box],
          devicePixelContentBoxSize: [box],
        });
      }
      if (entries.length > 0) batches.push({ observer, entries });
    }
    return batches;
  }

  function flushResizeObservers() {
    const batches = collectResizeBatches();
    for (const batch of batches) {
      try {
        batch.observer.__callback.call(batch.observer, batch.entries, batch.observer);
      } catch (error) {
        reportCallbackError(error);
      }
    }
    return batches.length > 0;
  }

  const intersectionObservers = new Set();

  function viewportRect() {
    const size = native.viewport_size();
    return rectOf(0, 0, size[0], size[1]);
  }

  function intersectionGeometry(rect) {
    const root = viewportRect();
    const left = Math.max(rect.left, root.left);
    const top = Math.max(rect.top, root.top);
    const right = Math.min(rect.right, root.right);
    const bottom = Math.min(rect.bottom, root.bottom);
    const width = Math.max(0, right - left);
    const height = Math.max(0, bottom - top);
    const area = rect.width * rect.height;
    const ratio = area > 0 ? (width * height) / area : 0;
    return {
      boundingClientRect: rect,
      intersectionRect: rectOf(left, top, width, height),
      rootBounds: root,
      intersectionRatio: Math.round(ratio * 10000) / 10000,
      isIntersecting: width > 0 && height > 0,
    };
  }

  function normalizeThresholds(threshold) {
    if (threshold === undefined) return [0];
    const values = Array.isArray(threshold) ? threshold : [threshold];
    const numbers = values.map(Number).filter(function (value) {
      return Number.isFinite(value);
    });
    return numbers.length === 0 ? [0] : numbers;
  }

  class IntersectionObserver {
    constructor(callback, options) {
      if (typeof callback !== "function") {
        throw new TypeError("IntersectionObserver callback must be a function");
      }
      this.__callback = callback;
      this.__targets = new Map();
      const settings = options || {};
      this.root = settings.root === undefined ? null : settings.root;
      this.rootMargin = settings.rootMargin === undefined ? "0px" : String(settings.rootMargin);
      this.thresholds = normalizeThresholds(settings.threshold);
    }
    observe(target) {
      if (!(target instanceof Element)) {
        throw new TypeError("IntersectionObserver.observe requires an Element");
      }
      if (!this.__targets.has(target)) {
        this.__targets.set(target, { delivered: false, isIntersecting: false, ratio: 0 });
      }
      intersectionObservers.add(this);
    }
    unobserve(target) {
      this.__targets.delete(target);
      if (this.__targets.size === 0) intersectionObservers.delete(this);
    }
    disconnect() {
      this.__targets.clear();
      intersectionObservers.delete(this);
    }
    takeRecords() {
      return [];
    }
  }

  globalThis.IntersectionObserver = IntersectionObserver;

  function collectIntersectionBatches() {
    const batches = [];
    for (const observer of Array.from(intersectionObservers)) {
      const entries = [];
      for (const targetState of Array.from(observer.__targets.entries())) {
        const target = targetState[0];
        const state = targetState[1];
        const rect = target.getBoundingClientRect();
        const geometry = intersectionGeometry(rect);
        if (
          state.delivered &&
          state.isIntersecting === geometry.isIntersecting &&
          Math.abs(state.ratio - geometry.intersectionRatio) < 0.0001
        ) {
          continue;
        }
        state.delivered = true;
        state.isIntersecting = geometry.isIntersecting;
        state.ratio = geometry.intersectionRatio;
        entries.push({
          target,
          boundingClientRect: geometry.boundingClientRect,
          intersectionRect: geometry.intersectionRect,
          rootBounds: geometry.rootBounds,
          intersectionRatio: geometry.intersectionRatio,
          isIntersecting: geometry.isIntersecting,
          time: Date.now(),
        });
      }
      if (entries.length > 0) batches.push({ observer, entries });
    }
    return batches;
  }

  function flushIntersectionObservers() {
    const batches = collectIntersectionBatches();
    for (const batch of batches) {
      try {
        batch.observer.__callback.call(batch.observer, batch.entries, batch.observer);
      } catch (error) {
        reportCallbackError(error);
      }
    }
    return batches.length > 0;
  }

  defineRuntime("__zotakaFlushLifecycle", function __zotakaFlushLifecycle(timestamp) {
    let progress = false;
    if (frameCallbacks.size > 0) {
      const pending = frameCallbacks;
      frameCallbacks = new Map();
      progress = true;
      for (const entry of pending) {
        try {
          entry[1](timestamp);
        } catch (error) {
          reportCallbackError(error);
        }
      }
    }
    if (flushResizeObservers()) progress = true;
    if (flushIntersectionObservers()) progress = true;
    return progress ? 1 : 0;
  });

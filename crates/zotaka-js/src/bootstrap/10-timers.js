  const timers = new Map();
  let timerSeq = 1;

  function addTimer(callback, delay, args, repeating) {
    let handler = callback;
    if (typeof handler === "string") {
      const code = handler;
      handler = function () {
        (0, eval)(code);
      };
    }
    if (typeof handler !== "function") {
      throw new TypeError("timer callback must be a function");
    }
    const requested = Number(delay);
    const wait = Number.isFinite(requested) && requested > 0 ? requested : 0;
    const id = timerSeq++;
    timers.set(id, {
      id,
      callback: handler,
      args,
      due: Date.now() + wait,
      interval: repeating ? Math.max(1, wait) : 0,
    });
    return id;
  }

  function clearTimer(id) {
    timers.delete(Number(id));
  }

  globalThis.setTimeout = function setTimeout(callback, delay) {
    return addTimer(callback, delay, Array.prototype.slice.call(arguments, 2), false);
  };
  globalThis.setInterval = function setInterval(callback, delay) {
    return addTimer(callback, delay, Array.prototype.slice.call(arguments, 2), true);
  };
  globalThis.clearTimeout = clearTimer;
  globalThis.clearInterval = clearTimer;
  globalThis.queueMicrotask = function queueMicrotask(callback) {
    if (typeof callback !== "function") {
      throw new TypeError("queueMicrotask requires a function");
    }
    Promise.resolve().then(function () {
      callback();
    });
  };
  defineRuntime("__zotakaNextTimerDue", function __zotakaNextTimerDue() {
    let earliest = -1;
    timers.forEach(function (timer) {
      if (earliest < 0 || timer.due < earliest) earliest = timer.due;
    });
    return earliest;
  });
  defineRuntime("__zotakaFireTimer", function __zotakaFireTimer(now) {
    let chosen = null;
    timers.forEach(function (timer) {
      if (timer.due > now) return;
      if (chosen === null || timer.due < chosen.due || (timer.due === chosen.due && timer.id < chosen.id)) {
        chosen = timer;
      }
    });
    if (chosen === null) return false;
    if (chosen.interval > 0) {
      chosen.due = now + chosen.interval;
    } else {
      timers.delete(chosen.id);
    }
    chosen.callback.apply(undefined, chosen.args);
    return true;
  });

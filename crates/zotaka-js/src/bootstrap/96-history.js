  const windowListenerMap = new Map();

  globalThis.addEventListener = function addEventListener(type, listener) {
    if (listener === null || listener === undefined) return;
    const key = String(type);
    let list = windowListenerMap.get(key);
    if (list === undefined) {
      list = [];
      windowListenerMap.set(key, list);
    }
    if (!list.includes(listener)) list.push(listener);
  };

  globalThis.removeEventListener = function removeEventListener(type, listener) {
    const list = windowListenerMap.get(String(type));
    if (list === undefined) return;
    const index = list.indexOf(listener);
    if (index >= 0) list.splice(index, 1);
  };

  function dispatchWindowEvent(event) {
    const list = windowListenerMap.get(event.type);
    if (list !== undefined) {
      for (const listener of list.slice()) {
        try {
          if (typeof listener === "function") listener.call(globalThis, event);
          else if (listener && typeof listener.handleEvent === "function") {
            listener.handleEvent(event);
          }
        } catch (error) {
          native.report_callback_error(formatArg(error));
        }
      }
    }
    const handler = globalThis["on" + event.type];
    if (typeof handler === "function") {
      try {
        handler.call(globalThis, event);
      } catch (error) {
        native.report_callback_error(formatArg(error));
      }
    }
  }

  function popStateEvent(state) {
    return {
      type: "popstate",
      state,
      target: globalThis,
      currentTarget: globalThis,
      preventDefault() {},
      stopPropagation() {},
    };
  }

  globalThis.onpopstate = null;

  function cloneHistoryState(value) {
    if (value === undefined) return "null";
    const seen = new Set();
    const check = function (item) {
      if (item === null) return;
      const kind = typeof item;
      if (kind === "function" || kind === "symbol" || kind === "bigint") {
        throw new DOMException("could not be cloned", "DataCloneError");
      }
      if (kind !== "object") return;
      if (seen.has(item)) {
        throw new DOMException("could not be cloned", "DataCloneError");
      }
      seen.add(item);
      if (Array.isArray(item)) {
        for (const entry of item) check(entry);
      } else {
        for (const key of Object.keys(item)) check(item[key]);
      }
    };
    check(value);
    try {
      const encoded = JSON.stringify(value);
      return encoded === undefined ? "null" : encoded;
    } catch (error) {
      throw new DOMException(
        error && error.message ? String(error.message) : String(error),
        "DataCloneError",
      );
    }
  }

  class History {
    get state() {
      const encoded = native.history_state();
      if (encoded === null || encoded === undefined) return null;
      try {
        return JSON.parse(String(encoded));
      } catch (error) {
        return null;
      }
    }
    get length() {
      return Number(native.history_length());
    }
    pushState(state, unused, url) {
      const encoded = cloneHistoryState(state);
      try {
        native.history_push(encoded, url === undefined ? null : String(url));
      } catch (error) {
        throw new DOMException(
          String(error && error.message ? error.message : error),
          (error && error.name) || "Error",
        );
      }
    }
    replaceState(state, unused, url) {
      const encoded = cloneHistoryState(state);
      try {
        native.history_replace(encoded, url === undefined ? null : String(url));
      } catch (error) {
        throw new DOMException(
          String(error && error.message ? error.message : error),
          (error && error.name) || "Error",
        );
      }
    }
    back() {
      this.go(-1);
    }
    forward() {
      this.go(1);
    }
    go(delta) {
      const steps = Number(delta);
      if (!Number.isFinite(steps)) return;
      if (steps === 0) {
        native.location_reload();
        return;
      }
      const result = native.history_go(Math.trunc(steps));
      if (result && result.moved) {
        let state = null;
        try {
          state = JSON.parse(String(result.state));
        } catch (error) {
          state = null;
        }
        dispatchWindowEvent(popStateEvent(state));
      }
    }
  }

  globalThis.History = History;
  globalThis.history = new History();

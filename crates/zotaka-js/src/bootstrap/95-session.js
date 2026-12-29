  function createStorage(kind) {
    const methods = {
      getItem(key) {
        const value = native.storage_get(kind, String(key));
        return value === null || value === undefined ? null : String(value);
      },
      setItem(key, value) {
        try {
          native.storage_set(kind, String(key), String(value));
        } catch (error) {
          throw new DOMException(
            String(error && error.message ? error.message : error),
            (error && error.name) || "QuotaExceededError",
          );
        }
      },
      removeItem(key) {
        native.storage_remove(kind, String(key));
      },
      clear() {
        native.storage_clear(kind);
      },
      key(index) {
        const entries = native.storage_entries(kind);
        const position = Number(index);
        if (!Number.isInteger(position) || position < 0 || position >= entries.length) {
          return null;
        }
        return entries[position][0];
      },
      get length() {
        return native.storage_entries(kind).length;
      },
    };
    const target = Object.create(null);
    return new Proxy(target, {
      get(_target, property) {
        if (typeof property !== "string") return undefined;
        if (property in methods) return methods[property];
        const value = methods.getItem(property);
        return value === null ? undefined : value;
      },
      set(_target, property, value) {
        if (typeof property !== "string") return false;
        methods.setItem(property, String(value));
        return true;
      },
      deleteProperty(_target, property) {
        if (typeof property === "string") methods.removeItem(property);
        return true;
      },
      has(_target, property) {
        if (typeof property !== "string") return false;
        return property in methods || methods.getItem(property) !== null;
      },
      ownKeys() {
        return native.storage_entries(kind).map((entry) => entry[0]);
      },
      getOwnPropertyDescriptor(_target, property) {
        if (typeof property !== "string" || property in methods) return undefined;
        const value = methods.getItem(property);
        if (value === null) return undefined;
        return { value, writable: true, enumerable: true, configurable: true };
      },
    });
  }

  globalThis.localStorage = createStorage(0);
  globalThis.sessionStorage = createStorage(1);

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

  const locationObject = {};
  for (const field of [
    "href",
    "origin",
    "protocol",
    "host",
    "hostname",
    "port",
    "pathname",
    "search",
    "hash",
  ]) {
    Object.defineProperty(locationObject, field, {
      get() {
        return native.location_info()[field];
      },
      enumerable: true,
    });
  }
  Object.defineProperty(locationObject, "reload", {
    value: function reload() {
      native.location_reload();
    },
    enumerable: true,
  });
  Object.defineProperty(locationObject, "toString", {
    value: function toString() {
      return native.location_info().href;
    },
    enumerable: false,
  });
  globalThis.location = locationObject;

  Object.defineProperty(Document.prototype, "cookie", {
    get() {
      return native.cookie_get();
    },
    set(value) {
      native.cookie_set(String(value));
    },
    configurable: true,
    enumerable: true,
  });

  Object.defineProperty(Document.prototype, "URL", {
    get() {
      return native.location_info().href;
    },
    configurable: true,
    enumerable: true,
  });

  Object.defineProperty(Document.prototype, "location", {
    get() {
      return locationObject;
    },
    configurable: true,
    enumerable: true,
  });

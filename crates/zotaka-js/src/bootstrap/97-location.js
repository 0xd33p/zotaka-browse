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

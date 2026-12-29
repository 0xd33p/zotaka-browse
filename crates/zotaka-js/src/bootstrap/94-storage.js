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

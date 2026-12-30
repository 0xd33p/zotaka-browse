  function encodeFormComponent(text) {
    return encodeURIComponent(String(text))
      .replace(/[!'()~]/g, (character) => {
        return "%" + character.charCodeAt(0).toString(16).toUpperCase();
      })
      .replace(/%20/g, "+");
  }

  function decodeQueryComponent(text) {
    try {
      return decodeURIComponent(String(text).replace(/\+/g, " "));
    } catch (error) {
      return String(text);
    }
  }

  class URLSearchParams {
    constructor(init) {
      this.__entries = [];
      if (init === undefined || init === null) return;
      if (init instanceof URLSearchParams) {
        for (const [name, value] of init.__entries) this.__entries.push([name, value]);
        return;
      }
      if (typeof init === "string") {
        const text = init.startsWith("?") ? init.slice(1) : init;
        for (const pair of text.split("&")) {
          if (pair === "") continue;
          const index = pair.indexOf("=");
          const name = index < 0 ? pair : pair.slice(0, index);
          const value = index < 0 ? "" : pair.slice(index + 1);
          this.__entries.push([decodeQueryComponent(name), decodeQueryComponent(value)]);
        }
        return;
      }
      if (Array.isArray(init)) {
        for (const pair of init) {
          if (Array.isArray(pair) && pair.length >= 2) {
            this.__entries.push([String(pair[0]), String(pair[1])]);
          }
        }
        return;
      }
      if (typeof init === "object") {
        for (const name of Object.keys(init)) {
          this.__entries.push([String(name), String(init[name])]);
        }
      }
    }
    append(name, value) {
      this.__entries.push([String(name), String(value)]);
    }
    delete(name) {
      const key = String(name);
      this.__entries = this.__entries.filter((entry) => entry[0] !== key);
    }
    get(name) {
      const key = String(name);
      const found = this.__entries.find((entry) => entry[0] === key);
      return found === undefined ? null : found[1];
    }
    getAll(name) {
      const key = String(name);
      return this.__entries.filter((entry) => entry[0] === key).map((entry) => entry[1]);
    }
    has(name) {
      const key = String(name);
      return this.__entries.some((entry) => entry[0] === key);
    }
    set(name, value) {
      const key = String(name);
      const text = String(value);
      const index = this.__entries.findIndex((entry) => entry[0] === key);
      if (index < 0) {
        this.__entries.push([key, text]);
        return;
      }
      this.__entries[index] = [key, text];
      this.__entries = this.__entries.filter(
        (entry, position) => position <= index || entry[0] !== key,
      );
    }
    sort() {
      this.__entries.sort((left, right) => (left[0] < right[0] ? -1 : left[0] > right[0] ? 1 : 0));
    }
    forEach(callback, thisArg) {
      for (const entry of this.__entries.slice()) {
        callback.call(thisArg, entry[1], entry[0], this);
      }
    }
    entries() {
      return this.__entries.slice()[Symbol.iterator]();
    }
    keys() {
      return this.__entries.map((entry) => entry[0])[Symbol.iterator]();
    }
    values() {
      return this.__entries.map((entry) => entry[1])[Symbol.iterator]();
    }
    [Symbol.iterator]() {
      return this.entries();
    }
    toString() {
      return this.__entries
        .map((entry) => encodeFormComponent(entry[0]) + "=" + encodeFormComponent(entry[1]))
        .join("&");
    }
  }
  globalThis.URLSearchParams = URLSearchParams;

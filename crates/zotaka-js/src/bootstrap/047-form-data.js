
  class FormData {
    constructor(form) {
      this.__entries = [];
      if (form !== undefined && form !== null) this.__populate(form);
    }
    __populate(form) {
      if (!(form instanceof Element) || form.localName !== "form") {
        throw new TypeError("FormData requires a form element");
      }
      for (const control of formControls(form)) {
        if (jsEffectiveDisabled(control)) continue;
        const local = control.localName;
        const name = control.getAttribute("name");
        if (local === "button" || (local === "input" && submitterKind(control) !== null)) {
          continue;
        }
        if (name === null || name === "") continue;
        if (local === "select") {
          ensureSelectSelection(control);
          for (const option of selectOptions(control)) {
            if (!optionSelected(option) || option.hasAttribute("disabled")) continue;
            this.append(name, optionValueOf(option));
          }
          continue;
        }
        if (local === "input") {
          const kind = inputKind(control);
          if (kind === "file") {
            for (const file of inputFiles(control)) this.append(name, file);
            continue;
          }
          if ((kind === "checkbox" || kind === "radio") && !checkedOf(control)) continue;
          if (kind === "submit" || kind === "reset" || kind === "button") continue;
        }
        this.append(name, valueOf(control));
      }
    }
    append(name, value) {
      const key = String(name);
      if (value instanceof File) {
        this.__entries.push([key, value]);
      } else {
        this.__entries.push([key, String(value)]);
      }
    }
    set(name, value) {
      const key = String(name);
      this.delete(key);
      this.append(key, value);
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
    forEach(callback, thisArg) {
      for (const entry of this.__entries.slice()) {
        callback.call(thisArg, entry[1], entry[0], this);
      }
    }
    entries() {
      return this.__entries.map((entry) => [entry[0], entry[1]])[Symbol.iterator]();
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
    __parts() {
      return this.__entries.map((entry) => {
        if (entry[1] instanceof File) {
          return { name: entry[0], kind: "file", id: entry[1].__zotakaFileId || 0 };
        }
        return { name: entry[0], kind: "text", value: entry[1] };
      });
    }
  }
  globalThis.FormData = FormData;

  function buildRequestBody(method, body) {
    const upper = String(method).toUpperCase();
    if (body === undefined || body === null) {
      return { ok: true, request: { method: upper } };
    }
    if (upper === "GET") {
      return { ok: false, message: "GET request cannot have a body" };
    }
    if (typeof body === "string") {
      return {
        ok: true,
        request: {
          method: upper,
          text: body,
          contentType: "text/plain;charset=UTF-8",
        },
      };
    }
    if (body instanceof URLSearchParams) {
      return {
        ok: true,
        request: {
          method: upper,
          text: body.toString(),
          contentType: "application/x-www-form-urlencoded;charset=UTF-8",
        },
      };
    }
    if (body instanceof FormData) {
      return { ok: true, request: { method: upper, multipart: body.__parts() } };
    }
    const kind =
      typeof body === "object" ? Object.prototype.toString.call(body) : typeof body;
    return { ok: false, message: "request body type is not supported: " + kind };
  }

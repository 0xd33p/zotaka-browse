  class DOMException extends Error {
    constructor(message, name) {
      super(message === undefined ? "" : String(message));
      this.name = name === undefined ? "Error" : String(name);
    }
  }
  globalThis.DOMException = DOMException;

  class AbortSignal {
    constructor() {
      this.__aborted = false;
      this.__reason = undefined;
      this.__listeners = [];
      this.onabort = null;
    }
    get aborted() {
      return this.__aborted;
    }
    get reason() {
      return this.__reason;
    }
    throwIfAborted() {
      if (this.__aborted) throw this.__reason;
    }
    addEventListener(type, listener, options) {
      if (type !== "abort" || listener === null || listener === undefined) return;
      const once = !!(options && typeof options === "object" && options.once);
      if (!this.__listeners.some((entry) => entry.listener === listener)) {
        this.__listeners.push({ listener, once });
      }
    }
    removeEventListener(type, listener) {
      if (type !== "abort") return;
      this.__listeners = this.__listeners.filter((entry) => entry.listener !== listener);
    }
    __dispatch() {
      const event = { type: "abort", target: this, currentTarget: this };
      const listeners = this.__listeners.slice();
      this.__listeners = this.__listeners.filter((entry) => !entry.once);
      for (const entry of listeners) {
        try {
          if (typeof entry.listener === "function") entry.listener.call(this, event);
          else if (entry.listener && typeof entry.listener.handleEvent === "function") {
            entry.listener.handleEvent(event);
          }
        } catch (error) {
          native.report_callback_error(formatArg(error));
        }
      }
      if (typeof this.onabort === "function") {
        try {
          this.onabort.call(this, event);
        } catch (error) {
          native.report_callback_error(formatArg(error));
        }
      }
    }
  }
  globalThis.AbortSignal = AbortSignal;

  class AbortController {
    constructor() {
      this.signal = new AbortSignal();
    }
    abort(reason) {
      const signal = this.signal;
      if (signal.__aborted) return;
      signal.__aborted = true;
      signal.__reason =
        reason !== undefined ? reason : new DOMException("This operation was aborted", "AbortError");
      signal.__dispatch();
    }
  }
  globalThis.AbortController = AbortController;

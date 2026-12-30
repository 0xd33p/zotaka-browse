  class XMLHttpRequest {
    constructor() {
      this.readyState = 0;
      this.status = 0;
      this.statusText = "";
      this.responseText = "";
      this.response = null;
      this.responseType = "";
      this.responseURL = "";
      this.onreadystatechange = null;
      this.onload = null;
      this.onerror = null;
      this.onabort = null;
      this.__method = null;
      this.__url = null;
      this.__resolveError = "";
      this.__headers = [];
      this.__responseHeaders = null;
      this.__listeners = [];
      this.__sent = false;
      this.__aborted = false;
    }
    open(method, url) {
      this.__method = String(method).toUpperCase();
      try {
        this.__url = native.resolve_url(String(url));
        this.__resolveError = "";
      } catch (error) {
        this.__url = null;
        this.__resolveError = formatArg(error);
      }
      this.readyState = 1;
      this.__dispatch("readystatechange");
    }
    setRequestHeader(name, value) {
      if (this.readyState !== 1) throw new Error("setRequestHeader requires an opened request");
      this.__headers.push([String(name), String(value)]);
    }
    getResponseHeader(name) {
      if (!this.__responseHeaders) return null;
      return this.__responseHeaders.get(name);
    }
    addEventListener(type, listener) {
      if (listener === null || listener === undefined) return;
      if (!this.__listeners.some((entry) => entry.type === type && entry.listener === listener)) {
        this.__listeners.push({ type, listener });
      }
    }
    removeEventListener(type, listener) {
      this.__listeners = this.__listeners.filter(
        (entry) => !(entry.type === type && entry.listener === listener),
      );
    }
    __dispatch(type) {
      const event = { type, target: this, currentTarget: this };
      const handler = this["on" + type];
      if (typeof handler === "function") {
        try {
          handler.call(this, event);
        } catch (error) {
          native.report_callback_error(formatArg(error));
        }
      }
      for (const entry of this.__listeners.slice()) {
        if (entry.type !== type) continue;
        try {
          if (typeof entry.listener === "function") entry.listener.call(this, event);
          else if (entry.listener && typeof entry.listener.handleEvent === "function") {
            entry.listener.handleEvent(event);
          }
        } catch (error) {
          native.report_callback_error(formatArg(error));
        }
      }
    }
    send(body) {
      if (this.readyState !== 1) throw new Error("send requires an opened request");
      if (this.__method !== "GET" && this.__method !== "POST") {
        this.__settleError(
          "XMLHttpRequest method is not supported: " + this.__method + " (GET and POST only)",
        );
        return;
      }
      const encoded = buildRequestBody(this.__method, body);
      if (!encoded.ok) {
        this.__settleError(encoded.message);
        return;
      }
      if (this.__url === null) {
        this.__settleError(this.__resolveError || "invalid XMLHttpRequest URL");
        return;
      }
      this.__sent = true;
      const result = native.fetch_request(
        this.__url,
        this.__headers,
        "xhr",
        JSON.stringify(encoded.request),
      );
      const self = this;
      Promise.resolve().then(function () {
        if (self.__aborted) return;
        if (result.failed) {
          self.__settleError(result.error || "XMLHttpRequest failed");
          return;
        }
        self.status = result.status;
        self.statusText = result.statusText || "";
        self.responseURL = result.url || self.__url;
        self.responseText =
          result.body === undefined || result.body === null ? "" : String(result.body);
        self.__responseHeaders = new Headers(result.headers || []);
        if (self.responseType === "json") {
          try {
            self.response = JSON.parse(self.responseText);
          } catch (error) {
            self.response = null;
          }
        } else {
          self.response = self.responseText;
        }
        self.readyState = 4;
        self.__dispatch("readystatechange");
        self.__dispatch("load");
        self.__dispatch("loadend");
      });
    }
    __settleError(message) {
      this.status = 0;
      this.responseText = "";
      this.response = null;
      this.readyState = 4;
      Promise.resolve().then(() => {
        if (this.__aborted) return;
        this.__dispatch("readystatechange");
        this.__dispatch("error");
        this.__dispatch("loadend");
      });
    }
    abort() {
      if (!this.__sent || this.__aborted) return;
      this.__aborted = true;
      this.readyState = 4;
      this.status = 0;
      this.responseText = "";
      this.response = null;
      this.__dispatch("readystatechange");
      this.__dispatch("abort");
      this.__dispatch("loadend");
    }
  }
  XMLHttpRequest.UNSENT = 0;
  XMLHttpRequest.OPENED = 1;
  XMLHttpRequest.HEADERS_RECEIVED = 2;
  XMLHttpRequest.LOADING = 3;
  XMLHttpRequest.DONE = 4;
  globalThis.XMLHttpRequest = XMLHttpRequest;

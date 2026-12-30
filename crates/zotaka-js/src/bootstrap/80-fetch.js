  function makeTaggedError(name, message, kind, source) {
    const error = new Error(message);
    if (name) error.name = name;
    Object.defineProperty(error, "__zotakaKind", {
      value: kind,
      enumerable: false,
      configurable: true,
    });
    Object.defineProperty(error, "__zotakaMessage", {
      value: String(message),
      enumerable: false,
      configurable: true,
    });
    if (source) {
      Object.defineProperty(error, "__zotakaSource", {
        value: String(source),
        enumerable: false,
        configurable: true,
      });
    }
    return error;
  }

  function networkError(message, url) {
    return makeTaggedError("TypeError", message, "network", url);
  }

  function unsupportedError(message, url) {
    return makeTaggedError("TypeError", message, "unsupported", url);
  }

  function normalizeHeaderName(name) {
    return String(name).toLowerCase();
  }

  class Headers {
    constructor(init) {
      this.__entries = [];
      if (init === undefined || init === null) return;
      if (init instanceof Headers) {
        for (const entry of init.__entries) this.append(entry[0], entry[1]);
      } else if (Array.isArray(init)) {
        for (const entry of init) {
          if (Array.isArray(entry) && entry.length >= 2) this.append(entry[0], entry[1]);
        }
      } else if (typeof init === "object") {
        for (const name of Object.keys(init)) this.append(name, init[name]);
      }
    }
    append(name, value) {
      const key = normalizeHeaderName(name);
      const text = String(value);
      const existing = this.__entries.find((entry) => entry[0] === key);
      if (existing) existing[1] = existing[1] + ", " + text;
      else this.__entries.push([key, text]);
    }
    set(name, value) {
      const key = normalizeHeaderName(name);
      this.__entries = this.__entries.filter((entry) => entry[0] !== key);
      this.__entries.push([key, String(value)]);
    }
    get(name) {
      const key = normalizeHeaderName(name);
      const matches = this.__entries
        .filter((entry) => entry[0] === key)
        .map((entry) => entry[1]);
      return matches.length === 0 ? null : matches.join(", ");
    }
    has(name) {
      return this.get(name) !== null;
    }
    delete(name) {
      const key = normalizeHeaderName(name);
      this.__entries = this.__entries.filter((entry) => entry[0] !== key);
    }
    forEach(callback, thisArg) {
      for (const entry of this.__entries.slice()) {
        callback.call(thisArg, entry[1], entry[0], this);
      }
    }
  }
  globalThis.Headers = Headers;

  class Response {
    constructor(data) {
      this.status = data.status;
      this.statusText = data.statusText || "";
      this.ok = this.status >= 200 && this.status < 300;
      this.url = data.url || "";
      this.headers = new Headers(data.headers || []);
      this.redirected = false;
      this.type = "basic";
      this.__body = data.body === undefined || data.body === null ? "" : String(data.body);
      this.__consumed = false;
    }
    get bodyUsed() {
      return this.__consumed;
    }
    text() {
      const body = this.__body;
      this.__consumed = true;
      return Promise.resolve(body);
    }
    json() {
      const body = this.__body;
      this.__consumed = true;
      return Promise.resolve().then(function () {
        return JSON.parse(body);
      });
    }
  }
  globalThis.Response = Response;

  function headersToArray(headers) {
    if (headers === undefined || headers === null) return [];
    const normalized = headers instanceof Headers ? headers : new Headers(headers);
    return normalized.__entries.map((entry) => [entry[0], entry[1]]);
  }

  function fetchUrl(input) {
    if (typeof input === "string") return native.resolve_url(input);
    if (input && typeof input === "object" && typeof input.url === "string") {
      return native.resolve_url(input.url);
    }
    return native.resolve_url(String(input));
  }

  const pendingFetches = new Map();

  globalThis.fetch = function fetch(input, init) {
    const options = init === undefined || init === null ? {} : init;
    const signal = options.signal;
    if (signal !== undefined && signal !== null && signal.aborted) {
      return Promise.reject(signal.reason);
    }
    let url;
    try {
      url = fetchUrl(input);
    } catch (error) {
      return Promise.reject(unsupportedError(formatArg(error), ""));
    }
    const method = options.method === undefined ? "GET" : String(options.method).toUpperCase();
    if (method !== "GET" && method !== "POST") {
      return Promise.reject(
        unsupportedError("fetch method is not supported: " + method + " (GET and POST only)", url),
      );
    }
    const encoded = buildRequestBody(method, options.body);
    if (!encoded.ok) {
      return Promise.reject(unsupportedError(encoded.message, url));
    }
    let requestHeaders;
    try {
      requestHeaders = headersToArray(options.headers);
    } catch (error) {
      return Promise.reject(unsupportedError(formatArg(error), url));
    }
    const result = native.fetch_request(
      url,
      requestHeaders,
      "fetch",
      JSON.stringify(encoded.request),
    );
    if (result.pending) {
      const requestId = result.id;
      return new Promise(function (resolve, reject) {
        pendingFetches.set(requestId, { resolve, reject, url });
      });
    }
    return new Promise(function (resolve, reject) {
      Promise.resolve().then(function () {
        if (signal !== undefined && signal !== null && signal.aborted) {
          reject(signal.reason);
          return;
        }
        if (result.failed) {
          reject(networkError(result.error || "fetch failed", url));
          return;
        }
        resolve(new Response(result));
      });
    });
  };

  defineRuntime("__zotakaModulePromise", function (value, namespace) {
    return Promise.resolve(value).then(function () {
      return namespace;
    });
  });

  defineRuntime("__zotakaResolveFetch", function __zotakaResolveFetch(requestId, payloadJson) {
    const pending = pendingFetches.get(requestId);
    if (pending === undefined) return;
    pendingFetches.delete(requestId);
    let payload;
    try {
      payload = JSON.parse(payloadJson);
    } catch (error) {
      payload = { failed: true, error: "invalid fetch result" };
    }
    if (payload.failed) {
      pending.reject(networkError(payload.error || "fetch failed", pending.url));
    } else {
      pending.resolve(new Response(payload));
    }
  });

  defineRuntime("__zotakaImportMetaResolve", function (referrer) {
    return function resolve(specifier) {
      return native.resolve_import(String(specifier), referrer);
    };
  });

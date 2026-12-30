  let windowScrollX = 0;
  let windowScrollY = 0;

  Object.defineProperties(globalThis, {
    scrollX: {
      get() {
        return windowScrollX;
      },
      configurable: true,
      enumerable: true,
    },
    scrollY: {
      get() {
        return windowScrollY;
      },
      configurable: true,
      enumerable: true,
    },
    pageXOffset: {
      get() {
        return windowScrollX;
      },
      configurable: true,
      enumerable: true,
    },
    pageYOffset: {
      get() {
        return windowScrollY;
      },
      configurable: true,
      enumerable: true,
    },
  });

  globalThis.scrollTo = function scrollTo(x, y) {
    if (x !== null && typeof x === "object") {
      if (x.left !== undefined) windowScrollX = Math.max(0, Number(x.left) || 0);
      if (x.top !== undefined) windowScrollY = Math.max(0, Number(x.top) || 0);
    } else {
      windowScrollX = Math.max(0, Number(x) || 0);
      windowScrollY = Math.max(0, Number(y) || 0);
    }
    globalThis.dispatchEvent(trustedEvent(Event, "scroll", { bubbles: false, cancelable: false }));
  };

  globalThis.scrollBy = function scrollBy(x, y) {
    if (x !== null && typeof x === "object") {
      windowScrollX = Math.max(0, windowScrollX + (Number(x.left) || 0));
      windowScrollY = Math.max(0, windowScrollY + (Number(x.top) || 0));
    } else {
      windowScrollX = Math.max(0, windowScrollX + (Number(x) || 0));
      windowScrollY = Math.max(0, windowScrollY + (Number(y) || 0));
    }
    globalThis.dispatchEvent(trustedEvent(Event, "scroll", { bubbles: false, cancelable: false }));
  };

  defineRuntime("__zotakaRunAction", function __zotakaRunAction(op, handle, argsJson) {
    let args;
    try {
      const raw = argsJson === undefined || argsJson === null ? "" : String(argsJson).trim();
      args = raw === "" || raw === "null" ? {} : JSON.parse(raw);
    } catch (error) {
      return JSON.stringify(actionFail("malformed_request", "action args must be valid JSON"));
    }
    if (args === null || typeof args !== "object" || Array.isArray(args)) {
      return JSON.stringify(actionFail("malformed_request", "action args must be an object"));
    }
    const element = handle >= 0 ? wrap(handle) : null;
    let result;
    try {
      switch (String(op)) {
        case "click":
          result = element instanceof Element
            ? actionClick(element, args)
            : actionFail("stale_ref", "click requires an element ref");
          break;
        case "type":
          result = actionType(element, args);
          break;
        case "select":
          result = actionSelect(element, args);
          break;
        case "check":
          result = actionCheck(element, args);
          break;
        case "hover":
          result = actionHover(element, args);
          break;
        case "scroll":
          result = actionScroll(element, args);
          break;
        case "key":
          result = actionKey(element, args);
          break;
        case "upload":
          result = actionUpload(element, args);
          break;
        default:
          result = actionFail("unsupported", "action is not supported: " + String(op));
      }
    } catch (error) {
      result = actionFail("internal", formatArg(error));
    }
    return JSON.stringify(result);
  });

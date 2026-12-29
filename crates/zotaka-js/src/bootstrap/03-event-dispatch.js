  function captureFlag(options) {
    if (typeof options === "boolean") return options;
    return !!(options && typeof options === "object" && options.capture);
  }

  function onceFlag(options) {
    return !!(options && typeof options === "object" && options.once);
  }

  function addListener(target, type, listener, options) {
    if (listener === null || listener === undefined) return;
    if (typeof listener !== "function" && typeof listener.handleEvent !== "function") return;
    let map = listenersByNode.get(target);
    if (map === undefined) {
      map = new Map();
      listenersByNode.set(target, map);
    }
    const key = String(type);
    let list = map.get(key);
    if (list === undefined) {
      list = [];
      map.set(key, list);
    }
    const capture = captureFlag(options);
    if (list.some((entry) => entry.listener === listener && entry.capture === capture)) return;
    list.push({ listener, capture, once: onceFlag(options) });
  }

  function removeListener(target, type, listener, options) {
    if (listener === null || listener === undefined) return;
    const map = listenersByNode.get(target);
    if (map === undefined) return;
    const list = map.get(String(type));
    if (list === undefined) return;
    const capture = captureFlag(options);
    const index = list.findIndex((entry) => entry.listener === listener && entry.capture === capture);
    if (index >= 0) list.splice(index, 1);
  }

  function invokeEntry(target, entry, event, list) {
    if (entry.once) {
      const index = list.indexOf(entry);
      if (index >= 0) list.splice(index, 1);
    }
    try {
      if (typeof entry.listener === "function") entry.listener.call(target, event);
      else entry.listener.handleEvent(event);
    } catch (error) {
      native.report_callback_error(formatArg(error));
    }
  }

  function invokeListeners(target, event, phase) {
    const map = listenersByNode.get(target);
    if (map === undefined) return;
    const original = map.get(event.type);
    if (original === undefined) return;
    const list = original.slice();
    for (const entry of list) {
      if (phase === "capture" && !entry.capture) continue;
      if (phase === "bubble" && entry.capture) continue;
      invokeEntry(target, entry, event, original);
      if (event.__immediateStopped) return;
    }
  }

  function compiledInline(target, name, source) {
    let cache = inlineHandlers.get(target);
    if (cache === undefined) {
      cache = new Map();
      inlineHandlers.set(target, cache);
    }
    if (cache.has(name)) return cache.get(name);
    let compiled = null;
    try {
      compiled = new Function("event", source);
    } catch (error) {
      native.report_callback_error(formatArg(error));
    }
    cache.set(name, compiled);
    return compiled;
  }

  function callHandler(handler, target, event) {
    let result;
    try {
      result = handler.call(target, event);
    } catch (error) {
      native.report_callback_error(formatArg(error));
      return;
    }
    if (result === false) event.preventDefault();
  }

  function invokeHandlers(target, event) {
    const name = "on" + event.type;
    const property = target[name];
    if (typeof property === "function") {
      callHandler(property, target, event);
      return;
    }
    if (typeof target.getAttribute !== "function") return;
    const source = target.getAttribute(name);
    if (source === null || source === undefined || String(source).trim() === "") return;
    const compiled = compiledInline(target, name, String(source));
    if (compiled !== null) callHandler(compiled, target, event);
  }

  function eventPath(target) {
    const path = [];
    let current = target;
    while (current !== null && current !== undefined) {
      path.push(current);
      if (current === globalThis) break;
      if (current.nodeType === 9) {
        path.push(globalThis);
        break;
      }
      current = current.parentNode;
    }
    return path;
  }

  function dispatchEvent(target, event) {
    if (!(event instanceof Event)) throw new TypeError("dispatchEvent requires an Event");
    if (event.__dispatching) return false;
    event.__dispatching = true;
    event.target = target;
    event.defaultPrevented = false;
    event.__propagationStopped = false;
    event.__immediateStopped = false;
    const path = eventPath(target);
    for (let index = path.length - 1; index >= 1; index -= 1) {
      if (event.__propagationStopped) break;
      const node = path[index];
      event.currentTarget = node;
      event.eventPhase = 1;
      invokeListeners(node, event, "capture");
    }
    if (!event.__propagationStopped) {
      event.currentTarget = target;
      event.eventPhase = 2;
      invokeListeners(target, event, "target");
      if (!event.__immediateStopped) invokeHandlers(target, event);
    }
    if (event.bubbles && !event.__propagationStopped) {
      for (let index = 1; index < path.length; index += 1) {
        if (event.__propagationStopped) break;
        const node = path[index];
        event.currentTarget = node;
        event.eventPhase = 3;
        invokeListeners(node, event, "bubble");
        if (!event.__immediateStopped) invokeHandlers(node, event);
      }
    }
    event.currentTarget = null;
    event.eventPhase = 0;
    event.__dispatching = false;
    return !event.defaultPrevented;
  }

  function eventTargetMethods(target) {
    target.addEventListener = function addEventListener(type, listener, options) {
      addListener(this, type, listener, options);
    };
    target.removeEventListener = function removeEventListener(type, listener, options) {
      removeListener(this, type, listener, options);
    };
    target.dispatchEvent = function dispatchEventForTarget(event) {
      return dispatchEvent(this, event);
    };
  }

  eventTargetMethods(globalThis);
  eventTargetMethods(Node.prototype);

  class EventTarget {
    addEventListener(type, listener, options) {
      addListener(this, type, listener, options);
    }
    removeEventListener(type, listener, options) {
      removeListener(this, type, listener, options);
    }
    dispatchEvent(event) {
      return dispatchEvent(this, event);
    }
  }
  globalThis.EventTarget = EventTarget;

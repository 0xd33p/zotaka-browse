(function () {
  "use strict";

  let native = null;
  const nodeCache = new Map();

  function formatArg(value) {
    if (typeof value === "string") return value;
    if (value instanceof Error) return value.stack || String(value);
    try {
      const encoded = JSON.stringify(value);
      return encoded === undefined ? String(value) : encoded;
    } catch (error) {
      return String(value);
    }
  }

  function formatArgs(args) {
    const parts = [];
    for (let index = 0; index < args.length; index += 1) {
      parts.push(formatArg(args[index]));
    }
    return parts.join(" ");
  }

  function wrap(handle) {
    const existing = nodeCache.get(handle);
    if (existing !== undefined) return existing;
    const nodeType = native.node_type(handle);
    let node;
    if (nodeType === 1) node = new Element(handle);
    else if (nodeType === 3) node = new Text(handle);
    else if (nodeType === 8) node = new Comment(handle);
    else if (nodeType === 9) node = new Document(handle);
    else node = new Node(handle, nodeType, "#node");
    nodeCache.set(handle, node);
    return node;
  }

  class Node {
    constructor(handle, nodeType, nodeName) {
      this.__handle = handle;
      this.nodeType = nodeType;
      this.nodeName = nodeName;
    }
    get parentNode() {
      const handle = native.parent_handle(this.__handle);
      return handle < 0 ? null : wrap(handle);
    }
    get parentElement() {
      const parent = this.parentNode;
      return parent !== null && parent.nodeType === 1 ? parent : null;
    }
    get childNodes() {
      return native.child_handles(this.__handle).map(wrap);
    }
    get children() {
      return this.childNodes.filter((child) => child.nodeType === 1);
    }
    get firstChild() {
      const children = this.childNodes;
      return children.length === 0 ? null : children[0];
    }
    get textContent() {
      return native.text_content(this.__handle);
    }
    set textContent(value) {
      native.set_text_content(this.__handle, value === null || value === undefined ? "" : String(value));
    }
    appendChild(child) {
      if (!(child instanceof Node)) {
        throw new TypeError("appendChild requires a Node");
      }
      if (!native.append_child(this.__handle, child.__handle)) {
        throw new Error("appendChild failed");
      }
      return child;
    }
    removeChild(child) {
      if (!(child instanceof Node)) {
        throw new TypeError("removeChild requires a Node");
      }
      if (!native.remove_child(this.__handle, child.__handle)) {
        throw new Error("removeChild failed");
      }
      return child;
    }
    querySelector(selector) {
      const handle = native.query_selector(this.__handle, String(selector));
      return handle < 0 ? null : wrap(handle);
    }
    querySelectorAll(selector) {
      return native.query_selector_all(this.__handle, String(selector)).map(wrap);
    }
  }

  class Text extends Node {
    constructor(handle) {
      super(handle, 3, "#text");
    }
    get data() {
      return this.textContent;
    }
    set data(value) {
      this.textContent = value;
    }
  }

  class Comment extends Node {
    constructor(handle) {
      super(handle, 8, "#comment");
    }
  }

  function datasetName(property) {
    return "data-" + property.replace(/[A-Z]/g, (letter) => "-" + letter.toLowerCase());
  }

  class Element extends Node {
    constructor(handle) {
      super(handle, 1, native.tag_name(handle).toUpperCase());
    }
    get tagName() {
      return this.nodeName;
    }
    get localName() {
      return native.tag_name(this.__handle);
    }
    get id() {
      return this.getAttribute("id") || "";
    }
    set id(value) {
      this.setAttribute("id", String(value));
    }
    get className() {
      return this.getAttribute("class") || "";
    }
    set className(value) {
      this.setAttribute("class", String(value));
    }
    get innerHTML() {
      return native.inner_html(this.__handle);
    }
    set innerHTML(value) {
      native.set_inner_html(this.__handle, value === null || value === undefined ? "" : String(value));
    }
    get innerText() {
      return this.textContent;
    }
    set innerText(value) {
      this.textContent = value;
    }
    getAttribute(name) {
      const key = String(name);
      return native.has_attribute(this.__handle, key) ? native.get_attribute(this.__handle, key) : null;
    }
    setAttribute(name, value) {
      native.set_attribute(this.__handle, String(name), String(value));
    }
    removeAttribute(name) {
      native.remove_attribute(this.__handle, String(name));
    }
    hasAttribute(name) {
      return native.has_attribute(this.__handle, String(name));
    }
    get dataset() {
      const element = this;
      return new Proxy(
        {},
        {
          get(target, property) {
            if (typeof property !== "string") return undefined;
            const name = datasetName(property);
            return element.hasAttribute(name) ? element.getAttribute(name) : undefined;
          },
          set(target, property, value) {
            if (typeof property !== "string") return false;
            element.setAttribute(datasetName(property), String(value));
            return true;
          },
          deleteProperty(target, property) {
            if (typeof property === "string") {
              element.removeAttribute(datasetName(property));
            }
            return true;
          },
        },
      );
    }
  }

  class Document extends Node {
    constructor(handle) {
      super(handle, 9, "#document");
    }
    get title() {
      return native.title_get();
    }
    set title(value) {
      native.title_set(String(value));
    }
    get body() {
      const handle = native.body_handle();
      return handle < 0 ? null : wrap(handle);
    }
    get head() {
      const handle = native.query_selector(this.__handle, "head");
      return handle < 0 ? null : wrap(handle);
    }
    get documentElement() {
      const handle = native.query_selector(this.__handle, "html");
      return handle < 0 ? null : wrap(handle);
    }
    createElement(tagName) {
      const handle = native.create_element(String(tagName));
      if (handle < 0) throw new Error("invalid element name: " + tagName);
      return wrap(handle);
    }
    createTextNode(text) {
      return wrap(native.create_text(String(text)));
    }
    createComment(text) {
      return wrap(native.create_comment(String(text)));
    }
    getElementById(id) {
      const handle = native.get_element_by_id(String(id));
      return handle < 0 ? null : wrap(handle);
    }
    write(html) {
      const body = this.body;
      if (body !== null) {
        native.set_inner_html(body.__handle, native.inner_html(body.__handle) + String(html));
      }
    }
  }

  const timers = new Map();
  let timerSeq = 1;

  function addTimer(callback, delay, args, repeating) {
    let handler = callback;
    if (typeof handler === "string") {
      const code = handler;
      handler = function () {
        (0, eval)(code);
      };
    }
    if (typeof handler !== "function") {
      throw new TypeError("timer callback must be a function");
    }
    const requested = Number(delay);
    const wait = Number.isFinite(requested) && requested > 0 ? requested : 0;
    const id = timerSeq++;
    timers.set(id, {
      id,
      callback: handler,
      args,
      due: Date.now() + wait,
      interval: repeating ? Math.max(1, wait) : 0,
    });
    return id;
  }

  function clearTimer(id) {
    timers.delete(Number(id));
  }

  globalThis.setTimeout = function setTimeout(callback, delay) {
    return addTimer(callback, delay, Array.prototype.slice.call(arguments, 2), false);
  };
  globalThis.setInterval = function setInterval(callback, delay) {
    return addTimer(callback, delay, Array.prototype.slice.call(arguments, 2), true);
  };
  globalThis.clearTimeout = clearTimer;
  globalThis.clearInterval = clearTimer;
  globalThis.queueMicrotask = function queueMicrotask(callback) {
    if (typeof callback !== "function") {
      throw new TypeError("queueMicrotask requires a function");
    }
    Promise.resolve().then(function () {
      callback();
    });
  };
  globalThis.__zotakaNextTimerDue = function __zotakaNextTimerDue() {
    let earliest = -1;
    timers.forEach(function (timer) {
      if (earliest < 0 || timer.due < earliest) earliest = timer.due;
    });
    return earliest;
  };
  globalThis.__zotakaFireTimer = function __zotakaFireTimer(now) {
    let chosen = null;
    timers.forEach(function (timer) {
      if (timer.due > now) return;
      if (chosen === null || timer.due < chosen.due || (timer.due === chosen.due && timer.id < chosen.id)) {
        chosen = timer;
      }
    });
    if (chosen === null) return false;
    if (chosen.interval > 0) {
      chosen.due = now + chosen.interval;
    } else {
      timers.delete(chosen.id);
    }
    chosen.callback.apply(undefined, chosen.args);
    return true;
  };

  globalThis.console = {
    log: function log() {
      native.console(0, formatArgs(arguments));
    },
    info: function info() {
      native.console(1, formatArgs(arguments));
    },
    warn: function warn() {
      native.console(2, formatArgs(arguments));
    },
    error: function error() {
      native.console(3, formatArgs(arguments));
    },
    debug: function debug() {
      native.console(4, formatArgs(arguments));
    },
  };

  globalThis.__zotakaAttach = function __zotakaAttach(host) {
    native = host;
    nodeCache.clear();
    globalThis.window = globalThis;
    globalThis.self = globalThis;
    globalThis.document = wrap(host.document_handle());
  };
  globalThis.__zotakaSnapshot = true;
})();

  function roundGeometry(value) {
    const rounded = Math.round(value * 100) / 100;
    return Object.is(rounded, -0) ? 0 : rounded;
  }

  function rectOf(x, y, width, height) {
    const left = roundGeometry(x);
    const top = roundGeometry(y);
    const w = roundGeometry(width);
    const h = roundGeometry(height);
    return {
      x: left,
      y: top,
      width: w,
      height: h,
      top,
      right: roundGeometry(left + w),
      bottom: roundGeometry(top + h),
      left,
    };
  }

  function layoutBoxOf(handle) {
    const raw = native.layout_box(handle);
    if (raw === null || raw === undefined) return null;
    return rectOf(raw.x, raw.y, raw.width, raw.height);
  }

  function viewport() {
    return native.viewport_size();
  }

  function boxMetric(element, key, fallback) {
    const rect = layoutBoxOf(element.__handle);
    return rect === null ? fallback : Math.round(rect[key]);
  }

  Element.prototype.getBoundingClientRect = function getBoundingClientRect() {
    const rect = layoutBoxOf(this.__handle);
    return rect === null ? rectOf(0, 0, 0, 0) : rect;
  };

  Element.prototype.getClientRects = function getClientRects() {
    const rect = this.getBoundingClientRect();
    return rect.width === 0 && rect.height === 0 ? [] : [rect];
  };

  Object.defineProperties(Element.prototype, {
    offsetWidth: {
      get() {
        return boxMetric(this, "width", 0);
      },
      configurable: true,
    },
    offsetHeight: {
      get() {
        return boxMetric(this, "height", 0);
      },
      configurable: true,
    },
    offsetLeft: {
      get() {
        return boxMetric(this, "x", 0);
      },
      configurable: true,
    },
    offsetTop: {
      get() {
        return boxMetric(this, "y", 0);
      },
      configurable: true,
    },
    clientWidth: {
      get() {
        const parent = this.parentNode;
        if (parent !== null && parent.nodeType === 9) {
          return Math.round(viewport()[0]);
        }
        return boxMetric(this, "width", 0);
      },
      configurable: true,
    },
    clientHeight: {
      get() {
        const parent = this.parentNode;
        if (parent !== null && parent.nodeType === 9) {
          return Math.round(viewport()[1]);
        }
        return boxMetric(this, "height", 0);
      },
      configurable: true,
    },
  });

  class CSSStyleDeclaration {
    constructor(values) {
      Object.defineProperty(this, "__values", { value: values, enumerable: false });
      for (const name of Object.keys(values)) {
        const camel = name.replace(/-([a-z])/g, function (_, letter) {
          return letter.toUpperCase();
        });
        Object.defineProperty(this, camel, {
          get: () => this.getPropertyValue(name),
          enumerable: true,
        });
        if (camel !== name) {
          Object.defineProperty(this, name, {
            get: () => this.getPropertyValue(name),
            enumerable: true,
          });
        }
      }
    }
    getPropertyValue(property) {
      const key = String(property).trim().toLowerCase();
      const value = this.__values[key];
      return value === undefined ? "" : value;
    }
    getPropertyPriority() {
      return "";
    }
    item(index) {
      return Object.keys(this.__values)[index] || "";
    }
    get length() {
      return Object.keys(this.__values).length;
    }
    get cssText() {
      return Object.keys(this.__values)
        .map((name) => name + ": " + this.getPropertyValue(name) + ";")
        .join(" ");
    }
  }

  globalThis.getComputedStyle = function getComputedStyle(element) {
    if (!(element instanceof Element)) {
      throw new TypeError("getComputedStyle requires an Element");
    }
    return new CSSStyleDeclaration(native.computed_style(element.__handle));
  };

  function parseInlineStyle(text) {
    const map = new Map();
    for (const part of String(text || "").split(";")) {
      const index = part.indexOf(":");
      if (index < 0) continue;
      const name = part.slice(0, index).trim().toLowerCase();
      const value = part.slice(index + 1).trim();
      if (name && value) map.set(name, value);
    }
    return map;
  }

  function cssPropertyName(property) {
    return String(property).replace(/[A-Z]/g, function (letter) {
      return "-" + letter.toLowerCase();
    });
  }

  class InlineStyleDeclaration {
    constructor(element) {
      this.__element = element;
    }
    __read() {
      return parseInlineStyle(this.__element.getAttribute("style") || "");
    }
    __write(map) {
      this.__element.setAttribute(
        "style",
        Array.from(map, function (entry) {
          return entry[0] + ": " + entry[1];
        }).join("; "),
      );
    }
    getPropertyValue(name) {
      return this.__read().get(String(name).trim().toLowerCase()) || "";
    }
    setProperty(name, value) {
      const key = String(name).trim().toLowerCase();
      const map = this.__read();
      if (value === null || value === undefined || String(value).trim() === "") {
        map.delete(key);
      } else {
        map.set(key, String(value).trim());
      }
      this.__write(map);
    }
    removeProperty(name) {
      const key = String(name).trim().toLowerCase();
      const map = this.__read();
      const previous = map.get(key) || "";
      map.delete(key);
      this.__write(map);
      return previous;
    }
    get cssText() {
      return this.__element.getAttribute("style") || "";
    }
    set cssText(value) {
      this.__element.setAttribute(
        "style",
        value === null || value === undefined ? "" : String(value),
      );
    }
  }

  function inlineStyleFor(element) {
    const target = new InlineStyleDeclaration(element);
    return new Proxy(target, {
      get(object, property, receiver) {
        if (property in object) return Reflect.get(object, property, receiver);
        if (typeof property === "string") {
          return object.getPropertyValue(cssPropertyName(property));
        }
        return undefined;
      },
      set(object, property, value) {
        if (property === "cssText") {
          object.cssText = value;
          return true;
        }
        if (typeof property === "string") {
          object.setProperty(cssPropertyName(property), value);
          return true;
        }
        return false;
      },
    });
  }

  Object.defineProperty(Element.prototype, "style", {
    get() {
      return inlineStyleFor(this);
    },
    configurable: true,
    enumerable: true,
  });

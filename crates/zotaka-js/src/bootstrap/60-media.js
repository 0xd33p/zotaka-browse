  function mediaLength(raw) {
    const text = String(raw).trim().toLowerCase();
    if (text === "0") return 0;
    const match = /^(-?\d*\.?\d+)(px|em|rem)$/.exec(text);
    if (match === null) return null;
    const value = Number(match[1]);
    if (!Number.isFinite(value)) return null;
    if (match[2] === "em" || match[2] === "rem") return value * 16;
    return value;
  }

  function evaluateMediaFeature(feature, width, height) {
    const index = feature.indexOf(":");
    if (index < 0) return false;
    const name = feature.slice(0, index).trim().toLowerCase();
    const valueText = feature.slice(index + 1).trim().toLowerCase();
    if (name === "orientation") {
      const landscape = width >= height;
      if (valueText === "landscape") return landscape;
      if (valueText === "portrait") return !landscape;
      return false;
    }
    const value = mediaLength(valueText);
    if (value === null) return false;
    switch (name) {
      case "min-width":
        return width >= value;
      case "max-width":
        return width <= value;
      case "width":
        return width === value;
      case "min-height":
        return height >= value;
      case "max-height":
        return height <= value;
      case "height":
        return height === value;
      default:
        return false;
    }
  }

  function splitMediaQueryList(query) {
    const parts = [];
    let current = "";
    let depth = 0;
    for (const character of String(query)) {
      if (character === "(") depth += 1;
      else if (character === ")") depth = Math.max(0, depth - 1);
      if (character === "," && depth === 0) {
        parts.push(current);
        current = "";
      } else {
        current += character;
      }
    }
    parts.push(current);
    return parts;
  }

  function splitMediaConditions(text) {
    const parts = [];
    let index = 0;
    while (index < text.length) {
      const character = text[index];
      if (/\s/.test(character)) {
        index += 1;
        continue;
      }
      if (character === "(") {
        let depth = 0;
        const start = index;
        while (index < text.length) {
          if (text[index] === "(") depth += 1;
          else if (text[index] === ")") {
            depth -= 1;
            if (depth === 0) {
              index += 1;
              break;
            }
          }
          index += 1;
        }
        parts.push(text.slice(start, index));
        continue;
      }
      const start = index;
      while (index < text.length && !/\s/.test(text[index]) && text[index] !== "(") {
        index += 1;
      }
      parts.push(text.slice(start, index).toLowerCase());
    }
    return parts;
  }

  function evaluateMediaType(type) {
    return type === "all" || type === "screen";
  }

  function evaluateSingleMediaQuery(raw, width, height) {
    let text = raw.trim();
    if (text === "") return true;
    let negate = false;
    if (/^not\s+/i.test(text)) {
      negate = true;
      text = text.replace(/^not\s+/i, "");
    }
    text = text.replace(/^only\s+/i, "");
    const parts = splitMediaConditions(text);
    let result = true;
    let operator = "and";
    for (const part of parts) {
      if (part === "and") {
        operator = "and";
        continue;
      }
      if (part === "or") {
        operator = "or";
        continue;
      }
      const value = part.startsWith("(")
        ? evaluateMediaFeature(part.slice(1, -1), width, height)
        : evaluateMediaType(part);
      result = operator === "and" ? result && value : result || value;
    }
    return negate ? !result : result;
  }

  function mediaQueryMatches(query, width, height) {
    for (const part of splitMediaQueryList(query)) {
      if (evaluateSingleMediaQuery(part, width, height)) return true;
    }
    return false;
  }

  function currentViewport() {
    const size = native.viewport_size();
    return { width: size[0], height: size[1] };
  }

  class MediaQueryList {
    constructor(media) {
      this.__media = String(media);
      this.__listeners = [];
    }
    get media() {
      return this.__media;
    }
    get matches() {
      const size = currentViewport();
      return mediaQueryMatches(this.__media, size.width, size.height);
    }
    addEventListener(type, listener) {
      if (type !== "change" || listener === null || listener === undefined) return;
      if (!this.__listeners.includes(listener)) this.__listeners.push(listener);
    }
    removeEventListener(type, listener) {
      if (type !== "change") return;
      this.__listeners = this.__listeners.filter(function (entry) {
        return entry !== listener;
      });
    }
    addListener(listener) {
      this.addEventListener("change", listener);
    }
    removeListener(listener) {
      this.removeEventListener("change", listener);
    }
    dispatchEvent(event) {
      if (event === null || event === undefined || event.type !== "change") return true;
      for (const listener of this.__listeners.slice()) {
        if (typeof listener === "function") listener.call(this, event);
        else if (typeof listener.handleEvent === "function") listener.handleEvent(event);
      }
      return true;
    }
  }

  globalThis.matchMedia = function matchMedia(query) {
    return new MediaQueryList(query === undefined || query === null ? "" : query);
  };

  Object.defineProperty(globalThis, "innerWidth", {
    get() {
      return Math.round(currentViewport().width);
    },
    configurable: false,
    enumerable: true,
  });

  Object.defineProperty(globalThis, "innerHeight", {
    get() {
      return Math.round(currentViewport().height);
    },
    configurable: false,
    enumerable: true,
  });

  const listenersByNode = new WeakMap();
  const inlineHandlers = new WeakMap();
  const trustedEvents = new WeakSet();

  function markTrusted(event) {
    trustedEvents.add(event);
    return event;
  }

  function trustedEvent(Constructor, type, init) {
    return markTrusted(new Constructor(type, init));
  }

  class Event {
    constructor(type, init) {
      const options = init || {};
      this.type = String(type);
      this.bubbles = !!options.bubbles;
      this.cancelable = !!options.cancelable;
      this.composed = false;
      this.target = null;
      this.currentTarget = null;
      this.eventPhase = 0;
      this.defaultPrevented = false;
      this.timeStamp = Date.now();
      this.__propagationStopped = false;
      this.__immediateStopped = false;
    }
    preventDefault() {
      if (this.cancelable) this.defaultPrevented = true;
    }
    stopPropagation() {
      this.__propagationStopped = true;
    }
    stopImmediatePropagation() {
      this.__propagationStopped = true;
      this.__immediateStopped = true;
    }
  }
  Object.defineProperty(Event.prototype, "isTrusted", {
    get() {
      return trustedEvents.has(this);
    },
    configurable: true,
  });
  globalThis.Event = Event;

  class CustomEvent extends Event {
    constructor(type, init) {
      super(type, init);
      const options = init || {};
      this.detail = options.detail === undefined ? null : options.detail;
    }
  }
  globalThis.CustomEvent = CustomEvent;

  class PopStateEvent extends Event {
    constructor(type, init) {
      super(type, init);
      const options = init || {};
      this.state = options.state === undefined ? null : options.state;
    }
  }
  globalThis.PopStateEvent = PopStateEvent;

  class MouseEvent extends Event {
    constructor(type, init) {
      super(type, init);
      const options = init || {};
      this.clientX = Number(options.clientX || 0);
      this.clientY = Number(options.clientY || 0);
      this.pageX = this.clientX;
      this.pageY = this.clientY;
      this.screenX = this.clientX;
      this.screenY = this.clientY;
      this.button = Number(options.button || 0);
      this.buttons = Number(options.buttons || 0);
      this.detail = Number(options.detail || 0);
      this.relatedTarget = options.relatedTarget === undefined ? null : options.relatedTarget;
      this.altKey = !!options.altKey;
      this.ctrlKey = !!options.ctrlKey;
      this.metaKey = !!options.metaKey;
      this.shiftKey = !!options.shiftKey;
    }
  }
  globalThis.MouseEvent = MouseEvent;

  class PointerEvent extends MouseEvent {
    constructor(type, init) {
      super(type, init);
      const options = init || {};
      this.pointerId = Number(options.pointerId === undefined ? 1 : options.pointerId);
      this.pointerType =
        options.pointerType === undefined ? "mouse" : String(options.pointerType);
      this.isPrimary = options.isPrimary === undefined ? true : !!options.isPrimary;
      this.width = Number(options.width === undefined ? 1 : options.width);
      this.height = Number(options.height === undefined ? 1 : options.height);
      this.pressure = Number(options.pressure || 0);
    }
  }
  globalThis.PointerEvent = PointerEvent;

  class KeyboardEvent extends Event {
    constructor(type, init) {
      super(type, init);
      const options = init || {};
      this.key = options.key === undefined ? "" : String(options.key);
      this.code = options.code === undefined ? this.key : String(options.code);
      this.altKey = !!options.altKey;
      this.ctrlKey = !!options.ctrlKey;
      this.metaKey = !!options.metaKey;
      this.shiftKey = !!options.shiftKey;
      this.repeat = !!options.repeat;
      this.isComposing = false;
    }
  }
  globalThis.KeyboardEvent = KeyboardEvent;

  class InputEvent extends Event {
    constructor(type, init) {
      super(type, init);
      const options = init || {};
      this.data = options.data === undefined ? null : options.data;
      this.inputType = options.inputType === undefined ? "" : String(options.inputType);
    }
  }
  globalThis.InputEvent = InputEvent;

  class SubmitEvent extends Event {
    constructor(type, init) {
      super(type, init);
      const options = init || {};
      this.submitter = options.submitter === undefined ? null : options.submitter;
    }
  }
  globalThis.SubmitEvent = SubmitEvent;

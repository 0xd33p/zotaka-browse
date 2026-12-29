  let activeElement = null;
  function dispatchFocusEvent(element, type, bubbles) {
    element.dispatchEvent(new Event(type, { bubbles, cancelable: false }));
  }

  function focusElement(element) {
    if (activeElement === element) return;
    const previous = activeElement;
    if (previous !== null) {
      dispatchFocusEvent(previous, "blur", false);
      dispatchFocusEvent(previous, "focusout", true);
    }
    activeElement = element;
    dispatchFocusEvent(element, "focus", false);
    dispatchFocusEvent(element, "focusin", true);
  }

  function blurElement(element) {
    if (activeElement !== element) return;
    activeElement = null;
    dispatchFocusEvent(element, "blur", false);
    dispatchFocusEvent(element, "focusout", true);
  }

  function currentActiveElement() {
    if (activeElement !== null) return activeElement;
    if (globalThis.document) {
      return globalThis.document.body || globalThis.document.documentElement || null;
    }
    return null;
  }

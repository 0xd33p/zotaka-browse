  let activeElement = null;
  function dispatchFocusEvent(element, type, bubbles, trusted) {
    const event = trusted ? trustedEvent(Event, type, { bubbles, cancelable: false }) : new Event(type, { bubbles, cancelable: false });
    element.dispatchEvent(event);
  }

  function focusElement(element, trusted) {
    if (activeElement === element) return;
    const previous = activeElement;
    const isTrusted = trusted === true;
    if (previous !== null) {
      dispatchFocusEvent(previous, "blur", false, isTrusted);
      dispatchFocusEvent(previous, "focusout", true, isTrusted);
    }
    activeElement = element;
    dispatchFocusEvent(element, "focus", false, isTrusted);
    dispatchFocusEvent(element, "focusin", true, isTrusted);
  }

  function blurElement(element, trusted) {
    if (activeElement !== element) return;
    activeElement = null;
    const isTrusted = trusted === true;
    dispatchFocusEvent(element, "blur", false, isTrusted);
    dispatchFocusEvent(element, "focusout", true, isTrusted);
  }

  function currentActiveElement() {
    if (activeElement !== null) return activeElement;
    if (globalThis.document) {
      return globalThis.document.body || globalThis.document.documentElement || null;
    }
    return null;
  }

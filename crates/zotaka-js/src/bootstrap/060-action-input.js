  let hoveredElement = null;

  function actionPoint(element) {
    const rect = element.getBoundingClientRect();
    return { clientX: rect.x + rect.width / 2, clientY: rect.y + rect.height / 2 };
  }

  function pointerInit(init) {
    return Object.assign(
      { pointerId: 1, pointerType: "mouse", isPrimary: true },
      init || {},
    );
  }

  function trustedPointer(type, bubbles, cancelable, init) {
    return trustedEvent(
      PointerEvent,
      type,
      Object.assign({ bubbles, cancelable }, pointerInit(init)),
    );
  }

  function trustedMouse(type, bubbles, cancelable, init) {
    return trustedEvent(
      MouseEvent,
      type,
      Object.assign({ bubbles, cancelable }, init || {}),
    );
  }

  function moveHover(element, includeMove) {
    const point = actionPoint(element);
    const base = { clientX: point.clientX, clientY: point.clientY };
    const previous = hoveredElement;
    if (previous !== null && previous !== element) {
      const outInit = Object.assign({}, base, { relatedTarget: element });
      previous.dispatchEvent(trustedPointer("pointerout", true, true, outInit));
      previous.dispatchEvent(trustedPointer("pointerleave", false, false, outInit));
      previous.dispatchEvent(trustedMouse("mouseout", true, true, outInit));
      previous.dispatchEvent(trustedMouse("mouseleave", false, false, outInit));
    }
    if (previous !== element) {
      const overInit = Object.assign({}, base, { relatedTarget: previous });
      element.dispatchEvent(trustedPointer("pointerover", true, true, overInit));
      element.dispatchEvent(trustedPointer("pointerenter", false, false, overInit));
      element.dispatchEvent(trustedMouse("mouseover", true, true, overInit));
      element.dispatchEvent(trustedMouse("mouseenter", false, false, overInit));
    }
    if (includeMove) {
      element.dispatchEvent(trustedPointer("pointermove", true, true, base));
      element.dispatchEvent(trustedMouse("mousemove", true, true, base));
    }
    hoveredElement = element;
    return base;
  }

  function trustedInputChange(element, data, inputType) {
    if (data === undefined && inputType === undefined) {
      element.dispatchEvent(trustedEvent(Event, "input", { bubbles: true }));
    } else {
      element.dispatchEvent(
        trustedEvent(InputEvent, "input", {
          bubbles: true,
          cancelable: false,
          data,
          inputType,
        }),
      );
    }
    element.dispatchEvent(trustedEvent(Event, "change", { bubbles: true }));
  }

  let hoveredElement = null;

  function actionHover(element, args) {
    if (!(element instanceof Element)) return actionFail("stale_ref", "hover requires an element ref");
    const point = centerPoint(element);
    const base = { clientX: point.clientX, clientY: point.clientY };
    const previous = hoveredElement;
    if (previous !== null && previous !== element) {
      const outInit = Object.assign({}, base, { relatedTarget: element });
      previous.dispatchEvent(mouseEvent("mouseout", true, true, outInit));
      previous.dispatchEvent(mouseEvent("mouseleave", false, false, outInit));
    }
    if (previous !== element) {
      const overInit = Object.assign({}, base, { relatedTarget: previous });
      element.dispatchEvent(mouseEvent("mouseover", true, true, overInit));
      element.dispatchEvent(mouseEvent("mouseenter", false, false, overInit));
    }
    element.dispatchEvent(mouseEvent("mousemove", true, true, base));
    hoveredElement = element;
    return actionOk();
  }

  function coordinateArg(args, names) {
    for (const name of names) {
      if (!hasOwn(args, name)) continue;
      const value = args[name];
      if (typeof value !== "number" || !Number.isFinite(value)) {
        return { present: true, valid: false, value: 0 };
      }
      return { present: true, valid: true, value };
    }
    return { present: false, valid: true, value: 0 };
  }

  function actionScroll(element, args) {
    const x = coordinateArg(args, ["x", "left"]);
    const y = coordinateArg(args, ["y", "top"]);
    if (!x.valid || !y.valid) {
      return actionFail("malformed_request", "scroll coordinates must be finite numbers");
    }
    if (element === null) {
      if (!x.present && !y.present) {
        return actionFail("malformed_request", "window scroll requires args.x or args.y");
      }
      if (x.present) windowScrollX = Math.max(0, x.value);
      if (y.present) windowScrollY = Math.max(0, y.value);
      globalThis.dispatchEvent(new Event("scroll", { bubbles: false, cancelable: false }));
      return actionOk();
    }
    if (!(element instanceof Element)) {
      return actionFail("stale_ref", "scroll target is not an element");
    }
    if (args.intoView === true) {
      const rect = element.getBoundingClientRect();
      windowScrollX = Math.max(0, rect.x);
      windowScrollY = Math.max(0, rect.y);
      globalThis.dispatchEvent(new Event("scroll", { bubbles: false, cancelable: false }));
      return actionOk();
    }
    if (!x.present && !y.present) {
      return actionFail("malformed_request", "element scroll requires args.x, args.y, or intoView");
    }
    const state = stateOf(element);
    if (x.present) state.scrollLeft = Math.max(0, x.value);
    if (y.present) state.scrollTop = Math.max(0, y.value);
    element.dispatchEvent(new Event("scroll", { bubbles: false, cancelable: false }));
    return actionOk();
  }

  function actionKey(element, args) {
    if (!hasOwn(args, "key") || typeof args.key !== "string" || args.key === "") {
      return actionFail("malformed_request", "key requires a non-empty args.key string");
    }
    if (hasOwn(args, "code") && typeof args.code !== "string") {
      return actionFail("malformed_request", "key args.code must be a string");
    }
    const target =
      element instanceof Element ? element : currentActiveElement() || globalThis.document;
    const base = {
      key: args.key,
      code: hasOwn(args, "code") ? args.code : args.key,
      altKey: !!args.altKey,
      ctrlKey: !!args.ctrlKey,
      metaKey: !!args.metaKey,
      shiftKey: !!args.shiftKey,
      repeat: !!args.repeat,
    };
    const down = new KeyboardEvent("keydown", Object.assign({ bubbles: true, cancelable: true }, base));
    target.dispatchEvent(down);
    if (!down.defaultPrevented) {
      target.dispatchEvent(
        new KeyboardEvent("keypress", Object.assign({ bubbles: true, cancelable: true }, base)),
      );
    }
    target.dispatchEvent(
      new KeyboardEvent("keyup", Object.assign({ bubbles: true, cancelable: true }, base)),
    );
    return actionOk();
  }

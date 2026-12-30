  function actionHover(element, args) {
    if (!(element instanceof Element)) return actionFail("stale_ref", "hover requires an element ref");
    moveHover(element, true);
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
      globalThis.dispatchEvent(trustedEvent(Event, "scroll", { bubbles: false, cancelable: false }));
      return actionOk();
    }
    if (!(element instanceof Element)) {
      return actionFail("stale_ref", "scroll target is not an element");
    }
    if (args.intoView === true) {
      const rect = element.getBoundingClientRect();
      windowScrollX = Math.max(0, rect.x);
      windowScrollY = Math.max(0, rect.y);
      globalThis.dispatchEvent(trustedEvent(Event, "scroll", { bubbles: false, cancelable: false }));
      return actionOk();
    }
    if (!x.present && !y.present) {
      return actionFail("malformed_request", "element scroll requires args.x, args.y, or intoView");
    }
    const state = stateOf(element);
    if (x.present) state.scrollLeft = Math.max(0, x.value);
    if (y.present) state.scrollTop = Math.max(0, y.value);
    element.dispatchEvent(trustedEvent(Event, "scroll", { bubbles: false, cancelable: false }));
    return actionOk();
  }

  function enterSubmitsForm(target, args) {
    if (args.key !== "Enter" || !(target instanceof Element)) return null;
    if (target.localName !== "input") return null;
    if (!isEditableElement(target)) return null;
    const form = nearestForm(target);
    if (form === null) return null;
    return submitForm(form, null);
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
    const down = trustedEvent(
      KeyboardEvent,
      "keydown",
      Object.assign({ bubbles: true, cancelable: true }, base),
    );
    target.dispatchEvent(down);
    let defaultPrevented = down.defaultPrevented;
    if (!defaultPrevented) {
      const press = trustedEvent(
        KeyboardEvent,
        "keypress",
        Object.assign({ bubbles: true, cancelable: true }, base),
      );
      target.dispatchEvent(press);
      defaultPrevented = press.defaultPrevented;
    }
    let submit = null;
    if (!defaultPrevented) submit = enterSubmitsForm(target, args);
    target.dispatchEvent(
      trustedEvent(
        KeyboardEvent,
        "keyup",
        Object.assign({ bubbles: true, cancelable: true }, base),
      ),
    );
    if (submit !== null) return submit;
    return actionOk();
  }

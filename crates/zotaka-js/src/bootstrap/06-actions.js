  function actionOk(extra) {
    return Object.assign({ ok: true, navigation: null }, extra || {});
  }

  function actionFail(code, message) {
    return { ok: false, code, message };
  }

  function isEditableElement(element) {
    if (!(element instanceof Element)) return false;
    const local = element.localName;
    if (local === "textarea") return true;
    if (local === "input") {
      return ["text", "email", "password", "search", "url", "tel", "number"].includes(inputKind(element));
    }
    const editable = element.getAttribute("contenteditable");
    return editable !== null && editable.trim().toLowerCase() !== "false";
  }

  function focusIfFocusable(element, trusted) {
    if (!jsEffectiveDisabled(element)) {
      const local = element.localName;
      const focusable =
        local === "input" ||
        local === "select" ||
        local === "textarea" ||
        local === "button" ||
        (local === "a" && element.hasAttribute("href")) ||
        (element.getAttribute("contenteditable") !== null &&
          element.getAttribute("contenteditable").trim().toLowerCase() !== "false");
      if (focusable) {
        focusElement(element, trusted === true);
        return;
      }
    }
    if (trusted === true && activeElement !== null) {
      blurElement(activeElement, true);
    }
  }

  function checkedGroupSnapshot(element) {
    if (!(element instanceof Element) || element.localName !== "input") return null;
    const kind = inputKind(element);
    if (kind !== "checkbox" && kind !== "radio") return null;
    const nodes = kind === "radio" ? radioSiblings(element) : [element];
    return nodes.map((node) => {
      const state = stateOf(node);
      return { node, had: hasOwn(state, "checked"), value: state.checked };
    });
  }

  function restoreCheckedGroup(snapshot) {
    for (const entry of snapshot) {
      if (entry.had) stateOf(entry.node).checked = entry.value;
      else delete stateOf(entry.node).checked;
    }
  }

  function actionClick(element, args) {
    const base = moveHover(element, false);
    const downInit = Object.assign({}, base, { button: 0, buttons: 1, detail: 1 });
    element.dispatchEvent(trustedPointer("pointerdown", true, true, Object.assign({}, downInit, { pressure: 0.5 })));
    const down = trustedMouse("mousedown", true, true, downInit);
    element.dispatchEvent(down);
    if (!down.defaultPrevented) focusIfFocusable(element, true);
    const upInit = Object.assign({}, base, { button: 0, buttons: 0, detail: 1 });
    element.dispatchEvent(trustedPointer("pointerup", true, true, upInit));
    element.dispatchEvent(trustedMouse("mouseup", true, true, upInit));
    const snapshot = checkedGroupSnapshot(element);
    if (snapshot !== null) {
      if (inputKind(element) === "checkbox") setChecked(element, !checkedOf(element));
      else setChecked(element, true);
    }
    const click = trustedMouse("click", true, true, Object.assign({}, upInit, { detail: 1 }));
    element.dispatchEvent(click);
    if (snapshot !== null) {
      if (click.defaultPrevented) {
        restoreCheckedGroup(snapshot);
      } else {
        trustedInputChange(element);
      }
      return actionOk();
    }
    if (click.defaultPrevented) return actionOk();
    let target = element;
    if (!isActivatable(element)) {
      let current = element.parentElement;
      while (current !== null) {
        if (isActivatable(current)) {
          target = current;
          break;
        }
        current = current.parentElement;
      }
    }
    const local = target.localName;
    if (local === "a" && target.hasAttribute("href")) {
      const destination = resolveAbsolute(target.getAttribute("href"));
      if (destination === null) return actionOk();
      return actionOk({ navigation: destination });
    }
    if (local === "button" || local === "input") {
      const kind = submitterKind(target);
      if (kind === "submit" || kind === "image") {
        const form = nearestForm(target);
        if (form !== null) return submitForm(form, target);
      } else if (kind === "reset") {
        const form = nearestForm(target);
        if (form !== null) resetForm(form);
      }
    }
    return actionOk();
  }

  function isActivatable(element) {
    if (element.localName === "a") return element.hasAttribute("href");
    if (element.localName === "button") return true;
    if (element.localName === "input") return submitterKind(element) !== null;
    return false;
  }

  function actionType(element, args) {
    if (!(element instanceof Element)) return actionFail("stale_ref", "type requires an element ref");
    if (!isEditableElement(element)) {
      return actionFail("unsupported", "type requires an editable element");
    }
    let text;
    let replace = false;
    if (hasOwn(args, "value")) {
      if (typeof args.value !== "string" && typeof args.value !== "number") {
        return actionFail("malformed_request", "type args.value must be a string");
      }
      text = String(args.value);
      replace = true;
    } else if (hasOwn(args, "text")) {
      if (typeof args.text !== "string" && typeof args.text !== "number") {
        return actionFail("malformed_request", "type args.text must be a string");
      }
      text = String(args.text);
    } else {
      return actionFail("malformed_request", "type requires args.text or args.value");
    }
    if (hasOwn(args, "clear")) {
      if (typeof args.clear !== "boolean") {
        return actionFail("malformed_request", "type args.clear must be a boolean");
      }
      if (args.clear) replace = true;
    }
    const local = element.localName;
    const editableText = local !== "input" && local !== "textarea";
    const current = replace ? "" : editableText ? String(element.textContent || "") : valueOf(element);
    const next = current + text;
    focusIfFocusable(element, true);
    if (editableText) element.textContent = next;
    else setValueOf(element, next);
    const inputType = replace ? "insertReplacementText" : "insertText";
    trustedInputChange(element, text, inputType);
    return actionOk();
  }

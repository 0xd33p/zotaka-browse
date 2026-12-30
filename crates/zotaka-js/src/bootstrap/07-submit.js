  function jsControlTag(local) {
    return (
      local === "button" ||
      local === "input" ||
      local === "select" ||
      local === "textarea" ||
      local === "option" ||
      local === "optgroup" ||
      local === "fieldset"
    );
  }

  function insideFirstLegend(target, fieldset) {
    const legend = fieldset.children.find((child) => child.localName === "legend");
    if (legend === undefined) return false;
    let current = target;
    while (current !== null) {
      if (current === legend) return true;
      current = current.parentElement;
    }
    return false;
  }

  function jsEffectiveDisabled(element) {
    let current = element;
    while (current !== null) {
      if (current instanceof Element) {
        if (jsControlTag(current.localName) && current.hasAttribute("disabled")) {
          const exempt = current.localName === "fieldset" && insideFirstLegend(element, current);
          if (!exempt) return true;
        }
        const aria = current.getAttribute("aria-disabled");
        if (aria !== null && aria.trim().toLowerCase() === "true") return true;
      }
      current = current.parentElement;
    }
    return false;
  }

  function formControls(form) {
    return form.querySelectorAll("input, button, select, textarea");
  }

  function submitterKind(element) {
    if (element === null || !(element instanceof Element)) return null;
    if (element.localName === "button") {
      const kind = element.type;
      return kind === "submit" || kind === "reset" || kind === "button" ? kind : "submit";
    }
    if (element.localName === "input") {
      const kind = inputKind(element);
      if (kind === "submit" || kind === "reset" || kind === "button" || kind === "image") {
        return kind;
      }
    }
    return null;
  }

  function submitterEntry(control) {
    const name = control.getAttribute("name");
    if (name === null || name === "") return null;
    const raw = control.getAttribute("value");
    let value = raw === null ? "" : raw;
    if (raw === null && control.localName === "input" && inputKind(control) === "submit") {
      value = "Submit";
    }
    return [name, value];
  }

  function serializeForm(form, submitter) {
    const entries = [];
    for (const control of formControls(form)) {
      if (jsEffectiveDisabled(control)) continue;
      const local = control.localName;
      const name = control.getAttribute("name");
      if (local === "button" || (local === "input" && submitterKind(control) !== null)) {
        if (control === submitter && name !== null && name !== "") {
          const entry = submitterEntry(control);
          if (entry !== null) entries.push(entry);
        }
        continue;
      }
      if (name === null || name === "") continue;
      if (local === "select") {
        ensureSelectSelection(control);
        for (const option of selectOptions(control)) {
          if (!optionSelected(option)) continue;
          if (option.hasAttribute("disabled")) continue;
          entries.push([name, optionValueOf(option)]);
        }
        continue;
      }
      if (local === "input") {
        const kind = inputKind(control);
        if (kind === "checkbox" || kind === "radio") {
          if (!checkedOf(control)) continue;
        } else if (kind === "file" || kind === "submit" || kind === "reset" || kind === "button") {
          continue;
        }
        entries.push([name, valueOf(control)]);
        continue;
      }
      entries.push([name, valueOf(control)]);
    }
    return entries;
  }

  function formEncode(entries) {
    return entries
      .map(([name, value]) => {
        const encoded = (text) => encodeURIComponent(text).replace(/%20/g, "+");
        return encoded(name) + "=" + encoded(value);
      })
      .join("&");
  }

  function formHasFileInput(form) {
    for (const control of formControls(form)) {
      if (control.localName === "input" && inputKind(control) === "file") return true;
    }
    return false;
  }

  function serializeFormParts(form, submitter) {
    const parts = [];
    for (const control of formControls(form)) {
      if (jsEffectiveDisabled(control)) continue;
      const local = control.localName;
      const name = control.getAttribute("name");
      if (local === "button" || (local === "input" && submitterKind(control) !== null)) {
        if (control === submitter && name !== null && name !== "") {
          const entry = submitterEntry(control);
          if (entry !== null) parts.push({ name: entry[0], kind: "text", value: entry[1] });
        }
        continue;
      }
      if (name === null || name === "") continue;
      if (local === "select") {
        ensureSelectSelection(control);
        for (const option of selectOptions(control)) {
          if (!optionSelected(option) || option.hasAttribute("disabled")) continue;
          parts.push({ name, kind: "text", value: optionValueOf(option) });
        }
        continue;
      }
      if (local === "input") {
        const kind = inputKind(control);
        if (kind === "file") {
          for (const file of inputFiles(control)) {
            parts.push({ name, kind: "file", id: file.__zotakaFileId || 0 });
          }
          continue;
        }
        if ((kind === "checkbox" || kind === "radio") && !checkedOf(control)) continue;
        if (kind === "submit" || kind === "reset" || kind === "button") continue;
        parts.push({ name, kind: "text", value: valueOf(control) });
        continue;
      }
      parts.push({ name, kind: "text", value: valueOf(control) });
    }
    return parts;
  }

  function resolveAbsolute(reference) {
    try {
      return native.resolve_url(reference);
    } catch (error) {
      return null;
    }
  }

  function submitForm(form, submitter) {
    const event = trustedEvent(SubmitEvent, "submit", {
      bubbles: true,
      cancelable: true,
      submitter,
    });
    form.dispatchEvent(event);
    if (event.defaultPrevented) return { ok: true, navigation: null };
    const method = String(form.getAttribute("method") || "get").trim().toLowerCase();
    const action = form.getAttribute("action");
    const base = action === null || action.trim() === "" ? native.location_info().href : action;
    const resolved = resolveAbsolute(base);
    if (resolved === null) {
      return {
        ok: false,
        code: "malformed_request",
        message: "form action URL is invalid or uses an unsupported scheme",
      };
    }
    if (method === "post") {
      const enctype = String(form.getAttribute("enctype") || "").trim().toLowerCase();
      if (enctype === "multipart/form-data" || formHasFileInput(form)) {
        return {
          ok: true,
          navigation: resolved,
          method: "POST",
          contentType: "multipart/form-data",
          multipart: serializeFormParts(form, submitter),
        };
      }
      return {
        ok: true,
        navigation: resolved,
        method: "POST",
        body: formEncode(serializeForm(form, submitter)),
        contentType: "application/x-www-form-urlencoded",
      };
    }
    const encoded = formEncode(serializeForm(form, submitter));
    const hashIndex = resolved.indexOf("#");
    const withoutHash = hashIndex >= 0 ? resolved.slice(0, hashIndex) : resolved;
    const queryIndex = withoutHash.indexOf("?");
    const baseUrl = queryIndex >= 0 ? withoutHash.slice(0, queryIndex) : withoutHash;
    const navigation = encoded === "" ? baseUrl : baseUrl + "?" + encoded;
    return { ok: true, navigation };
  }

  function resetForm(form) {
    const event = trustedEvent(Event, "reset", { bubbles: true, cancelable: true });
    form.dispatchEvent(event);
    if (event.defaultPrevented) return;
    for (const control of formControls(form)) {
      const state = stateOf(control);
      delete state.value;
      delete state.checked;
      if (control.localName === "select") {
        for (const option of selectOptions(control)) delete stateOf(option).selected;
      }
      if (control.localName === "option") delete stateOf(control).selected;
      if (control.localName === "input" && inputKind(control) === "file") {
        delete state.files;
        delete state.fileList;
      }
    }
  }

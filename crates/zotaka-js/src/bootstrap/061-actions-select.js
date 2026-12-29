  function matchOptionValue(options, value) {
    const text = value === null || value === undefined ? "" : String(value);
    return options.filter((option) => optionValueOf(option) === text);
  }

  function matchOptionLabel(options, label) {
    const text = String(label === null || label === undefined ? "" : label).trim();
    const exact = options.filter((option) => optionLabelOf(option) === text);
    if (exact.length > 0) return exact;
    const lower = text.toLowerCase();
    return options.filter((option) => optionLabelOf(option).toLowerCase() === lower);
  }

  function actionSelect(element, args) {
    if (!(element instanceof Element)) {
      return actionFail("stale_ref", "select requires an element ref");
    }
    if (element.localName !== "select") {
      return actionFail("unsupported", "select requires a select element");
    }
    const options = selectOptions(element);
    let matched;
    if (hasOwn(args, "values")) {
      if (!Array.isArray(args.values)) {
        return actionFail("malformed_request", "select args.values must be an array");
      }
      if (!element.hasAttribute("multiple") && args.values.length > 1) {
        return actionFail("malformed_request", "select without multiple accepts one value");
      }
      matched = [];
      for (const raw of args.values) {
        if (typeof raw !== "string" && typeof raw !== "number") {
          return actionFail("malformed_request", "select args.values must contain strings");
        }
        const byValue = matchOptionValue(options, raw);
        const found = byValue.length > 0 ? byValue : matchOptionLabel(options, raw);
        if (found.length === 0) {
          return actionFail("not_found", "select option not found: " + String(raw));
        }
        matched.push(found[0]);
      }
    } else if (hasOwn(args, "value")) {
      if (typeof args.value !== "string" && typeof args.value !== "number") {
        return actionFail("malformed_request", "select args.value must be a string");
      }
      const found = matchOptionValue(options, args.value);
      if (found.length === 0) {
        return actionFail("not_found", "select option not found: " + String(args.value));
      }
      matched = [found[0]];
    } else if (hasOwn(args, "label")) {
      if (typeof args.label !== "string" && typeof args.label !== "number") {
        return actionFail("malformed_request", "select args.label must be a string");
      }
      const found = matchOptionLabel(options, args.label);
      if (found.length === 0) {
        return actionFail("not_found", "select option not found: " + String(args.label));
      }
      matched = [found[0]];
    } else if (hasOwn(args, "index")) {
      if (typeof args.index !== "number" || !Number.isInteger(args.index)) {
        return actionFail("malformed_request", "select args.index must be an integer");
      }
      if (args.index < 0 || args.index >= options.length) {
        return actionFail("not_found", "select option index out of range: " + String(args.index));
      }
      matched = [options[args.index]];
    } else {
      return actionFail(
        "malformed_request",
        "select requires args.value, args.label, args.index, or args.values",
      );
    }
    const multiple = element.hasAttribute("multiple");
    const chosen = multiple ? matched : [matched[0]];
    for (const option of options) {
      stateOf(option).selected = chosen.includes(option);
    }
    element.dispatchEvent(new Event("input", { bubbles: true }));
    element.dispatchEvent(new Event("change", { bubbles: true }));
    return actionOk();
  }

  function actionCheck(element, args) {
    if (!(element instanceof Element)) return actionFail("stale_ref", "check requires an element ref");
    if (element.localName !== "input") {
      return actionFail("unsupported", "check requires a checkbox or radio input");
    }
    const kind = inputKind(element);
    if (kind !== "checkbox" && kind !== "radio") {
      return actionFail("unsupported", "check requires a checkbox or radio input");
    }
    let desired = true;
    if (hasOwn(args, "checked")) {
      if (typeof args.checked !== "boolean") {
        return actionFail("malformed_request", "check args.checked must be a boolean");
      }
      desired = args.checked;
    }
    const before = checkedOf(element);
    setChecked(element, desired);
    if (checkedOf(element) !== before) {
      element.dispatchEvent(new Event("input", { bubbles: true }));
      element.dispatchEvent(new Event("change", { bubbles: true }));
    }
    return actionOk();
  }

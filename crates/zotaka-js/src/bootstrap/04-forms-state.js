  const elementStates = new WeakMap();
  function stateOf(element) {
    let state = elementStates.get(element);
    if (state === undefined) {
      state = {};
      elementStates.set(element, state);
    }
    return state;
  }

  function hasOwn(object, key) {
    return Object.prototype.hasOwnProperty.call(object, key);
  }

  function inputKind(element) {
    const raw = element.getAttribute("type");
    return raw === null ? "text" : String(raw).trim().toLowerCase();
  }

  function formControlKind(element) {
    const local = element.localName;
    if (local === "input") return "input";
    if (local === "button") return "button";
    if (local === "select") return "select";
    if (local === "textarea") return "textarea";
    return local;
  }

  function nearestForm(element) {
    let current = element.parentElement;
    while (current !== null) {
      if (current.localName === "form") return current;
      current = current.parentElement;
    }
    return null;
  }

  function nearestSelect(option) {
    let current = option.parentElement;
    while (current !== null) {
      if (current.localName === "select") return current;
      current = current.parentElement;
    }
    return null;
  }

  function optionValueOf(option) {
    const raw = option.getAttribute("value");
    if (raw !== null) return raw;
    return String(option.textContent || "").trim();
  }

  function optionLabelOf(option) {
    return String(option.textContent || "").trim();
  }

  function selectOptions(select) {
    return select.querySelectorAll("option");
  }

  function ensureSelectSelection(select) {
    const options = selectOptions(select);
    if (options.length === 0) return;
    if (select.hasAttribute("multiple")) {
      for (const option of options) {
        if (stateOf(option).selected === undefined && option.hasAttribute("selected")) {
          stateOf(option).selected = true;
        }
      }
      return;
    }
    let chosen = options.find((option) => stateOf(option).selected === true);
    if (chosen === undefined) {
      chosen = options.find(
        (option) => stateOf(option).selected === undefined && option.hasAttribute("selected"),
      );
    }
    if (chosen === undefined) {
      chosen = options.find((option) => stateOf(option).selected !== false) || options[0];
    }
    for (const option of options) {
      stateOf(option).selected = option === chosen;
    }
  }

  function optionSelected(option) {
    const select = nearestSelect(option);
    if (select !== null) ensureSelectSelection(select);
    const state = stateOf(option);
    if (state.selected !== undefined) return !!state.selected;
    return option.hasAttribute("selected");
  }

  function clearElementSelection(select) {
    for (const option of selectOptions(select)) {
      stateOf(option).selected = false;
    }
  }

  function radioSiblings(element) {
    const name = element.getAttribute("name");
    if (name === null || name === "") return [element];
    const scope = nearestForm(element) || globalThis.document;
    if (!scope) return [element];
    return scope.querySelectorAll("input").filter(
      (input) => inputKind(input) === "radio" && input.getAttribute("name") === name,
    );
  }

  function setRadioChecked(element, value) {
    stateOf(element).checked = !!value;
    if (!value) return;
    for (const sibling of radioSiblings(element)) {
      if (sibling !== element) stateOf(sibling).checked = false;
    }
  }

  function checkedOf(element) {
    const state = stateOf(element);
    if (state.checked !== undefined) return !!state.checked;
    return element.hasAttribute("checked");
  }

  function setChecked(element, value) {
    if (formControlKind(element) === "input" && inputKind(element) === "radio") {
      setRadioChecked(element, value);
      return;
    }
    stateOf(element).checked = !!value;
  }

  function valueOf(element) {
    const local = element.localName;
    const state = stateOf(element);
    if (local === "select") {
      ensureSelectSelection(element);
      const chosen = selectOptions(element).find((option) => optionSelected(option));
      return chosen === undefined ? "" : optionValueOf(chosen);
    }
    if (local === "option") {
      if (hasOwn(state, "value")) return String(state.value);
      return optionValueOf(element);
    }
    if (local === "textarea") {
      if (hasOwn(state, "value")) return String(state.value);
      return String(element.textContent || "");
    }
    if (local === "input") {
      const kind = inputKind(element);
      if (kind === "file") {
        const files = inputFiles(element);
        return files.length === 0 ? "" : files[0].name;
      }
      if (hasOwn(state, "value")) return String(state.value);
      if (kind === "checkbox" || kind === "radio") {
        const raw = element.getAttribute("value");
        return raw === null ? "on" : raw;
      }
      const raw = element.getAttribute("value");
      return raw === null ? "" : raw;
    }
    if (hasOwn(state, "value")) return String(state.value);
    const raw = element.getAttribute("value");
    return raw === null ? "" : raw;
  }

  function setValueOf(element, value) {
    const text = value === null || value === undefined ? "" : String(value);
    if (element.localName === "input" && inputKind(element) === "file") return;
    if (element.localName === "select") {
      ensureSelectSelection(element);
      const options = selectOptions(element);
      const matched = options.find((option) => optionValueOf(option) === text);
      clearElementSelection(element);
      if (matched !== undefined) stateOf(matched).selected = true;
      return;
    }
    stateOf(element).value = text;
    if (element.localName === "option") {
      const select = nearestSelect(element);
      if (select !== null && optionSelected(element)) {
        if (!select.hasAttribute("multiple")) {
          for (const option of selectOptions(select)) {
            if (option !== element) stateOf(option).selected = false;
          }
        }
      }
    }
  }

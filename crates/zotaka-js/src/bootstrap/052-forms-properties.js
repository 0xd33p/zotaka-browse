  Object.defineProperties(Element.prototype, {
    value: {
      get() {
        return valueOf(this);
      },
      set(next) {
        setValueOf(this, next);
      },
      configurable: true,
    },
    checked: {
      get() {
        return checkedOf(this);
      },
      set(next) {
        if (formControlKind(this) !== "input") return;
        const kind = inputKind(this);
        if (kind !== "checkbox" && kind !== "radio") return;
        setChecked(this, !!next);
      },
      configurable: true,
    },
    disabled: {
      get() {
        return this.hasAttribute("disabled");
      },
      set(next) {
        if (next) this.setAttribute("disabled", "");
        else this.removeAttribute("disabled");
      },
      configurable: true,
    },
    selected: {
      get() {
        return optionSelected(this);
      },
      set(next) {
        if (this.localName !== "option") return;
        stateOf(this).selected = !!next;
        if (next) {
          const select = nearestSelect(this);
          if (select !== null && !select.hasAttribute("multiple")) {
            for (const option of selectOptions(select)) {
              if (option !== this) stateOf(option).selected = false;
            }
          }
        }
      },
      configurable: true,
    },
    options: {
      get() {
        if (this.localName !== "select") return [];
        ensureSelectSelection(this);
        return selectOptions(this);
      },
      configurable: true,
    },
    selectedIndex: {
      get() {
        if (this.localName !== "select") return -1;
        ensureSelectSelection(this);
        return selectOptions(this).findIndex((option) => optionSelected(option));
      },
      set(next) {
        if (this.localName !== "select") return;
        const options = selectOptions(this);
        const index = Number(next);
        clearElementSelection(this);
        if (Number.isInteger(index) && index >= 0 && index < options.length) {
          stateOf(options[index]).selected = true;
        }
      },
      configurable: true,
    },
    selectedOptions: {
      get() {
        if (this.localName !== "select") return [];
        ensureSelectSelection(this);
        return selectOptions(this).filter((option) => optionSelected(option));
      },
      configurable: true,
    },
    form: {
      get() {
        const kind = formControlKind(this);
        if (kind !== "input" && kind !== "button" && kind !== "select" && kind !== "textarea") {
          return null;
        }
        return nearestForm(this);
      },
      configurable: true,
    },
    name: {
      get() {
        return this.getAttribute("name") || "";
      },
      set(next) {
        this.setAttribute("name", String(next));
      },
      configurable: true,
    },
    type: {
      get() {
        const local = this.localName;
        if (local === "input") return inputKind(this);
        if (local === "button") {
          const raw = this.getAttribute("type");
          const value = raw === null ? "submit" : String(raw).trim().toLowerCase();
          if (value === "reset" || value === "button") return value;
          return "submit";
        }
        if (local === "select") {
          return this.hasAttribute("multiple") ? "select-multiple" : "select-one";
        }
        if (local === "textarea") return "textarea";
        return this.getAttribute("type") || "";
      },
      configurable: true,
    },
    href: {
      get() {
        const raw = this.getAttribute("href");
        if (raw === null) return "";
        try {
          return native.resolve_url(raw);
        } catch (error) {
          return raw;
        }
      },
      set(next) {
        this.setAttribute("href", String(next));
      },
      configurable: true,
    },
    classList: {
      get() {
        return classListOf(this);
      },
      configurable: true,
    },
    scrollTop: {
      get() {
        return Number(stateOf(this).scrollTop || 0);
      },
      set(next) {
        const value = Number(next);
        stateOf(this).scrollTop = Number.isFinite(value) ? Math.max(0, value) : 0;
      },
      configurable: true,
    },
    scrollLeft: {
      get() {
        return Number(stateOf(this).scrollLeft || 0);
      },
      set(next) {
        const value = Number(next);
        stateOf(this).scrollLeft = Number.isFinite(value) ? Math.max(0, value) : 0;
      },
      configurable: true,
    },
  });

  Object.defineProperties(Node.prototype, {
    isConnected: {
      get() {
        let current = this;
        while (current !== null && current !== undefined) {
          if (current.nodeType === 9) return true;
          current = current.parentNode;
        }
        return false;
      },
      configurable: true,
    },
  });

  Element.prototype.focus = function focus() {
    focusElement(this);
  };

  Element.prototype.blur = function blur() {
    blurElement(this);
  };

  Element.prototype.scrollTo = function scrollTo(x, y) {
    this.scrollLeft = x && typeof x === "object" ? x.left : x;
    this.scrollTop = x && typeof x === "object" ? x.top : y;
  };

  Object.defineProperty(Document.prototype, "activeElement", {
    get() {
      const active = currentActiveElement();
      return active;
    },
    configurable: true,
  });

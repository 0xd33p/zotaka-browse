  const classListCache = new WeakMap();
  function classListOf(element) {
    let cached = classListCache.get(element);
    if (cached !== undefined) return cached;
    const read = () => String(element.getAttribute("class") || "").split(/\s+/).filter(Boolean);
    const write = (tokens) => element.setAttribute("class", tokens.join(" "));
    const api = {
      get length() {
        return read().length;
      },
      get value() {
        return element.getAttribute("class") || "";
      },
      set value(next) {
        element.setAttribute("class", String(next));
      },
      item(index) {
        const tokens = read();
        const position = Number(index);
        return Number.isInteger(position) && position >= 0 && position < tokens.length
          ? tokens[position]
          : null;
      },
      contains(name) {
        return read().includes(String(name));
      },
      add(...names) {
        const tokens = read();
        for (const name of names) {
          const token = String(name);
          if (token !== "" && !tokens.includes(token)) tokens.push(token);
        }
        write(tokens);
      },
      remove(...names) {
        const drop = new Set(names.map(String));
        write(read().filter((token) => !drop.has(token)));
      },
      toggle(name, force) {
        const token = String(name);
        const present = read().includes(token);
        const target = force === undefined ? !present : !!force;
        if (target && !present) api.add(token);
        if (!target && present) api.remove(token);
        return target;
      },
      replace(oldName, newName) {
        const tokens = read();
        const index = tokens.indexOf(String(oldName));
        if (index < 0) return false;
        tokens[index] = String(newName);
        write(tokens);
        return true;
      },
      toString() {
        return api.value;
      },
    };
    classListCache.set(element, api);
    return api;
  }

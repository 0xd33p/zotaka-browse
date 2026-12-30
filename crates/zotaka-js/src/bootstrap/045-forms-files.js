  class File {
    constructor(parts, name, options) {
      const text = Array.isArray(parts)
        ? parts.map((part) => String(part)).join("")
        : String(parts === undefined || parts === null ? "" : parts);
      const settings = options && typeof options === "object" ? options : {};
      this.name = String(name === undefined || name === null ? "" : name);
      this.size = text.length;
      this.type = settings.type === undefined ? "" : String(settings.type);
      this.lastModified =
        typeof settings.lastModified === "number" ? settings.lastModified : 0;
    }
  }
  globalThis.File = File;

  function fileFromMeta(meta) {
    const file = Object.create(File.prototype);
    file.name = String(meta.name || "");
    file.size = Number(meta.size) || 0;
    file.type = String(meta.type || "");
    file.lastModified = 0;
    Object.defineProperty(file, "__zotakaFileId", {
      value: Number(meta.id) || 0,
      enumerable: false,
      configurable: true,
    });
    return file;
  }

  class FileList {
    constructor(files) {
      this.__files = (files || []).slice();
      for (let index = 0; index < this.__files.length; index += 1) {
        this[index] = this.__files[index];
      }
    }
    get length() {
      return this.__files.length;
    }
    item(index) {
      const position = Number(index);
      return Number.isInteger(position) && position >= 0 && position < this.__files.length
        ? this.__files[position]
        : null;
    }
    [Symbol.iterator]() {
      return this.__files[Symbol.iterator]();
    }
  }
  globalThis.FileList = FileList;

  function inputFiles(element) {
    const state = stateOf(element);
    return Array.isArray(state.files) ? state.files : [];
  }

  function filesOf(element) {
    if (
      !(element instanceof Element) ||
      element.localName !== "input" ||
      inputKind(element) !== "file"
    ) {
      return undefined;
    }
    const state = stateOf(element);
    if (state.fileList === undefined) {
      state.fileList = new FileList(inputFiles(element));
    }
    return state.fileList;
  }

  function setInputFiles(element, files) {
    const state = stateOf(element);
    state.files = files.slice();
    delete state.fileList;
  }

  Object.defineProperty(Element.prototype, "files", {
    get() {
      return filesOf(this);
    },
    configurable: true,
  });


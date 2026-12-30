  function actionUpload(element, args) {
    if (!(element instanceof Element)) {
      return actionFail("stale_ref", "upload requires an element ref");
    }
    if (element.localName !== "input" || inputKind(element) !== "file") {
      return actionFail("unsupported", "upload requires a file input ref");
    }
    if (!Array.isArray(args.files)) {
      return actionFail("malformed_request", "upload args.files must be an array");
    }
    if (args.files.length > 1 && !element.hasAttribute("multiple")) {
      return actionFail("malformed_request", "file input does not accept multiple files");
    }
    const files = args.files.map((entry) => fileFromMeta(entry || {}));
    setInputFiles(element, files);
    element.dispatchEvent(new Event("input", { bubbles: true }));
    element.dispatchEvent(new Event("change", { bubbles: true }));
    return actionOk();
  }

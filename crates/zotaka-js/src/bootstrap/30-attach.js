  defineRuntime("__zotakaAttach", function __zotakaAttach(host) {
    native = host;
    nodeCache.clear();
    globalThis.window = globalThis;
    globalThis.self = globalThis;
    globalThis.document = wrap(host.document_handle());
  });
  defineRuntime("__zotakaSnapshot", true);

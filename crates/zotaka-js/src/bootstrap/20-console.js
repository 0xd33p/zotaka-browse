  globalThis.console = {
    log: function log() {
      native.console(0, formatArgs(arguments));
    },
    info: function info() {
      native.console(1, formatArgs(arguments));
    },
    warn: function warn() {
      native.console(2, formatArgs(arguments));
    },
    error: function error() {
      native.console(3, formatArgs(arguments));
    },
    debug: function debug() {
      native.console(4, formatArgs(arguments));
    },
  };

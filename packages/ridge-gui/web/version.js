// Ridge shell version — the single source the service worker, the page and
// the packaging step bind to (CHG-166). Bump per release: the cache name
// follows it, so a new shell cuts over atomically on activation and an old
// shell can never pair with a new wasm bundle offline.
self.RIDGE_SHELL_VERSION = "0.1.0";

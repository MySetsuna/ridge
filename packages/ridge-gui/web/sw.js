// Ridge PWA service worker (CHG-166): version-bound cache identity and the
// offline application shell. The cache name derives from the single version
// source (version.js), so mixed-version shells cannot survive an activation.
importScripts("./version.js");

const CACHE = `ridge-shell-${self.RIDGE_SHELL_VERSION}`;
const SHELL = ["./index.html", "./manifest.webmanifest", "./version.js"];

self.addEventListener("install", (event) => {
  event.waitUntil(
    caches
      .open(CACHE)
      .then((cache) => cache.addAll(SHELL))
      .then(() => self.skipWaiting()),
  );
});

self.addEventListener("activate", (event) => {
  event.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(keys.filter((key) => key !== CACHE).map((key) => caches.delete(key))),
      )
      .then(() => self.clients.claim()),
  );
});

self.addEventListener("fetch", (event) => {
  if (event.request.method !== "GET") {
    return;
  }
  // Kernel/session data is live state, never shell cache.
  if (new URL(event.request.url).pathname.startsWith("/v1/")) {
    return;
  }
  event.respondWith(
    fetch(event.request)
      .then((response) => {
        const copy = response.clone();
        caches.open(CACHE).then((cache) => cache.put(event.request, copy));
        return response;
      })
      .catch(() =>
        caches.match(event.request).then((hit) => {
          if (hit) {
            return hit;
          }
          // Navigations fall back to the cached application shell; anything
          // else fails explicitly instead of responding with nothing.
          if (event.request.mode === "navigate") {
            return caches.match("./index.html");
          }
          return new Response("", {
            status: 503,
            statusText: "offline and uncached",
          });
        }),
      ),
  );
});

// Web assembly smoke (CHG-164): wasm-pack assembly -> real kernel ->
// playwright Chromium opens the assembled page -> the wasm cooperative
// transport (real fetch adapter) runs the full host story in-browser ->
// the SMOKE PASS verdict is asserted. Exits non-zero on any failure.
import { spawn, execFileSync } from "node:child_process";
import { createServer } from "node:http";
import { mkdtempSync, writeFileSync, existsSync, readFileSync, copyFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";

const root = process.cwd();
const exe = process.platform === "win32" ? ".exe" : "";

// 1. Kernel binary (real Host).
execFileSync("cargo", ["build", "-p", "ridge-kernel", "--bin", "ridge-kernel"], {
  stdio: "inherit",
});

// 2. wasm-pack assembly of the shared egui entry, into a temp dir — build
// artifacts never touch the repository working tree.
const dist = mkdtempSync(path.join(os.tmpdir(), "ridge-web-dist-"));
execFileSync(
  "wasm-pack",
  ["build", path.join(root, "packages", "ridge-gui"), "--release", "--target", "web", "--out-dir", dist],
  { stdio: "inherit" },
);

// 3. Spawn a real kernel on an isolated root.
const dataDir = mkdtempSync(path.join(os.tmpdir(), "ridge-web-smoke-"));
writeFileSync(
  path.join(dataDir, "auth.json"),
  JSON.stringify({ token: "valid", device_name: "fixture", username: "owner" }),
);
const kernel = spawn(path.join(root, "target", `debug/ridge-kernel${exe}`), [], {
  env: {
    ...process.env,
    RIDGE_KERNEL_DATA_DIR: dataDir,
    RIDGE_KERNEL_FS_ROOT: dataDir,
    RIDGE_WORKSPACE_SAVE_DIR: dataDir,
    RIDGE_AUTH_FILE: path.join(dataDir, "auth.json"),
  },
  stdio: "ignore",
});
const deadline = Date.now() + 20000;
let endpoint = null;
while (Date.now() < deadline) {
  const file = path.join(dataDir, "kernel.json");
  if (existsSync(file)) {
    try {
      const parsed = JSON.parse(readFileSync(file, "utf8"));
      if (parsed.pid === kernel.pid) {
        endpoint = parsed;
        break;
      }
    } catch {}
  }
  await new Promise((resolve) => setTimeout(resolve, 40));
}
if (!endpoint) {
  kernel.kill();
  throw new Error("kernel boot deadline");
}

// 4. Static server for the assembled page.
const kernelUrl = `http://127.0.0.1:${endpoint.port}`;
const pageSource = `<!doctype html><html><body><div id="out">running</div>
<script type="module">
window.__STAGE__ = "module";
import init, { ridge_web_smoke } from "./ridge_gui.js";
window.__STAGE__ = "init";
await init({ module_or_path: "./ridge_gui_bg.wasm" });
window.__STAGE__ = "smoke";
window.__SMOKE__ = ridge_web_smoke("", ${JSON.stringify(endpoint.token)}, ${JSON.stringify(dataDir)});
document.getElementById("out").textContent = window.__SMOKE__;
</script></body></html>`;
writeFileSync(path.join(dist, "smoke.html"), pageSource);
// Offline probe page (CHG-166): the wasm bundle must run from the cached
// shell with no network at all.
const offlineSource = `<!doctype html><html><body><div id="out">offline</div>
<script type="module">
import init, { ridge_web_ping } from "./ridge_gui.js";
await init({ module_or_path: "./ridge_gui_bg.wasm" });
window.__OFFLINE__ = ridge_web_ping();
document.getElementById("out").textContent = window.__OFFLINE__;
</script></body></html>`;
writeFileSync(path.join(dist, "offline.html"), offlineSource);
// The product shell (index/sw/manifest/version) ships beside the bundle.
for (const file of ["index.html", "manifest.webmanifest", "sw.js", "version.js"]) {
  copyFileSync(path.join(root, "packages", "ridge-gui", "web", file), path.join(dist, file));
}
// Same-origin proxy: the product topology serves the web bundle from the
// kernel's origin; the smoke keeps that property (no CORS) by proxying the
// kernel contract paths through the page's own origin.
const server = createServer(async (req, res) => {
  if (req.url.startsWith("/v1/")) {
    console.log("[proxy]", req.method, req.url);
    const body = await new Promise((resolve) => {
      const chunks = [];
      req.on("data", (chunk) => chunks.push(chunk));
      req.on("end", () => resolve(Buffer.concat(chunks)));
    });
    const upstream = await fetch(kernelUrl + req.url, {
      method: req.method,
      headers: {
        "content-type": "application/json",
        "x-ridge-kernel-token": endpoint.token,
      },
      body: body.length ? body : undefined,
    });
    console.log("[proxy]", req.url, "->", upstream.status);
    const buffer = Buffer.from(await upstream.arrayBuffer());
    console.log("[proxy-body]", req.url, buffer.toString().slice(0, 300));
    res.writeHead(upstream.status, {
      "content-type": upstream.headers.get("content-type") ?? "application/json",
    }).end(buffer);
    return;
  }
  const file = path.join(dist, req.url === "/" ? "smoke.html" : req.url.split("?")[0]);
  if (!existsSync(file)) {
    res.writeHead(404).end();
    return;
  }
  const type = file.endsWith(".js")
    ? "text/javascript"
    : file.endsWith(".wasm")
      ? "application/wasm"
      : "text/html";
  res.writeHead(200, { "content-type": type }).end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const staticPort = server.address().port;

// 5. Real browser run.
const { chromium } = await import("@playwright/test");
const browser = await chromium.launch();
let verdict = "SMOKE FAIL: no verdict produced";
const consoleLines = [];
try {
  const page = await browser.newPage();
  page.on("console", (message) => {
    consoleLines.push(`${message.type()}: ${message.text()}`);
  });
  page.on("pageerror", (error) => {
    consoleLines.push(`pageerror: ${error.message}`);
    console.error("[pageerror]", error.message);
  });
  await page.goto(`http://127.0.0.1:${staticPort}/smoke.html`, {
    waitUntil: "load",
  });
  await page.waitForFunction(() => window.__SMOKE__ !== undefined, null, {
    timeout: 300000,
  });
  verdict = await page.evaluate(() => window.__SMOKE__);
  if (verdict.startsWith("SMOKE PASS")) {
    // Offline shell probe (CHG-166): register the product service worker,
    // let it cache the shell and bundle as the pages load, then reload
    // fully offline — the wasm bundle must still run.
    try {
      console.log("[probe] index");
      await page.goto(`http://127.0.0.1:${staticPort}/index.html`, {
        waitUntil: "load",
      });
      console.log("[probe] sw-ready");
      await Promise.race([
        page.evaluate(() => navigator.serviceWorker.ready.then(() => "ready")),
        new Promise((_, reject) =>
          setTimeout(() => reject(new Error("sw-ready 20s timeout")), 20000),
        ),
      ]);
      console.log("[probe] cache online");
      await page.goto(`http://127.0.0.1:${staticPort}/offline.html`, {
        waitUntil: "load",
      });
      await page.waitForFunction(() => window.__OFFLINE__ !== undefined, null, {
        timeout: 60000,
      });
      console.log("[probe] offline reload");
      await page.context().setOffline(true);
      await page.goto(`http://127.0.0.1:${staticPort}/offline.html`, {
        waitUntil: "load",
      });
      await page.waitForFunction(() => window.__OFFLINE__ === "PONG", null, {
        timeout: 60000,
      });
      verdict += " offline=PONG";
    } catch (error) {
      verdict += ` offline=FAIL: ${error.message}; console=${JSON.stringify(consoleLines.slice(-8))}`;
      console.error("[probe]", error.message);
    }
    await page.context().setOffline(false);
  }
} catch (error) {
  const stage = await Promise.race([
    page.evaluate(() => window.__STAGE__ ?? "no-stage"),
    new Promise((resolve) => setTimeout(() => resolve("evaluate-hung"), 5000)),
  ]);
  verdict = `SMOKE FAIL: ${error.message}; stage=${stage}; console=${JSON.stringify(consoleLines)}`;
  console.error(verdict);
} finally {
  await browser.close();
  server.close();
  kernel.kill();
}

console.log(verdict);
if (!verdict.startsWith("SMOKE PASS") || verdict.includes("offline=FAIL")) {
  process.exitCode = 1;
}

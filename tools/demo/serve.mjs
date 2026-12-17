// A local demo server (SUI-SPEC-M-DEMO): runs a SafeUI app in your own browser, with a small panel that plays the part of
// the environment (what the server answers, how slow it is, online/offline, your role). No dependencies, no build step:
// the library and the app are served module by module, with the TypeScript types stripped.
//
//   node --experimental-strip-types tools/demo/serve.mjs [app.ts] [port]
//   default app: examples/apps3/showcase.ts, port 5173
import { createServer } from "node:http";
import { stripTypeScriptTypes } from "node:module";
import { readFileSync, existsSync } from "node:fs";
import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const appFile = resolve(process.argv[2] ?? join(root, "examples/apps3/showcase.ts"));
const port = Number(process.argv[3] ?? 5173);
const strip = (src) => stripTypeScriptTypes(src, { mode: "strip" });

const PAGE = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>SafeUI demo</title>
<style>
  body { margin: 0; font: 14px system-ui, sans-serif; background: #eef0f2; color: #202124; display: flex; gap: 24px; justify-content: center; align-items: flex-start; padding: 24px; flex-wrap: wrap; }
  #phone { width: 360px; min-height: 640px; background: #fff; box-shadow: 0 2px 12px rgba(0,0,0,.2); position: relative; }
  #panel { width: 300px; background: #fff; padding: 16px; box-shadow: 0 2px 12px rgba(0,0,0,.12); }
  #panel h2 { margin: 0 0 8px; font-size: 15px; } #panel label { display: block; margin: 10px 0 2px; font-weight: 600; }
  #panel select, #panel button { width: 100%; padding: 6px; font: inherit; } #log { margin-top: 12px; font: 12px monospace; white-space: pre-wrap; color: #5f6368; max-height: 220px; overflow: auto; }
  small { color: #5f6368; }
</style></head><body>
<div id="phone"><div id="app"></div></div>
<div id="panel">
  <h2>You are the environment</h2>
  <small>The app asks a pretend server; you decide the answer.</small>
  <label for="answer">The server answers</label>
  <select id="answer">
    <option value="ok">200 products</option><option value="empty">200 empty list</option>
    <option value="error.unauthorized">401 session expired</option><option value="error.network">503 unavailable</option>
    <option value="timeout">never answers (timeout)</option>
  </select>
  <label for="delay">after</label>
  <select id="delay"><option value="300">0.3 s</option><option value="1500">1.5 s</option><option value="4000">4 s</option></select>
  <label for="online">Network</label>
  <select id="online"><option>online</option><option>offline</option></select>
  <label for="role">Your role</label>
  <select id="role"><option>guest</option><option>member</option><option>admin</option></select>
  <label>Address</label><div id="url" style="font-family:monospace"></div>
  <label>State</label><div id="state" style="font-family:monospace"></div>
  <div id="log"></div>
</div>
<script type="module">
  const ui = await import("/lib/index.ts");
  const src = await (await fetch("/app.js")).text();
  const registry = [];
  const env = { ...ui, machine: (m) => (registry.push(m), m) };
  const names = Object.keys(env);
  new Function(...names, "(function () {\\n" + src + "\\n})();")(...names.map((n) => env[n]));
  const m = registry[0];
  const $ = (id) => document.getElementById(id);
  const log = (s) => { $("log").textContent = s + "\\n" + $("log").textContent; };
  let app;
  const show = () => { if (!app) return; $("state").textContent = app.state(); $("url").textContent = location.pathname; };
  const ports = {
    setTimer: (fn, ms) => setTimeout(fn, ms), clearTimer: (h) => clearTimeout(h),
    navigate: (u) => { if (location.pathname !== u) history.pushState({}, "", u); show(); },
    setTitle: (t) => { document.title = t + " · SafeUI demo"; },
    focus: (id) => { const el = document.querySelector('[data-safeui-id="' + id + '"]'); if (el) el.focus(); },
    copy: (text) => { navigator.clipboard?.writeText(text).catch(() => {}); log("copied: " + text); },
    request: (resource, event, seq) => {
      const outcome = $("answer").value;
      log("request " + resource + " #" + seq + " -> will answer " + outcome);
      if (outcome === "timeout") return;
      setTimeout(() => { app.respond(resource, outcome, outcome === "ok" ? { products: 3 } : outcome === "empty" ? { products: 0 } : {}, seq); show(); log("answer " + outcome + " #" + seq); }, Number($("delay").value));
    },
  };
  const driver = ui.domDriver(m, $("app"), () => app);
  const wrapped = { mount: (s, c) => { driver.mount(s, c); show(); }, update: (c, ch) => { driver.update(c, ch); show(); } };
  app = ui.createApp(m, wrapped, ports, location.pathname);
  show();
  for (const k of ["online", "role"]) $(k).addEventListener("change", () => { app.environment(k, $(k).value); show(); log(k + " = " + $(k).value); });
  addEventListener("popstate", () => { app.go(location.pathname); show(); });
  show();
</script></body></html>`;

const server = createServer((req, res) => {
  const path = new URL(req.url, "http://x").pathname;
  const send = (type, body) => (res.writeHead(200, { "content-type": type, "cache-control": "no-store" }), res.end(body));
  if (path === "/app.js") return send("text/javascript", strip(readFileSync(appFile, "utf8")));
  if (path.startsWith("/lib/")) {
    const f = resolve(root, "packages/ui/src", "." + path.slice(4));
    if (f.startsWith(resolve(root, "packages/ui/src")) && existsSync(f)) return send("text/javascript", strip(readFileSync(f, "utf8")));
    res.writeHead(404).end("not found");
    return;
  }
  // every other path is the app (client-side routes): the page itself
  send("text/html; charset=utf-8", PAGE);
});
server.listen(port, "127.0.0.1", () => console.log(`SafeUI demo of ${appFile}\nopen http://localhost:${port}/   (Ctrl+C to stop)`));

const fs = require("fs"), vm = require("vm");
const ref = JSON.parse(vm.runInNewContext(fs.readFileSync("conf.js", "utf8")));
const load = (f) => { try { return JSON.parse(fs.readFileSync(f, "utf8")); } catch (e) { return null; } };
for (const [n, f] of [["quickjs", "q.json"], ["boa", "b.json"]]) {
  const r = load(f);
  if (!r) { console.log(n, "FAILED to run:", fs.readFileSync(f, "utf8").slice(0, 200)); continue; }
  const diff = [];
  ref.forEach(([k, v], i) => { const o = r[i]; if (!o || o[1] !== v) diff.push(k + ": node=" + v + " | " + n + "=" + (o && o[1])); });
  console.log(n, "differs from Node on", diff.length, "of", ref.length);
  diff.forEach((d) => console.log("  ", d.slice(0, 190)));
}

import vm from "node:vm"; import { readFileSync } from "node:fs";
const script = readFileSync("src/script.js", "utf8");
function run() {
  const sb = vm.createContext(Object.create(null), { codeGeneration: { strings: false, wasm: false } });
  vm.runInContext("delete globalThis.Date; Math.random = undefined;", sb);
  return vm.runInContext(script, sb, { timeout: 1000 });
}
const a = run(), b = run();
console.log("deterministic=" + (a === b), "len=" + a.length, a.slice(-70));
let t = performance.now(); for (let i = 0; i < 500; i++) run(); const dt = performance.now() - t;
console.log(`fresh vm context x500: ${dt.toFixed(0)}ms (${(dt/500).toFixed(2)}ms/run)`);
try { vm.runInContext("while(true){}", vm.createContext({}), { timeout: 50 }); } catch (e) { console.log("infinite loop interrupted:", e.code); }

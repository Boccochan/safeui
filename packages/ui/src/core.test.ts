import { test } from "node:test";
import assert from "node:assert/strict";
import { button, color, input, duplicateIds, machine, reachable, renderToHtml, row, space, stack, text, transition } from "./index.ts";

const tree = stack({
  id: "root",
  gap: space(2),
  children: [text({ id: "t", content: "a<b", color: color("primary") }), button({ id: "b", label: "Go", onPress: "go" })],
});

test("SUI-SPEC-UI-VIEW: duplicate ids are reported sorted", () => {
  assert.deepEqual(duplicateIds(tree), []);
  const dup = stack({ id: "x", gap: space(0), children: [text({ id: "x", content: "" })] });
  assert.deepEqual(duplicateIds(dup), ["x"]);
});

const m = machine<"idle" | "open" | "orphan", "go" | "close">({
  id: "m",
  initial: "idle",
  states: {
    idle: { view: tree, on: { go: "open" } },
    open: { view: tree, on: { close: "idle" } },
    orphan: { view: tree, on: {} },
  },
});

test("SUI-SPEC-UI-MACHINE: transitions are pure and unknown events are no-ops", () => {
  assert.equal(transition(m, "idle", "go"), "open");
  assert.equal(transition(m, "idle", "close"), "idle");
});

test("SUI-SPEC-UI-MACHINE: unreachable states are detectable", () => {
  assert.deepEqual(reachable(m), ["idle", "open"]);
});

test("SUI-SPEC-UI-RENDER: output is deterministic, escaped and carries stable ids", () => {
  const html = renderToHtml(tree);
  assert.equal(html, renderToHtml(tree));
  assert.match(html, /data-safeui-id="root"/);
  assert.match(html, /a&lt;b/);
  assert.match(html, /gap:8px/);
});

test("SUI-SPEC-UI-RENDER: layers render with a layer name and fixed placement", async () => {
  const { layer } = await import("./index.ts");
  const l = layer({ id: "n", layer: "toast", place: "bottom-end", width: 200, height: 60, children: [] });
  const html = renderToHtml(l);
  assert.match(html, /data-safeui-layer="toast"/);
  assert.match(html, /bottom:16px;right:16px/);
  assert.deepEqual(duplicateIds(l), []);
});

test("SUI-SPEC-M-LAYOUT: wide characters occupy two cells", async () => {
  const { cells } = await import("./render.ts");
  assert.equal(cells("Order"), 5);
  assert.equal(cells("注文"), 4);
});

test("SUI-SPEC-M-AFTER: timeouts count as transitions for reachability", () => {
  const t = machine<"a" | "b", "go">({
    id: "t",
    initial: "a",
    states: {
      a: { view: tree, on: {}, after: { ms: 100, to: "b" } },
      b: { view: tree, on: {} },
    },
  });
  assert.deepEqual(reachable(t), ["a", "b"]);
});

test("SUI-SPEC-UI-RENDER: row, input and layer boxes render with fixed geometry and theme colours", async () => {
  const { row, input, layer, defaultTheme } = await import("./index.ts");
  const r = row({ id: "r", gap: space(2), children: [text({ id: "a", content: "ab" }), input({ id: "i", cols: 10, placeholder: "p", onInput: "edit" })] });
  const html = renderToHtml(r);
  assert.match(html, /flex-direction:row/);
  assert.match(html, /width:96px/); // 8*10 + 16
  assert.match(html, /data-safeui-on-input="edit"/);
  const l = layer({ id: "l", layer: "modal", place: "center", padding: space(4), gap: space(2), background: color("primary"), scrim: true, children: [] });
  const lh = renderToHtml(l, { ...defaultTheme, primary: "#123456" });
  assert.match(lh, /data-safeui-scrim/);
  assert.match(lh, /background:#123456/);
  assert.match(lh, /padding:16px/);
  assert.match(lh, /width:max-content/);
  assert.deepEqual(duplicateIds(r), []);
});

test("SUI-SPEC-M-BIND: bound inputs show context values; applyInput is pure", async () => {
  const { input, initialContext, applyInput } = await import("./index.ts");
  const m = machine<"a", "x">({ id: "m", initial: "a", context: { name: "Ada" }, states: { a: { view: tree, on: {} } } });
  const ctx = initialContext(m);
  const html = renderToHtml(input({ id: "n", bind: "name" }), undefined, ctx);
  assert.match(html, /data-safeui-bind="name"/);
  assert.match(html, /value="Ada"/);
  const next = applyInput(ctx, "name", "Bo<b>");
  assert.equal(ctx.name, "Ada");
  assert.match(renderToHtml(input({ id: "n", bind: "name" }), undefined, next), /value="Bo&lt;b&gt;"/);
});

test("SUI-SPEC-M-WHEN: nodes with a false condition are not rendered", () => {
  const t = text({ id: "req", content: "Required", when: { key: "email", is: "empty" } });
  assert.match(renderToHtml(t, undefined, { email: "" }), /data-safeui-id="req"/);
  assert.equal(renderToHtml(t, undefined, { email: "a@b" }), "");
  assert.equal(renderToHtml(t, undefined, {}), renderToHtml(t, undefined, { email: "" }));
});

test("SUI-SPEC-M-TYPO: variants set fixed cell width, line height and weight; wrap uses a free-height box", () => {
  const h = renderToHtml(text({ id: "h", content: "Hi", variant: "heading" }));
  assert.match(h, /width:22px/);
  assert.match(h, /height:28px/);
  assert.match(h, /font:700 18px\/28px/);
  const w = renderToHtml(text({ id: "w", content: "long text here", cols: 10, wrap: true }));
  assert.match(w, /width:80px/);
  assert.match(w, /height:auto/);
  assert.match(w, /white-space:normal/);
});

test("SUI-SPEC-UI-BORDER: border draws an inset ring and radius rounds corners without changing size", async () => {
  const { radius } = await import("./index.ts");
  const s = stack({ id: "p", gap: space(1), padding: space(4), border: color("primary"), radius: radius(2), children: [] });
  const html = renderToHtml(s, { primary: "#123456" });
  assert.match(html, /box-shadow:inset 0 0 0 1px #123456/);
  assert.match(html, /border-radius:8px/);
  assert.match(html, /padding:16px/);
  assert.match(renderToHtml(button({ id: "b", label: "Go", onPress: "x", radius: radius(1) })), /border-radius:4px/);
});

test("SUI-SPEC-M-ALIGN: text align renders text-align inside the cols box without changing its size", () => {
  const end = renderToHtml(text({ id: "n", content: "12", cols: 6, align: "end" }));
  const plain = renderToHtml(text({ id: "n", content: "12", cols: 6 }));
  assert.match(end, /text-align:right/);
  assert.doesNotMatch(plain, /text-align/);
  assert.match(end, /width:48px/);
});


test("SUI-SPEC-M-FILL: fill and justify render as stretch/flex rules", () => {
  const r = row({ id: "r", fill: true, justify: "between", gap: space(2), children: [row({ id: "c", fill: true, gap: space(0), children: [] })] });
  const html = renderToHtml(r);
  assert.match(html, /width:100%/);
  assert.match(html, /justify-content:space-between/);
  assert.match(html, /flex:1 1 0/);
});

test("SUI-SPEC-M-ANCHOR: nodes are anchors and an anchored layer uses CSS anchor positioning", async () => {
  const { layer, button } = await import("./index.ts");
  const html = renderToHtml(stack({ id: "r", gap: space(0), children: [button({ id: "more", label: "More", onPress: "open" }), layer({ id: "menu", layer: "dropdown", anchor: "more", side: "bottom-end", children: [] })] }));
  assert.match(html, /anchor-name:--safeui-more/);
  assert.match(html, /position-anchor:--safeui-more;top:calc\(anchor\(bottom\) \+ 4px\);right:anchor\(right\)/);
});

test("SUI-SPEC-M-WHEN-VALUES: whenHolds evaluates length and comparison conditions", async () => {
  const { whenHolds } = await import("./index.ts");
  const ctx = { pw: "abc", pw2: "abd" };
  assert.equal(whenHolds({ key: "pw", is: "shorterThan", n: 8 }, ctx), true);
  assert.equal(whenHolds({ key: "pw", is: "shorterThan", n: 3 }, ctx), false);
  assert.equal(whenHolds({ key: "pw2", is: "differs", from: "pw" }, ctx), true);
  assert.equal(whenHolds({ key: "pw2", is: "same", from: "pw" }, { pw: "a", pw2: "a" }), true);
  const html = renderToHtml(text({ id: "m", content: "no", when: { key: "pw2", is: "differs", from: "pw" } }), undefined, { pw: "a", pw2: "a" });
  assert.equal(html, "");
});

test("SUI-SPEC-M-TOGGLE: toggle renders a switch reflecting context and applyToggle flips it", async () => {
  const { toggle, applyToggle } = await import("./index.ts");
  const t = toggle({ id: "t", label: "Email me", bind: "email", onToggle: "flip" });
  assert.match(renderToHtml(t, undefined, { email: "on" }), /aria-checked="true"/);
  assert.match(renderToHtml(t, undefined, { email: "" }), /aria-checked="false"/);
  assert.match(renderToHtml(t), /width:92px/); // 28 + 8 * 8
  assert.deepEqual(applyToggle({ email: "" }, "email"), { email: "on" });
  assert.deepEqual(applyToggle({ email: "on" }, "email"), { email: "" });
});

test("SUI-SPEC-M-SELECT: select renders the option equal to the context value as selected", async () => {
  const { select } = await import("./index.ts");
  const s = select({ id: "p", options: ["Free", "Pro"], bind: "plan", onSelect: "pick" });
  const html = renderToHtml(s, undefined, { plan: "Pro" });
  assert.match(html, /aria-checked="true"[^>]*data-safeui-option="Pro"/);
  assert.match(html, /aria-checked="false"[^>]*data-safeui-option="Free"/);
  assert.match(html, /width:120px/); // Free: 8*4+32=64, Pro: 8*3+32=56
});

test("SUI-SPEC-M-PROGRESS: progress fills value/max of a fixed-width track", async () => {
  const { progress } = await import("./index.ts");
  const html = renderToHtml(progress({ id: "b", value: 5, max: 10, cols: 10 }));
  assert.match(html, /role="progressbar"/);
  assert.match(html, /width:80px;height:12px;background/); // track
  assert.match(html, /width:40px;height:12px/); // half filled
});

test("SUI-SPEC-M-INT-CONTEXT: applyEvent clamps int updates and progress follows the bound value", async () => {
  const { int, applyEvent, initialContext, progress } = await import("./index.ts");
  const m = machine({
    id: "s",
    initial: "a",
    context: { step: int({ value: 4, min: 0, max: 5 }), name: "x" },
    states: {
      a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { next: { to: "a", set: { step: "+1" } }, back: { to: "a", set: { step: "-9" } }, zero: { to: "a", set: { step: 0 } }, plain: "a" } },
    },
  });
  const c0 = initialContext(m);
  assert.deepEqual(c0, { step: "4", name: "x" });
  const c1 = applyEvent(m, "a", c0, "next").ctx;
  assert.equal(c1.step, "5");
  assert.equal(applyEvent(m, "a", c1, "next").ctx.step, "5", "clamped at max");
  assert.equal(applyEvent(m, "a", c1, "back").ctx.step, "0", "clamped at min");
  assert.equal(applyEvent(m, "a", c1, "zero").ctx.step, "0");
  assert.equal(applyEvent(m, "a", c0, "plain").ctx, c0);
  assert.deepEqual(reachable(m), ["a"]);
  const bar = progress({ id: "b", bind: "step", max: 5, cols: 10 });
  assert.match(renderToHtml(bar, undefined, { step: "5" }), /aria-valuenow="5"[^>]*>.*width:80px;height:12px;background/);
  assert.match(renderToHtml(bar, undefined, { step: "0" }), /width:0px;height:12px/);
});

test("SUI-SPEC-M-INT-TEXT: val parts resolve against the context", async () => {
  const { val, resolveText } = await import("./index.ts");
  const parts = ["Total: $", val({ key: "qty", times: 12, plus: 1 })];
  assert.equal(resolveText(parts, { qty: "3" }), "Total: $37");
  assert.equal(resolveText("plain", {}), "plain");
  const html = renderToHtml(text({ id: "t", content: parts, cols: 11 }), undefined, { qty: "9" });
  assert.match(html, />Total: \$109</);
});

test("SUI-SPEC-M-INT-WHEN: whenHolds compares ints numerically", async () => {
  const { whenHolds } = await import("./index.ts");
  assert.equal(whenHolds({ key: "q", is: "atLeast", n: 1 }, { q: "0" }), false);
  assert.equal(whenHolds({ key: "q", is: "atLeast", n: 1 }, { q: "10" }), true, "numeric, not string, comparison");
  assert.equal(whenHolds({ key: "q", is: "atMost", n: 0 }, { q: "0" }), true);
  assert.equal(whenHolds({ key: "q", is: "atMost", n: 0 }, { q: "1" }), false);
});

test("SUI-SPEC-M-WHEN-EQUALS: whenHolds compares the value exactly", async () => {
  const { whenHolds } = await import("./index.ts");
  assert.equal(whenHolds({ key: "tab", is: "equals", value: "Open" }, { tab: "Open" }), true);
  assert.equal(whenHolds({ key: "tab", is: "equals", value: "Open" }, { tab: "open" }), false);
  assert.equal(whenHolds({ key: "tab", is: "notEquals", value: "Open" }, { tab: "Done" }), true);
});

test("SUI-SPEC-M-EVENT-ARG: applyEvent stores the pressed button's arg and the arg is rendered", async () => {
  const { int, applyEvent, button } = await import("./index.ts");
  const m = machine({
    id: "k",
    initial: "a",
    context: { last: int({ value: 0, min: 0, max: 9 }) },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { press: { to: "a", set: { last: "$arg" } } } } },
  });
  assert.equal(applyEvent(m, "a", { last: "0" }, "press", 7).ctx.last, "7");
  assert.equal(applyEvent(m, "a", { last: "0" }, "press", 42).ctx.last, "9", "clamped");
  assert.match(renderToHtml(button({ id: "k3", label: "3", onPress: "press", arg: 3 })), /data-safeui-arg="3"/);
});

test("SUI-SPEC-M-CHOICE: applyEvent sets an option or the arg, ignores non-options, text shows the option", async () => {
  const { choice, applyEvent, initialContext, val, resolveText } = await import("./index.ts");
  const m = machine({
    id: "c",
    initial: "a",
    context: { day: choice({ value: "Mon", options: ["Mon", "Fri"] }) },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { pick: { to: "a", set: { day: "$arg" } }, reset: { to: "a", set: { day: "Mon" } } } } },
  });
  assert.deepEqual(initialContext(m), { day: "Mon" });
  assert.equal(applyEvent(m, "a", { day: "Mon" }, "pick", "Fri").ctx.day, "Fri");
  assert.equal(applyEvent(m, "a", { day: "Fri" }, "pick", "Sun").ctx.day, "Fri", "not an option: ignored");
  assert.equal(applyEvent(m, "a", { day: "Fri" }, "reset").ctx.day, "Mon");
  assert.equal(resolveText(["Day: ", val({ key: "day" })], { day: "Fri" }), "Day: Fri");
});

test("SUI-SPEC-M-VAL-SUM: resolveText sums int terms and counts keys", async () => {
  const { val, resolveText } = await import("./index.ts");
  const ctx = { beans: "2", tea: "3", a: "", b: "on", c: "" };
  assert.equal(resolveText(["Total $", val({ terms: [{ key: "beans", times: 12 }, { key: "tea", times: 8 }] })], ctx), "Total $48");
  assert.equal(resolveText([val({ count: ["a", "b", "c"], is: "empty" }), " left"], ctx), "2 left");
  assert.equal(resolveText([val({ count: ["a", "b", "c"] })], ctx), "1");
});

test("SUI-SPEC-M-COMPACT: compact buttons render narrower and shorter", async () => {
  const { button } = await import("./index.ts");
  const compact = renderToHtml(button({ id: "d", label: "21", onPress: "pick", size: "compact" }));
  assert.match(compact, /width:32px;height:32px/);
  assert.match(renderToHtml(button({ id: "d", label: "21", onPress: "pick" })), /width:48px;height:40px/);
});

test("SUI-SPEC-M-FILL-HEIGHT: a fillHeight stack renders as tall as the viewport with vertical justify", () => {
  const html = renderToHtml(stack({ id: "r", fill: true, fillHeight: true, justify: "between", gap: space(0), children: [] }));
  assert.match(html, /height:100vh/);
  assert.match(html, /justify-content:space-between/);
});

test("SUI-SPEC-M-WHEN-LOGIC: all/any/not, int comparison and numeric input", async () => {
  const { whenHolds, applyIntInput, int } = await import("./index.ts");
  const ctx = { amount: "50", balance: "40", to: "bob" };
  const over = { key: "amount", is: "above", than: "balance" } as const;
  assert.equal(whenHolds(over, ctx), true);
  assert.equal(whenHolds({ all: [over, { key: "to", is: "nonempty" }] }, ctx), true);
  assert.equal(whenHolds({ all: [over, { key: "to", is: "empty" }] }, ctx), false);
  assert.equal(whenHolds({ any: [{ key: "to", is: "empty" }, over] }, ctx), true);
  assert.equal(whenHolds({ not: over }, ctx), false);
  assert.equal(whenHolds({ key: "amount", is: "notAbove", than: "balance" }, { amount: "40", balance: "40" }), true);
  const m = machine({ id: "n", initial: "a", context: { amount: int({ value: 0, min: 0, max: 100 }) }, states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} } } });
  assert.equal(applyIntInput(m, { amount: "0" }, "amount", "250").amount, "100", "clamped");
  assert.equal(applyIntInput(m, { amount: "7" }, "amount", "12").amount, "12");
  assert.equal(applyIntInput(m, { amount: "7" }, "amount", "abc").amount, "7", "non-digits keep the value");
  assert.equal(applyIntInput(m, { amount: "7" }, "amount", "").amount, "7");
});

test("SUI-SPEC-M-AFTER-SET: applyAfter counts down and clamps", async () => {
  const { int, applyAfter, initialContext } = await import("./index.ts");
  const m = machine({
    id: "t",
    initial: "run",
    context: { secs: int({ value: 2, min: 0, max: 10 }) },
    states: { run: { view: stack({ id: "r", gap: space(0), children: [] }), on: {}, after: { ms: 1000, to: "run", set: { secs: "-1" } } } },
  });
  let c = initialContext(m);
  c = applyAfter(m, "run", c).ctx;
  assert.equal(c.secs, "1");
  c = applyAfter(m, "run", c).ctx;
  c = applyAfter(m, "run", c).ctx;
  assert.equal(c.secs, "0", "clamped at min");
  assert.equal(applyAfter(m, "run", c).state, "run");
});

test("SUI-SPEC-M-GUARDS: the first holding branch decides the state and the update", async () => {
  const { int, choice, applyEvent, applyAfter, transition, initialContext } = await import("./index.ts");
  const m = machine({
    id: "q",
    initial: "ask",
    context: { score: int({ value: 0, min: 0, max: 3 }), secs: int({ value: 1, min: 0, max: 3 }), picked: choice({ value: "none", options: ["none", "Paris", "Rome"] }) },
    states: {
      ask: {
        view: stack({ id: "r", gap: space(0), children: [] }),
        on: { answer: [{ if: { key: "picked", is: "equals", value: "Paris" }, to: "right", set: { score: "+1" } }, { to: "wrong" }] },
        after: { ms: 1000, branches: [{ if: { key: "secs", is: "atLeast", n: 1 }, to: "ask", set: { secs: "-1" } }, { to: "wrong" }] },
      },
      right: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} },
      wrong: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} },
    },
  });
  const c0 = initialContext(m);
  assert.equal(applyEvent(m, "ask", { ...c0, picked: "Paris" }, "answer").state, "right");
  assert.equal(applyEvent(m, "ask", { ...c0, picked: "Paris" }, "answer").ctx.score, "1");
  assert.equal(applyEvent(m, "ask", { ...c0, picked: "Rome" }, "answer").state, "wrong");
  assert.equal(applyEvent(m, "ask", { ...c0, picked: "Rome" }, "answer").ctx.score, "0");
  const t1 = applyAfter(m, "ask", c0);
  assert.deepEqual([t1.state, t1.ctx.secs], ["ask", "0"]);
  assert.equal(applyAfter(m, "ask", t1.ctx).state, "wrong", "stops at zero");
  assert.equal(transition(m, "ask", "answer"), "wrong", "no context: default branch");
  assert.deepEqual(reachable(m), ["ask", "right", "wrong"]);
});

test("SUI-SPEC-M-VAL-MAP: resolveText looks up options and converts with div", async () => {
  const { val, resolveText } = await import("./index.ts");
  assert.equal(resolveText([val({ key: "open", map: { m1: "Lunch", m2: "PR" } })], { open: "m2" }), "PR");
  const f = [val({ key: "temp", times: 9, div: 5, plus: 32 }), " F"];
  assert.equal(resolveText(f, { temp: "21" }), "70 F");
  assert.equal(resolveText(f, { temp: "0" }), "32 F");
  assert.equal(resolveText(f, { temp: "-5" }), "23 F");
  assert.equal(resolveText(f, { temp: "45" }), "113 F");
});

test("SUI-SPEC-M-IMAGE: image renders an img from the theme asset, a neutral box otherwise; icons are labelled svgs", async () => {
  const { image, icon, defaultTheme } = await import("./index.ts");
  const img = image({ id: "p", asset: "photo-1", alt: "A <beach>", width: 96, height: 64 });
  const withAsset = renderToHtml(img, { ...defaultTheme, "asset:photo-1": "./a.svg" });
  assert.match(withAsset, /<img [^>]*src="\.\/a\.svg"[^>]*alt="A &lt;beach&gt;"[^>]*width:96px;height:64px/);
  assert.match(renderToHtml(img), /role="img" aria-label="A &lt;beach&gt;"/);
  const i = renderToHtml(icon({ id: "i", name: "search", label: "Search" }));
  assert.match(i, /<svg [^>]*aria-label="Search"[^>]*width="24" height="24"/);
});

test("SUI-SPEC-M-GUARD-ARG: a guard sees the pressed button's arg", async () => {
  const { int, applyEvent } = await import("./index.ts");
  const m = machine({
    id: "q",
    initial: "ask",
    context: { score: int({ value: 0, min: 0, max: 3 }) },
    states: {
      ask: { view: stack({ id: "r", gap: space(0), children: [] }), on: { answer: [{ if: { key: "$arg", is: "equals", value: "Paris" }, to: "right", set: { score: "+1" } }, { to: "wrong" }] } },
      right: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} },
      wrong: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} },
    },
  });
  assert.equal(applyEvent(m, "ask", { score: "0" }, "answer", "Paris").state, "right");
  assert.equal(applyEvent(m, "ask", { score: "0" }, "answer", "Paris").ctx.score, "1");
  assert.equal(applyEvent(m, "ask", { score: "0" }, "answer", "Rome").state, "wrong");
});

test("SUI-SPEC-M-SET-STRING: applyEvent clears a string key and stores the arg", async () => {
  const { applyEvent } = await import("./index.ts");
  const m = machine({
    id: "c",
    initial: "a",
    context: { draft: "", power: "on" },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { send: { to: "a", set: { draft: "" } }, mute: { to: "a", set: { power: "$arg" } } } } },
  });
  assert.equal(applyEvent(m, "a", { draft: "hello", power: "on" }, "send").ctx.draft, "");
  assert.equal(applyEvent(m, "a", { draft: "", power: "on" }, "mute", "off").ctx.power, "off");
});

test("SUI-SPEC-M-BUTTON-LABEL: a button label resolves against the context in a fixed box", async () => {
  const { button, val } = await import("./index.ts");
  const b = button({ id: "b", label: [val({ key: "dark", map: { off: "Off", on: "On" } })], cols: 3, onPress: "t" });
  const on = renderToHtml(b, undefined, { dark: "on" });
  assert.match(on, />On<\/button>/);
  assert.match(on, /width:56px;height:40px/);
  assert.match(renderToHtml(b, undefined, { dark: "off" }), />Off<\/button>/);
});

test("SUI-SPEC-M-TEXT-BOUND: a bounded text rejects values longer than maxLen at run time", async () => {
  const { t, applyEvent, initialContext } = await import("./index.ts");
  const m = machine({
    id: "s",
    initial: "a",
    context: { name: t.text({ value: "ann", maxLen: 4 }) },
    states: {
      a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { ok: { to: "a", set: { name: "bob" } }, far: { to: "a", set: { name: "toolong" } } } },
    },
  });
  const c0 = initialContext(m);
  assert.equal(c0.name, "ann");
  assert.equal(applyEvent(m, "a", c0, "ok").ctx.name, "bob");
  assert.equal(applyEvent(m, "a", c0, "far").ctx.name, "ann", "the over-long assignment is rejected");
});

test("SUI-SPEC-M-FN: fn wraps a pure function for the checker", async () => {
  const { fn } = await import("./index.ts");
  const inc = fn((n: number) => Math.min(9, n + 1));
  assert.equal(inc.kind, "fn");
  assert.equal(inc.run(9), 9);
});

test("SUI-SPEC-M-FN-SET: a set function updates an int and out-of-range results are rejected", async () => {
  const { t, fn, applyEvent, initialContext } = await import("./index.ts");
  const m = machine({
    id: "s",
    initial: "a",
    context: { n: t.int({ value: 8, min: 0, max: 9 }) },
    states: {
      a: {
        view: stack({ id: "r", gap: space(0), children: [] }),
        on: { good: { to: "a", set: { n: fn((cur: number) => cur + 1) } }, wild: { to: "a", set: { n: fn((cur: number) => cur * 100) } } },
      },
    },
  });
  const c0 = initialContext(m);
  const c1 = applyEvent(m, "a", c0, "good").ctx;
  assert.equal(c1.n, "9");
  assert.equal(applyEvent(m, "a", c1, "good").ctx.n, "9", "10 is outside 0..9: rejected");
  assert.equal(applyEvent(m, "a", c0, "wild").ctx.n, "8");
});

test("SUI-SPEC-M-DERIVED: derived keys are computed initially and after every event", async () => {
  const { t, fn, applyEvent, initialContext } = await import("./index.ts");
  const m = machine({
    id: "s",
    initial: "a",
    context: { qty: t.int({ value: 4, min: 0, max: 9 }) },
    derived: { level: t.derive({ from: ["qty"], options: ["low", "high"], fn: fn((c: Readonly<Record<string, string | number>>) => ((c.qty as number) < 5 ? "low" : "high")) }) },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { up: { to: "a", set: { qty: "+1" } } } } },
  });
  const c0 = initialContext(m);
  assert.equal(c0.level, "low");
  assert.equal(applyEvent(m, "a", c0, "up").ctx.level, "high");
});

test("SUI-SPEC-M-DERIVED: applyInput/applyToggle recompute derived keys when given the machine", async () => {
  const { t, fn, applyInput, applyToggle, initialContext } = await import("./index.ts");
  const m = machine({
    id: "s",
    initial: "a",
    context: { name: "", agree: "" },
    derived: { ok: t.derive({ from: ["name", "agree"], options: ["no", "yes"], fn: fn((c: Readonly<Record<string, string | number>>) => (c.name !== "" && c.agree !== "" ? "yes" : "no")) }) },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} } },
  });
  let c = initialContext(m);
  assert.equal(c.ok, "no");
  c = applyInput(c, "name", "ann", m);
  assert.equal(c.ok, "no");
  c = applyToggle(c, "agree", m);
  assert.equal(c.ok, "yes");
});

test("SUI-SPEC-M-BOUNDARY: input values are validated against the declared schema", async () => {
  const { t, fn, applyInput, acceptValue, initialContext } = await import("./index.ts");
  const m = machine({
    id: "s",
    initial: "a",
    context: {
      name: t.text({ value: "", maxLen: 5 }),
      room: t.choice({ value: "single", options: ["single", "double"] }),
      qty: t.int({ value: 1, min: 1, max: 9 }),
      free: "",
    },
    derived: { ok: t.derive({ from: ["name"], options: ["no", "yes"], fn: fn((c: Readonly<Record<string, string | number>>) => (c.name === "" ? "no" : "yes")) }) },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} } },
  });
  const c0 = initialContext(m);
  assert.equal(applyInput(c0, "name", "abcdefgh", m).name, "abcde", "text is cut to maxLen");
  assert.equal(applyInput(c0, "room", "suite", m), c0, "a value outside the options is rejected");
  assert.equal(applyInput(c0, "room", "double", m).room, "double");
  assert.equal(applyInput(c0, "qty", "99", m).qty, "9", "ints are clamped");
  assert.equal(applyInput(c0, "qty", "abc", m), c0, "non-numbers are rejected");
  assert.equal(applyInput(c0, "ok", "yes", m), c0, "a derived key cannot be written");
  assert.equal(acceptValue(m, "free", "anything"), "anything");
  assert.equal(applyInput(c0, "name", "ann", m).ok, "yes");
});

test("SUI-SPEC-M-RESOURCE: a resource starts idle", async () => {
  const { resource, initialContext, RESOURCE_STATES } = await import("./index.ts");
  const m = machine({ id: "s", initial: "a", resources: { todos: resource() }, states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} } } });
  assert.equal(initialContext(m).todos, "idle");
  assert.deepEqual([...RESOURCE_STATES], ["idle", "loading", "empty", "ok", "error", "timeout"]);
});

test("SUI-SPEC-M-SCROLL: a scroll stack renders a clipping viewport of the declared height", () => {
  const html = renderToHtml(
    stack({ id: "v", scroll: 100, gap: space(1), children: [text({ id: "a", content: "A" }), text({ id: "b", content: "B" })] }),
  );
  assert.match(html, /data-safeui-scroll[^>]*height:100px;overflow-y:auto/);
  assert.match(html, /data-safeui-id="a"/);
});

test("SUI-SPEC-M-LIST: list expands the template and gates each item on count", async () => {
  const { list } = await import("./index.ts");
  const v = list({ id: "l", count: "n", max: 3, gap: space(1), item: (i) => text({ id: `i${i}`, content: "x" }), empty: text({ id: "e", content: "none" }) });
  assert.deepEqual(v.children.map((c) => c.id), ["i0", "i1", "i2", "e"]);
  assert.deepEqual(v.children[1]?.when, { key: "n", is: "atLeast", n: 2 });
  assert.deepEqual(v.children[3]?.when, { key: "n", is: "atMost", n: 0 });
  assert.throws(() => list({ id: "l", count: "n", max: 0, gap: space(1), item: () => text({ id: "x", content: "" }) }));
});

test("SUI-SPEC-M-LIST: list records its count key and maximum for the checker", async () => {
  const { list } = await import("./index.ts");
  const v = list({ id: "l", count: "n", max: 2, gap: space(1), item: (i) => text({ id: `i${i}`, content: "x" }) });
  assert.equal(v.listCount, "n");
  assert.equal(v.listMax, 2);
});

test("SUI-SPEC-M-TEXT-POLICY: narrow text rejects wide characters; ellipsis is rendered", async () => {
  const { t, applyInput, initialContext } = await import("./index.ts");
  const m = machine({
    id: "s",
    initial: "a",
    context: { name: t.text({ value: "", maxLen: 4, narrow: true }) },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} } },
  });
  const c0 = initialContext(m);
  assert.equal(applyInput(c0, "name", "ab全cd", m).name, "abcd", "wide characters are dropped, then cut to maxLen");
  assert.match(renderToHtml(text({ id: "x", content: "hello", cols: 3, overflow: "ellipsis" })), /text-overflow:ellipsis/);
});

test("SUI-SPEC-M-LIST-RESOURCE: a list with a resource shows items only while it is ok", async () => {
  const { list } = await import("./index.ts");
  const v = list({ id: "l", resource: "todos", count: "n", max: 2, gap: space(1), item: (i) => text({ id: `i${i}`, content: "x" }), empty: text({ id: "e", content: "none" }) });
  assert.deepEqual(v.children[0]?.when, { all: [{ key: "todos", is: "equals", value: "ok" }, { key: "n", is: "atLeast", n: 1 }] });
  assert.deepEqual(v.children[2]?.when, { key: "todos", is: "equals", value: "empty" });
});

// --- scenarios: the run-time engine agrees with the checker's simulator on the shipped examples ---
import { readFileSync, readdirSync } from "node:fs";
import type { Machine } from "./index.ts";
import { stripTypeScriptTypes } from "node:module";
import { fileURLToPath } from "node:url";

async function machinesOf(file: string): Promise<Machine<string, string>[]> {
  const ui = await import("./index.ts");
  const registry: Machine<string, string>[] = [];
  const env: Record<string, unknown> = { ...ui, machine: (m: Machine<string, string>) => (registry.push(m), m) };
  const names = Object.keys(env);
  new Function(...names, `(function () {\n${stripTypeScriptTypes(readFileSync(file, "utf8"), { mode: "strip" })}\n})();`)(...names.map((n) => env[n]));
  return registry;
}

test("SUI-SPEC-M-SCENARIO: every scenario in examples/ passes the run-time engine too", async () => {
  const { runScenario } = await import("./index.ts");
  let ran = 0;
  for (const dir of ["screens", "apps3"].map((d) => fileURLToPath(new URL(`../../../examples/${d}/`, import.meta.url)))) {
  for (const f of readdirSync(dir).filter((x) => x.endsWith(".ts"))) {
    for (const m of await machinesOf(dir + f)) {
      for (const sc of m.scenarios ?? []) {
        const r = runScenario(m, sc);
        assert.ok(r.ok, `${f} / ${sc.name}: ${r.ok ? "" : `step ${r.step}: ${r.message}`}`);
        ran++;
      }
    }
  }
  }
  assert.ok(ran >= 7, `ran ${ran} scenarios`);
});

test("SUI-SPEC-M-SCENARIO: runScenario reports the failing step", async () => {
  const { runScenario } = await import("./index.ts");
  const m = (await machinesOf(fileURLToPath(new URL("../../../examples/screens/todo-resource.ts", import.meta.url))))[0]!;
  const bad = { name: "x", steps: [{ press: "load" }, { respond: "todos", as: "ok", with: { count: 2 } }, { expect: { visible: ["todo-2"] } }] };
  const r = runScenario(m, bad);
  assert.deepEqual(r.ok ? null : r.step, 3);
  assert.equal(runScenario(m, { name: "orphan", steps: [{ respond: "todos" }] }).ok, false);
  assert.equal(runScenario(m, { name: "unhandled", steps: [{ press: "nope" }] }).ok, false);
});

test("SUI-SPEC-M-ROUTE: printRoute and matchRoute are inverse over the declared domain", async () => {
  const { matchRoute, printRoute } = await import("./index.ts");
  const m = (await machinesOf(fileURLToPath(new URL("../../../examples/screens/routed-shop.ts", import.meta.url))))[0]!;
  const detail = m.routes![2]!;
  for (let id = 1; id <= 20; id++) {
    const url = printRoute(detail, { id: String(id) });
    assert.equal(url, `/items/${id}`);
    assert.deepEqual(matchRoute(m, url), { state: "detail", ctx: { id: String(id) }, title: "Item" });
  }
  assert.equal(matchRoute(m, "/items/007")?.state, "missing", "non-canonical integers are not accepted");
  assert.equal(matchRoute(m, "/items/21")?.state, "missing", "out of range");
  assert.deepEqual(matchRoute(m, "/shop/sale?x=1#top"), { state: "tabs", ctx: { tab: "sale" }, title: "Shop tabs" });
  assert.equal(matchRoute(m, "/nope")?.state, "missing");
  assert.deepEqual(matchRoute(m, "/"), { state: "home", ctx: {}, title: "Shop" });
});

// --- compiled client (SUI-SPEC-M-COMPILE) ---
type FakeEl = { style: Record<string, string>; textContent: string; value: string; attrs: Record<string, string>; setAttribute(k: string, v: string): void; firstChild: { style: Record<string, string> }; children: FakeEl[] };
const fakeEl = (options = 0): FakeEl => {
  const e: FakeEl = { style: { display: "" }, textContent: "", value: "", attrs: {}, setAttribute: (k, v) => void (e.attrs[k] = v), firstChild: { style: {} }, children: [] };
  for (let i = 0; i < options; i++) e.children.push(fakeEl());
  return e;
};
function loadCompiled(js: string): { mount: (root: unknown, ctx: Record<string, string>) => { update: (c: Record<string, string>, changed?: string[]) => void }; deps: Record<string, string[]> } {
  const body = js.replace("export const deps", "const deps").replace("export function mount", "function mount");
  return new Function(`${body}\nreturn { mount, deps };`)() as never;
}
function fakeRoot(): { root: unknown; els: Map<string, FakeEl> } {
  const els = new Map<string, FakeEl>();
  const root = {
    set innerHTML(h: string) {
      els.clear();
      for (const chunk of h.split('data-safeui-id="').slice(1)) {
        els.set(chunk.slice(0, chunk.indexOf('"')), fakeEl(chunk.split("data-safeui-option=").length - 1 - (chunk.includes('data-safeui-id="') ? 0 : 0)));
      }
    },
    querySelector(sel: string): FakeEl | null {
      return els.get(/"([^"]+)"/.exec(sel)![1]!) ?? null;
    },
  };
  return { root, els };
}

test("SUI-SPEC-M-COMPILE: compiling twice gives the same text; whenJs agrees with whenHolds", async () => {
  const { compileView, compileHash, whenJs, whenHolds, val } = await import("./index.ts");
  const view = stack({
    id: "r",
    gap: space(1),
    children: [
      text({ id: "a", content: "A", when: { all: [{ key: "x", is: "nonempty" }, { not: { key: "n", is: "atLeast", n: 3 } }] } }),
      text({ id: "b", content: ["n=", val({ key: "n" }), " sum ", val({ terms: [{ key: "n", times: 2 }, { key: "m" }], plus: 1 })], cols: 14 }),
      text({ id: "c", content: "C", when: { any: [{ key: "x", is: "equals", value: "on" }, { key: "m", is: "above", than: "n" }, { key: "x", is: "shorterThan", n: 2 }] } }),
    ],
  });
  const a = compileView(view).js;
  assert.equal(compileHash(a), compileHash(compileView(view).js));
  assert.equal(a, compileView(view).js);
  const conds = [{ key: "x", is: "empty" as const }, { key: "x", is: "same" as const, from: "y" }, { key: "n", is: "atMost" as const, n: 2 }, { key: "n", is: "notAbove" as const, than: "m" }, { key: "x", is: "notEquals" as const, value: "on" }, { key: "x", is: "differs" as const, from: "y" }];
  const vals = ["", "on", "1", "2", "5", "全"];
  for (const w of conds) {
    const f = new Function("c", `return ${whenJs(w)};`) as (c: Record<string, string>) => boolean;
    for (const x of vals) for (const n of vals) for (const m of vals) {
      const c = { x, n, m, y: "on" };
      assert.equal(f(c), whenHolds(w, c), `${JSON.stringify(w)} ${JSON.stringify(c)}`);
    }
  }
});

test("SUI-SPEC-M-COMPILE: an update that names the changed keys equals a full update (no update is missed)", async () => {
  const { compileView, val } = await import("./index.ts");
  const view = stack({
    id: "r",
    gap: space(1),
    children: [
      text({ id: "a", content: "A", when: { all: [{ key: "x", is: "nonempty" }, { not: { key: "n", is: "atLeast", n: 3 } }] } }),
      text({ id: "b", content: ["n=", val({ key: "n" }), " sum ", val({ terms: [{ key: "n", times: 2 }, { key: "m" }], plus: 1 })], cols: 14 }),
      text({ id: "c", content: "C", when: { key: "m", is: "above", than: "n" } }),
    ],
  });
  const { mount, deps } = loadCompiled(compileView(view).js);
  assert.deepEqual(Object.keys(deps), ["m", "n", "x"]);
  assert.deepEqual(deps.n, ["a", "b", "c"]);
  const vals = ["", "1", "2", "5"];
  for (const x0 of vals) for (const n0 of vals) for (const m0 of vals) for (const x1 of vals) for (const n1 of vals) for (const m1 of vals) {
    const c0 = { x: x0, n: n0, m: m0 };
    const c1 = { x: x1, n: n1, m: m1 };
    const changed = Object.keys(c0).filter((k) => c0[k as keyof typeof c0] !== c1[k as keyof typeof c1]);
    const full = fakeRoot();
    mount(full.root, c0).update(c1);
    const inc = fakeRoot();
    const h = mount(inc.root, c0);
    h.update(c1, changed);
    assert.equal(JSON.stringify([...inc.els]), JSON.stringify([...full.els]), `${JSON.stringify(c0)} -> ${JSON.stringify(c1)}`);
  }
});

test("SUI-SPEC-M-COMPILE: bound inputs, toggles, selects and progress update from the context, incrementally too", async () => {
  const { compileView, input, toggle, select, progress } = await import("./index.ts");
  const view = stack({
    id: "r",
    gap: space(1),
    children: [
      input({ id: "i", bind: "name", onInput: "e", cols: 6 }),
      toggle({ id: "t", label: "On", bind: "flag", onToggle: "f" }),
      select({ id: "s", options: ["a", "b"], bind: "pick", onSelect: "p" }),
      progress({ id: "p", bind: "n", max: 5, cols: 10 }),
    ],
  });
  const { mount, deps } = loadCompiled(compileView(view).js);
  assert.deepEqual(Object.keys(deps), ["flag", "n", "name", "pick"]);
  const vals = ["", "on", "a", "b", "3"];
  for (const c0 of [{ name: "", flag: "", pick: "a", n: "0" }, { name: "x", flag: "on", pick: "b", n: "5" }]) {
    for (const name of ["", "z"]) for (const flag of vals.slice(0, 2)) for (const pick of ["a", "b", ""]) for (const n of ["0", "3", "9", "-2"]) {
      const c1 = { name, flag, pick, n };
      const changed = Object.keys(c0).filter((k) => c0[k as keyof typeof c0] !== c1[k as keyof typeof c1]);
      const full = fakeRoot();
      mount(full.root, c0).update(c1);
      const inc = fakeRoot();
      mount(inc.root, c0).update(c1, changed);
      assert.deepEqual(JSON.stringify([...inc.els]), JSON.stringify([...full.els]), `${JSON.stringify(c0)} -> ${JSON.stringify(c1)}`);
      const e = full.els;
      assert.equal(e.get("i")!.value, name);
      assert.equal(e.get("t")!.attrs["aria-checked"], String(flag !== ""));
      assert.equal(e.get("s")!.children[0]!.attrs["aria-checked"], String(pick === "a"));
      assert.equal(e.get("p")!.firstChild.style.width, `${Math.round((80 * Math.min(Math.max(Number(n), 0), 5)) / 5)}px`);
    }
  }
});

// --- app run time (SUI-SPEC-M-APP) ---
type Rec = { mounts: string[]; updates: string[][] };
function recorder(): { driver: import("./index.ts").Driver; rec: Rec } {
  const rec: Rec = { mounts: [], updates: [] };
  return { rec, driver: { mount: (s) => void rec.mounts.push(s), update: (_c, ch) => void rec.updates.push([...ch]) } };
}
function fakeTimers(): { ports: import("./index.ts").Ports; advance(ms: number): void; requests: string[]; urls: string[] } {
  let now = 0;
  const timers: { fn: () => void; at: number; id: number; live: boolean }[] = [];
  const requests: string[] = [];
  const urls: string[] = [];
  return {
    requests,
    urls,
    ports: {
      setTimer: (fn, ms) => { const t = { fn, at: now + ms, id: timers.length, live: true }; timers.push(t); return t; },
      clearTimer: (h) => void ((h as { live: boolean }).live = false),
      navigate: (u) => void urls.push(u),
      request: (r, e) => void requests.push(`${r}:${e}`),
    },
    advance(ms) {
      const end = now + ms;
      for (;;) {
        const due = timers.filter((t) => t.live && t.at <= end).sort((a, b) => a.at - b.at || a.id - b.id)[0];
        if (!due) break;
        due.live = false;
        now = due.at;
        due.fn();
      }
      now = end;
    },
  };
}

test("SUI-SPEC-M-APP: driving every shipped scenario through the app equals runScenario", async () => {
  const { createApp, runScenario } = await import("./index.ts");
  let ran = 0;
  for (const dir of ["screens", "apps3"].map((d) => fileURLToPath(new URL(`../../../examples/${d}/`, import.meta.url)))) {
  for (const f of readdirSync(dir).filter((x) => x.endsWith(".ts"))) {
    for (const m of await machinesOf(dir + f)) {
      for (const sc of m.scenarios ?? []) {
        const want = runScenario(m, sc);
        assert.ok(want.ok);
        const { driver } = recorder();
        const tm = fakeTimers();
        // an in-memory storage port: what the app wrote, what a reload is seeded with, and a full disk
        let mem: string | null = null;
        let seeded: string | null | undefined;
        let full = false;
        const ports = { ...tm.ports, storage: { get: () => (seeded !== undefined ? seeded : mem), set: (_n: string, j: string) => (full ? false : ((mem = j), (seeded = undefined), true)) } };
        let app = createApp(m, driver, ports);
        for (const s of sc.steps) {
          if ("reload" in s) {
            const r = s.reload;
            full = r === "full";
            seeded = r === "stored" || r === "full" ? mem : r === "empty" ? null : r === "corrupt" ? "{not json" : JSON.stringify({ v: r.version, values: r.values });
            app.stop();
            app = createApp(m, driver, ports);
          } else if ("press" in s) app.dispatch(s.press, s.arg);
          else if ("respond" in s) app.respond(s.respond, s.as ?? "ok", s.with);
          else if ("socket" in s) app.socket(s.socket, s.as ?? "open");
          else if ("message" in s) app.message(s.message.split(".")[0]!, s.message.split(".")[1]!, s.with);
          else if ("file" in s) app.file(s.file, s.type, s.kb);
          else if ("input" in s) for (const [k, v] of Object.entries(s.input)) app.input(k, String(v));
          else if ("tick" in s) tm.advance(s.tick);
          else if ("key" in s) app.key(s.key);
          else if ("environment" in s) for (const [k, v] of Object.entries(s.environment)) app.environment(k, v);
        }
        assert.equal(app.state(), want.state, `${f} / ${sc.name}`);
        const keys = Object.keys(want.ctx);
        assert.deepEqual(Object.fromEntries(keys.map((k) => [k, app.ctx()[k]])), want.ctx, `${f} / ${sc.name}`);
        ran++;
      }
    }
  }
  }
  assert.ok(ran >= 7);
});

test("SUI-SPEC-M-APP: requests, timers, URL sync and incremental updates go through ports", async () => {
  const { createApp, resource, t, int } = await import("./index.ts");
  const m = machine({
    id: "a",
    initial: "home",
    context: { n: int({ value: 0, min: 0, max: 3 }), id: t.int({ value: 1, min: 1, max: 9 }) },
    resources: { data: resource({ load: "load" }) },
    routes: [{ path: "/", state: "home" }, { path: "/item/:id", state: "item" }],
    notFound: "home",
    states: {
      home: { view: stack({ id: "r", gap: space(0), children: [] }), on: { load: "home", add: { to: "home", set: { n: "+1" } }, open: "item" } },
      item: { view: stack({ id: "r", gap: space(0), children: [] }), on: {}, after: { ms: 1000, to: "home" } },
    },
  }) as unknown as Machine<string, string>;
  const { driver, rec } = recorder();
  const tm = fakeTimers();
  const app = createApp(m, driver, tm.ports);
  assert.deepEqual(rec.mounts, ["home"]);
  app.dispatch("add");
  assert.deepEqual(rec.updates, [["n"]], "only the changed key is updated");
  app.dispatch("load");
  assert.deepEqual(tm.requests, ["data:load"]);
  assert.equal(app.ctx().data, "loading");
  app.respond("data", "ok");
  assert.equal(app.ctx().data, "ok");
  app.respond("data", "ok");
  assert.equal(app.ctx().data, "ok", "an answer with no request in flight is ignored");
  app.dispatch("open");
  assert.deepEqual(tm.urls, ["/item/1"], "the URL follows the state");
  tm.advance(999);
  assert.equal(app.state(), "item");
  tm.advance(1);
  assert.equal(app.state(), "home", "the after timeout fires through the timer port");
  assert.deepEqual(tm.urls, ["/item/1", "/"]);
  app.go("/item/7");
  assert.equal(app.state(), "item");
  assert.equal(app.ctx().id, "7");
  assert.equal(tm.urls.length, 2, "going to a URL does not push it again");
});

test("SUI-SPEC-M-A11Y: an input is announced by its label, else its placeholder", () => {
  assert.match(renderToHtml(input({ id: "i", label: "Email", placeholder: "you@x", bind: "k", onInput: "e", cols: 8 })), /aria-label="Email"/);
  assert.match(renderToHtml(input({ id: "i", placeholder: "you@x", bind: "k", onInput: "e", cols: 8 })), /aria-label="you@x"/);
});

test("SUI-SPEC-M-ISLAND: an island renders a fixed, named box for the host to fill", async () => {
  const { island } = await import("./index.ts");
  const html = renderToHtml(island({ id: "m", component: "map", width: 280, height: 200, label: "Map", events: ["pick"] }));
  assert.match(html, /role="application" aria-label="Map" data-safeui-island="map" data-safeui-island-events="pick"/);
  assert.match(html, /width:280px;height:200px/);
});

test("SUI-SPEC-M-VISUAL-STYLE: the computed-style baseline is a sorted map of state -> 8 hex digits", () => {
  const raw = readFileSync(fileURLToPath(new URL("../../../tools/oracle/style-baseline.json", import.meta.url)), "utf8");
  const b = JSON.parse(raw) as Record<string, string>;
  const keys = Object.keys(b);
  assert.ok(keys.length > 100, `${keys.length} states`);
  assert.deepEqual(keys, [...keys].sort((x, y) => (x < y ? -1 : 1)));
  for (const h of Object.values(b)) assert.match(h, /^[0-9a-f]{8}$/);
});

test("SUI-SPEC-M-ROUTE-EXTRAS: redirects are followed and titles reach the setTitle port", async () => {
  const { matchRoute, createApp } = await import("./index.ts");
  const m = (await machinesOf(fileURLToPath(new URL("../../../examples/screens/routed-shop.ts", import.meta.url))))[0]!;
  assert.deepEqual(matchRoute(m, "/home"), { state: "home", ctx: {}, title: "Shop" });
  assert.equal(matchRoute(m, "/items/3")?.title, "Item");
  const titles: string[] = [];
  const { driver } = recorder();
  const tm = fakeTimers();
  const app = createApp(m, driver, { ...tm.ports, setTitle: (t) => void titles.push(t) });
  app.dispatch("open");
  assert.deepEqual(titles, ["Item"]);
});

test("SUI-SPEC-M-ROUTE-GUARD: matchRoute evaluates the guard with the current context and follows else", async () => {
  const { matchRoute } = await import("./index.ts");
  const m = (await machinesOf(fileURLToPath(new URL("../../../examples/screens/routed-shop.ts", import.meta.url))))[0]!;
  assert.equal(matchRoute(m, "/admin", { role: "guest" })?.state, "login", "a guest is sent to sign in");
  assert.equal(matchRoute(m, "/admin", { role: "member" })?.state, "login");
  assert.equal(matchRoute(m, "/admin", { role: "admin" })?.state, "admin");
});

test("SUI-SPEC-M-ORDERING: every declared policy keeps stale answers from overwriting newer ones", async () => {
  const { resource, exploreOrderings } = await import("./index.ts");
  const mk = (concurrency?: "latest" | "cancel" | "queue" | "ignore") =>
    machine({
      id: "a",
      initial: "s",
      resources: { data: resource({ load: "load", ...(concurrency ? { concurrency } : {}) }) },
      states: { s: { view: stack({ id: "r", gap: space(0), children: [] }), on: { load: "s" } } },
    }) as unknown as Machine<string, string>;
  for (const p of ["latest", "cancel", "queue", "ignore"] as const) {
    const r = exploreOrderings(mk(p));
    assert.deepEqual(r.violations, [], p);
    assert.ok(r.runs > 20, `${p}: ${r.runs} runs`);
  }
  // without a policy the result depends on which answer arrives first: the exploration says so
  const none = exploreOrderings(mk());
  assert.ok(none.violations.length > 0 && none.violations[0]!.includes("no concurrency policy"), JSON.stringify(none.violations.slice(0, 2)));
});

test("SUI-SPEC-M-ORDERING: the policies drive the request and cancel ports", async () => {
  const { createApp, resource } = await import("./index.ts");
  const run = (concurrency: "latest" | "cancel" | "queue" | "ignore") => {
    const m = machine({
      id: "a",
      initial: "s",
      resources: { data: resource({ load: "load", concurrency }) },
      states: { s: { view: stack({ id: "r", gap: space(0), children: [] }), on: { load: "s" } } },
    }) as unknown as Machine<string, string>;
    const log: string[] = [];
    const app = createApp(m, { mount: () => {}, update: () => {} }, { setTimer: () => 0, clearTimer: () => {}, request: (_r, _e, s) => void log.push(`req${s}`), cancel: (_r, s) => void log.push(`cancel${s}`) });
    app.dispatch("load");
    app.dispatch("load");
    return log;
  };
  assert.deepEqual(run("latest"), ["req1", "req2"]);
  assert.deepEqual(run("cancel"), ["req1", "cancel1", "req2"]);
  assert.deepEqual(run("queue"), ["req1"]);
  assert.deepEqual(run("ignore"), ["req1"]);
});

test("SUI-SPEC-M-ROUTE-NEST: nest prefixes paths and shares settings; children inherit the guard at run time", async () => {
  const { nest, matchRoute } = await import("./index.ts");
  const flat = nest("/admin", [{ path: "/", state: "a", title: "A" }, { path: "/users", state: "u", title: "U" }], { title: "shared" });
  assert.deepEqual(flat.map((r) => r.path), ["/admin", "/admin/users"]);
  assert.equal(flat[0]!.title, "A", "a child's own settings win");
  const m = (await machinesOf(fileURLToPath(new URL("../../../examples/screens/routed-shop.ts", import.meta.url))))[0]!;
  assert.equal(matchRoute(m, "/admin/users", { role: "guest" })?.state, "login");
  assert.equal(matchRoute(m, "/admin/users", { role: "admin" })?.state, "users");
});

test("SUI-SPEC-M-DEMO: the demo server wires the app to the environment ports", () => {
  const src = readFileSync(fileURLToPath(new URL("../../../tools/demo/serve.mjs", import.meta.url)), "utf8");
  for (const needle of ["createApp(", "domDriver(", "request:", "navigate:", "setTitle:", "app.environment(", "popstate", "/lib/", "/app.js"]) {
    assert.ok(src.includes(needle), `the demo does not use ${needle}`);
  }
});

test("SUI-SPEC-M-CANVAS: shapes are placed absolutely from their keys, and the compiled client moves them in place", async () => {
  const { canvas, shape, compileView, t, applyInput, initialContext } = await import("./index.ts");
  const view = canvas({
    id: "c", width: 200, height: 100,
    children: [shape({ id: "s", x: { key: "sx" }, y: 10, w: 40, h: 20, fillBy: { key: "tone" }, label: "A", onPress: "pick", arg: "s", draggable: false })],
  });
  const html = renderToHtml(view, undefined, { sx: "30", tone: "danger" });
  assert.match(html, /position:relative;[^"]*width:200px;height:100px/);
  assert.match(html, /left:30px;top:10px;width:40px;height:20px;background:#c5221f/);
  assert.match(html, /data-safeui-on-press="pick" data-safeui-arg="s"/);
  const { mount } = loadCompiled(compileView(view).js);
  const f = fakeRoot();
  const h = mount(f.root, { sx: "30", tone: "danger" });
  h.update({ sx: "90", tone: "primary" }, ["sx", "tone"]);
  const el = f.els.get("s")!;
  assert.equal(el.style.left, "90px");
  assert.equal(el.style.background, "#1967d2");
  // the drag path writes an int key through the bounded input: it can never leave the declared range
  const m = machine({ id: "m", initial: "a", context: { sx: t.int({ value: 0, min: 0, max: 160 }) }, states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} } } });
  assert.equal(applyInput(initialContext(m), "sx", "400", m).sx, "160");
  assert.equal(applyInput(initialContext(m), "sx", "-30", m).sx, "0");
});

test("SUI-SPEC-M-UPDATE: a whole-store reducer reads the old context, writes several keys and is held to the declared domains", async () => {
  const { t, fn, applyEvent, initialContext, runScenario } = await import("./index.ts");
  const m = machine({
    id: "m",
    initial: "a",
    context: { x: t.int({ value: 0, min: 0, max: 9 }), prev: t.int({ value: 0, min: 0, max: 9 }), name: t.text({ value: "", maxLen: 3 }) },
    states: {
      a: {
        view: stack({ id: "r", gap: space(0), children: [] }),
        on: {
          step: { to: "a", update: { reads: ["x"], writes: ["x", "prev"], fn: fn((c: Readonly<Record<string, string | number>>) => ({ prev: c.x as number, x: Math.min(9, (c.x as number) + 1) })) } },
          wild: { to: "a", update: { reads: ["x"], writes: ["x", "name"], fn: fn(() => ({ x: 99, name: "too long" })) } },
        },
      },
    },
  });
  let c = initialContext(m);
  c = applyEvent(m, "a", c, "step").ctx;
  c = applyEvent(m, "a", c, "step").ctx;
  assert.equal(c.x, "2");
  assert.equal(c.prev, "1");
  const w = applyEvent(m, "a", c, "wild").ctx;
  assert.equal(w.x, "2", "an int outside its range is rejected");
  assert.equal(w.name, "", "a text longer than its maxLen is rejected");
  assert.ok(runScenario(m as never, { name: "s", steps: [{ press: "step" }, { expect: { ctx: { x: 1, prev: 0 } } }] }).ok);
});

test("SUI-SPEC-M-DERIVED-INT: a derived int is recomputed from its sources and kept inside its range", async () => {
  const { t, fn, initialContext, applyEvent } = await import("./index.ts");
  const m = machine({
    id: "m",
    initial: "a",
    context: { ax: t.int({ value: 20, min: 0, max: 30 }), zoom: t.choice({ value: "200", options: ["50", "200"] }) },
    derived: { sx: t.derive({ from: ["ax", "zoom"], min: 0, max: 60, fn: fn((c: Readonly<Record<string, string | number>>) => Math.floor(((c.ax as number) * Number(c.zoom)) / 100)) }) },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { z: { to: "a", set: { zoom: "50" } }, big: { to: "a", set: { ax: "+30" } } } } },
  });
  let c = initialContext(m);
  assert.equal(c.sx, "40");
  c = applyEvent(m, "a", c, "z").ctx;
  assert.equal(c.sx, "10");
});

test("SUI-SPEC-M-KEYS: chords normalise like the checker's, scenarios and the app run the shortcut", async () => {
  const { normalizeChord, chordOf, createApp, runScenario, t } = await import("./index.ts");
  assert.equal(normalizeChord("Ctrl+Z"), "ctrl+z");
  assert.equal(normalizeChord("shift+ctrl+ArrowLeft"), "ctrl+shift+ArrowLeft");
  assert.equal(normalizeChord("delete"), "Delete");
  assert.equal(normalizeChord("ctrl+zz"), undefined);
  assert.equal(normalizeChord("super+z"), undefined);
  assert.equal(chordOf({ key: "z", ctrlKey: true }), "ctrl+z");
  assert.equal(chordOf({ key: " " }), "Space");
  assert.equal(chordOf({ key: "Control", ctrlKey: true }), undefined);
  const m = machine({
    id: "m",
    initial: "a",
    context: { n: t.int({ value: 0, min: 0, max: 5 }) },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), keys: { "ctrl+z": "undo", Delete: "undo" }, on: { undo: { to: "a", set: { n: "+1" } } } } },
  }) as unknown as Machine<string, string>;
  assert.ok(runScenario(m, { name: "k", steps: [{ key: "Ctrl+Z" }, { key: "Delete" }, { expect: { ctx: { n: 2 } } }] }).ok);
  assert.equal(runScenario(m, { name: "k", steps: [{ key: "ctrl+q" }] }).ok, false);
  const app = createApp(m, { mount: () => {}, update: () => {} }, { setTimer: () => 0, clearTimer: () => {} });
  assert.equal(app.key("ctrl+z"), true);
  assert.equal(app.key("ctrl+q"), false);
  assert.equal(app.ctx().n, "1");
});

test("SUI-SPEC-M-CANVAS-VIEW: zoom and pan transform the content, groups nest, each repeats", async () => {
  const { canvas, shape, each, compileView } = await import("./index.ts");
  const view = canvas({
    id: "c", width: 100, height: 80, contentWidth: 400, contentHeight: 300, zoom: { key: "z" }, panX: { key: "px" }, panY: { key: "py" },
    children: [
      shape({ id: "g", form: "group", x: 10, y: 10, w: 50, h: 30, fill: color("success"), children: [shape({ id: "in", x: 4, y: 4, w: 10, h: 10, fill: color("white") })] }),
      ...each({ count: "n", max: 3, item: (i) => shape({ id: `s${i}`, x: i * 10, y: 0, w: 8, h: 8, fill: color("warning") }) }),
    ],
  });
  const html = renderToHtml(view, undefined, { z: "200", px: "10", py: "0", n: "2" });
  assert.match(html, /data-safeui-zoom="z"/);
  assert.match(html, /transform:translate\(-20px,0px\) scale\(2\)/);
  assert.match(html, /width:400px;height:300px/);
  assert.ok(html.includes('data-safeui-id="in"'), "the group's child is inside the group");
  assert.ok(html.includes('data-safeui-id="s1"') && !html.includes('data-safeui-id="s2"'), "each shows only `count` items");
  const c = compileView(view);
  assert.ok(c.canvases.length === 1 && c.canvases[0]!.zoom === "z");
  assert.ok(c.js.includes("scale("), "the compiled client moves the transform in place");
});

test("SUI-SPEC-M-STORAGE: what is stored is migrated, held to the declared domains and written back when it changes", async () => {
  const { t, fn, serialize, restore, createApp } = await import("./index.ts");
  const m = machine({
    id: "m",
    initial: "a",
    context: { zoom: t.int({ value: 100, min: 25, max: 200 }), theme: t.choice({ value: "light", options: ["light", "dark"] }), saved: t.choice({ value: "ok", options: ["ok", "failed"] }) },
    storage: { name: "p", version: 2, keys: ["zoom", "theme"], status: "saved", migrate: [{ from: 1, samples: [{ zoom: 1.5 }], fn: fn((o: Readonly<Record<string, string | number>>) => ({ zoom: Math.round((o.zoom as number) * 100) })) }] },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { z: { to: "a", set: { zoom: "+25" } } } } },
  }) as unknown as Machine<string, string>;
  assert.deepEqual(restore(m, null), {});
  assert.deepEqual(restore(m, "{not json"), {});
  assert.deepEqual(restore(m, JSON.stringify({ v: 2, values: { zoom: 150, theme: "dark" } })), { zoom: "150", theme: "dark" });
  assert.deepEqual(restore(m, JSON.stringify({ v: 1, values: { zoom: 1.5 } })), { zoom: "150" }, "version 1 is migrated");
  assert.deepEqual(restore(m, JSON.stringify({ v: 2, values: { zoom: 9999, theme: "pink" } })), {}, "values outside the declared domains are ignored");
  assert.deepEqual(restore(m, JSON.stringify({ v: 3, values: { zoom: 100 } })), {}, "data from a newer version is not understood");
  let mem: string | null = null;
  let full = false;
  const tm = { setTimer: () => 0, clearTimer: () => {}, storage: { get: () => mem, set: (_n: string, j: string) => (full ? false : ((mem = j), true)) } };
  const app = createApp(m, { mount: () => {}, update: () => {} }, tm);
  app.dispatch("z");
  assert.equal(mem, serialize(m, app.ctx()));
  assert.equal(JSON.parse(mem!).values.zoom, 125);
  full = true;
  app.dispatch("z");
  assert.equal(app.ctx().saved, "failed", "a failed write is visible");
  assert.equal(createApp(m, { mount: () => {}, update: () => {} }, tm).ctx().zoom, "125", "a new app starts from what was stored");
});

test("SUI-SPEC-M-SOCKET: a socket connects, reconnects a bounded number of times, and delivers only messages it declares", async () => {
  const { t, fn, socket, createApp } = await import("./index.ts");
  const m = machine({
    id: "m",
    initial: "a",
    context: { online: t.int({ value: 0, min: 0, max: 9 }) },
    sockets: { feed: socket({ open: "join", retry: { max: 1 }, messages: { presence: { payload: t.int({ value: 0, min: 0, max: 9 }), update: { reads: [], writes: ["online"], fn: fn((_c: unknown, n: unknown) => ({ online: n as number })) } } } }) },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { join: "a" } } },
  }) as unknown as Machine<string, string>;
  const connects: string[] = [];
  const app = createApp(m, { mount: () => {}, update: () => {} }, { setTimer: () => 0, clearTimer: () => {}, connect: (s: string, n: number) => connects.push(`${s}:${n}`) });
  assert.equal(app.ctx().feed, "idle");
  app.message("feed", "presence", 3);
  assert.equal(app.ctx().online, "0", "a message while the socket is not open is dropped");
  app.dispatch("join");
  assert.equal(app.ctx().feed, "connecting");
  app.socket("feed", "open");
  app.message("feed", "presence", 3);
  assert.equal(app.ctx().online, "3");
  app.message("feed", "presence", 30);
  app.message("feed", "unknown", 1);
  assert.equal(app.ctx().online, "3", "a payload outside its declaration, or an undeclared kind, is dropped");
  app.socket("feed", "drop");
  assert.equal(app.ctx().feed, "reconnecting");
  app.socket("feed", "drop");
  assert.equal(app.ctx().feed, "failed", "reconnection is bounded by retry.max");
  assert.deepEqual(connects, ["feed:0", "feed:1"]);
  app.dispatch("join");
  assert.equal(app.ctx().feed, "connecting", "a failed socket can be connected again");
});

test("SUI-SPEC-M-COMMANDS: a transition asks the host to copy text and to focus a node, after the new state is shown", async () => {
  const { t, createApp } = await import("./index.ts");
  const m = machine({
    id: "m",
    initial: "a",
    context: { ttl: t.text({ value: "Hi", maxLen: 8 }) },
    states: {
      a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { go: { to: "b", focus: "f", copy: "ttl" } } },
      b: { view: stack({ id: "r", gap: space(0), children: [] }), on: {} },
    },
  }) as unknown as Machine<string, string>;
  const log: string[] = [];
  const app = createApp(m, { mount: (s: string) => log.push(`mount ${s}`), update: () => {} }, { setTimer: () => 0, clearTimer: () => {}, copy: (x: string) => log.push(`copy ${x}`), focus: (id: string) => log.push(`focus ${id}`) });
  app.dispatch("go");
  assert.deepEqual(log, ["mount a", "mount b", "copy Hi", "focus f"]);
});

test("SUI-SPEC-M-FILE: the host reports a picked file and the library judges it by the declaration", async () => {
  const { fileInput, fileVerdict, createApp } = await import("./index.ts");
  const spec = fileInput({ pick: "choose", accept: ["image/png", "video/*"], maxKb: 100 });
  assert.equal(fileVerdict(spec, "image/png", 100), "ready");
  assert.equal(fileVerdict(spec, "image/png", 101), "rejected.size");
  assert.equal(fileVerdict(spec, "video/mp4", 5), "ready", "a wildcard accepts any subtype");
  assert.equal(fileVerdict(spec, "videos/x", 5), "rejected.type");
  assert.equal(fileVerdict(spec, "image/gif", 5), "rejected.type");
  assert.equal(fileVerdict(spec, "image/gif", 500), "rejected.type", "the type is judged before the size");
  const m = machine({
    id: "m",
    initial: "a",
    files: { photo: spec },
    states: { a: { view: stack({ id: "r", gap: space(0), children: [] }), on: { choose: "a" } } },
  }) as unknown as Machine<string, string>;
  const asked: string[] = [];
  const app = createApp(m, { mount: () => {}, update: () => {} }, { setTimer: () => 0, clearTimer: () => {}, pickFile: (n: string, a: readonly string[], k: number) => asked.push(`${n} ${a.join("|")} ${k}`) });
  assert.equal(app.ctx().photo, "idle");
  app.dispatch("choose");
  assert.deepEqual(asked, ["photo image/png|video/* 100"]);
  app.file("photo", "image/png", 50);
  assert.equal(app.ctx().photo, "ready");
});

test("SUI-SPEC-M-I18N: a message follows the locale, placeholders keep their order, gaps are errors", async () => {
  const { i18n, val, resolveText } = await import("./index.ts");
  const L = i18n({ key: "lang", locales: { en: { hi: "Hi {name}, {n} new", bye: "Bye" }, ja: { hi: "{name}さん、{n}件", bye: "さようなら" } } });
  assert.deepEqual(L.locale, { kind: "choice", value: "en", options: ["en", "ja"] });
  const parts = L.tr("hi", { name: val({ key: "who" }), n: val({ key: "n" }) });
  assert.equal(resolveText(parts, { lang: "en", who: "Yu", n: "3" }), "Hi Yu, 3 new");
  assert.equal(resolveText(parts, { lang: "ja", who: "Yu", n: "3" }), "Yuさん、3件");
  assert.equal(resolveText(L.tr("bye"), { lang: "ja" }), "さようなら");
  assert.throws(() => L.tr("hi", { name: val({ key: "who" }) }), /needs the parameter "n"/);
  assert.throws(() => L.tr("nope"), /unknown message/);
  assert.throws(() => i18n({ key: "l", locales: { en: { a: "A", b: "B" }, de: { a: "A" } } }), /"b" is missing in the locale "de"/);
  assert.throws(() => i18n({ key: "l", locales: { en: { a: "{x} {y}" }, de: { a: "{y} {x}" } } }), /same order/);
});

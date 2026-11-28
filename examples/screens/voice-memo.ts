// Voice memo (promoted from apps2): the elapsed seconds tick (`after` + `set`) and the recorder
// stops itself at 59 s through a guarded `after`; the record controls are pinned to the bottom edge.
const memo = (id, title, len, arg) =>
  row({ id, fill: true, justify: "between", align: "center", gap: space(2), children: [
    text({ id: `${id}-t`, content: title, cols: 14 }),
    text({ id: `${id}-l`, content: len, variant: "caption", color: color("text"), cols: 5, align: "end" }),
    button({ id: `${id}-x`, label: "x", onPress: "ask", size: "compact", arg }),
  ] });
const base = (label, controls, extra) =>
  stack({ id: "root", fill: true, fillHeight: true, justify: "between", padding: space(4), gap: space(3), children: [
    stack({ id: "top", fill: true, gap: space(3), children: [
      text({ id: "title", content: "Voice memos", variant: "heading" }),
      text({ id: "state", content: label, color: color("text"), cols: 12 }),
      text({ id: "time", content: ["0:", val({ key: "sec" })], variant: "heading", cols: 6 }),
      memo("m1", "Shopping list", "0:42", "m1"),
      memo("m2", "Idea for demo", "1:08", "m2"),
    ] }),
    row({ id: "controls", fill: true, justify: "between", align: "center", gap: space(2), children: controls }),
    ...extra,
  ] });
const rec = button({ id: "rec", label: "Record", onPress: "rec", background: color("danger"), color: color("white") });
const stop = button({ id: "stop", label: "Stop", onPress: "stop", background: color("danger"), color: color("white") });
const memos = machine({
  id: "voice-memo",
  initial: "idle",
  context: { sec: int({ value: 0, min: 0, max: 59 }), which: choice({ value: "m1", options: ["m1", "m2"] }) },
  states: {
    idle: { view: base("Ready", [rec], []), on: { rec: { to: "recording", set: { sec: 0 } }, ask: { to: "confirm", set: { which: "$arg" } } } },
    recording: {
      view: base("Recording", [button({ id: "pause", label: "Pause", onPress: "pause" }), stop], []),
      on: { pause: "paused", stop: "idle", ask: "recording" },
      after: { ms: 1000, branches: [{ if: { key: "sec", is: "atLeast", n: 59 }, to: "idle" }, { to: "recording", set: { sec: "+1" } }] },
    },
    paused: { view: base("Paused", [button({ id: "resume", label: "Resume", onPress: "resume" }), stop], []), on: { resume: "recording", stop: "idle", ask: "paused" } },
    confirm: {
      view: base("Ready", [rec], [
        layer({ id: "dlg", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("danger"), children: [
          text({ id: "dlg-t", content: ["Delete memo ", val({ key: "which" }), "?"], cols: 16 }),
          row({ id: "dlg-a", gap: space(3), children: [
            button({ id: "keep", label: "Keep", onPress: "keep" }),
            button({ id: "yes", label: "Delete", onPress: "yes", background: color("danger"), color: color("white") }),
          ] }),
        ] }),
      ]),
      on: { rec: "confirm", ask: "confirm", keep: "idle", yes: "idle" },
    },
  },
});

// App 12: voice memos. Record states (idle/recording/paused), elapsed time, memo list, delete confirm.
const memo = (id, title, len) =>
  row({ id, fill: true, justify: "between", align: "center", gap: space(2), children: [
    text({ id: `${id}-t`, content: title, cols: 14 }),
    text({ id: `${id}-l`, content: len, variant: "caption", color: color("text"), cols: 5, align: "end" }),
    button({ id: `${id}-x`, label: "x", onPress: "ask", size: "compact", arg: id }),
  ] });
const base = (label, extra) =>
  stack({ id: "root", fill: true, fillHeight: true, justify: "between", padding: space(4), gap: space(3), children: [
    stack({ id: "top", fill: true, gap: space(3), children: [
      text({ id: "title", content: "Voice memos", variant: "heading" }),
      text({ id: "state", content: label, color: color("text"), cols: 12 }),
      text({ id: "time", content: ["0:", val({ key: "sec" })], variant: "heading", cols: 6 }),
      memo("m1", "Shopping list", "0:42"),
      memo("m2", "Idea for demo", "1:08"),
    ] }),
    row({ id: "controls", fill: true, justify: "between", align: "center", gap: space(2), children: [
      ...extra,
    ] }),
  ] });
const memos = machine({
  id: "voice-memo",
  initial: "idle",
  context: { sec: int({ value: 0, min: 0, max: 59 }), which: choice({ value: "m1", options: ["m1", "m2"] }) },
  states: {
    idle: { view: base("Ready", [button({ id: "rec", label: "Record", onPress: "rec", background: color("danger"), color: color("white") })]), on: { rec: { to: "recording", set: { sec: 0 } }, ask: { to: "confirm", set: { which: "$arg" } } } },
    recording: { view: base("Recording", [button({ id: "pause", label: "Pause", onPress: "pause" }), button({ id: "stop", label: "Stop", onPress: "stop", background: color("danger"), color: color("white") })]), on: { pause: "paused", stop: "idle", ask: "recording" }, after: { ms: 1000, to: "recording" } },
    paused: { view: base("Paused", [button({ id: "resume", label: "Resume", onPress: "resume" }), button({ id: "stop", label: "Stop", onPress: "stop", background: color("danger"), color: color("white") })]), on: { resume: "recording", stop: "idle", ask: "paused" } },
    confirm: {
      view: base("Ready", [
        layer({ id: "dlg", layer: "modal", place: "center", scrim: true, padding: space(4), gap: space(3), background: color("white"), border: color("danger"), children: [
          text({ id: "dlg-t", content: ["Delete memo ", val({ key: "which" }), "?"], cols: 16 }),
          row({ id: "dlg-a", gap: space(3), children: [
            button({ id: "no", label: "Keep", onPress: "keep" }),
            button({ id: "yes", label: "Delete", onPress: "yes", background: color("danger"), color: color("white") }),
          ] }),
        ] }),
      ]),
      on: { keep: "idle", yes: "idle", rec: "confirm", ask: "confirm" },
    },
  },
});

// App 6: music player. Play/pause, progress, volume (int), track list, next track.
const track = (id, name, on) =>
  row({ id, fill: true, justify: "between", align: "center", gap: space(2), padding: space(2), background: on ? color("surface") : color("white"), children: [
    text({ id: `${id}-n`, content: name, cols: 18, color: color("text") }),
    text({ id: `${id}-d`, content: on ? "playing" : "3:40", variant: "caption", color: color("text") }),
  ] });
const view = (playing, now, first, second) =>
  stack({ id: "root", fill: true, padding: space(4), gap: space(3), align: "center", children: [
    text({ id: "title", content: now, variant: "heading" }),
    progress({ id: "pos", bind: "pos", max: 10, cols: 30 }),
    row({ id: "controls", gap: space(3), align: "center", children: [
      button({ id: "prev", label: "<<", onPress: "prev" }),
      button({ id: "play", label: playing ? "Pause" : "Play", onPress: "toggle", background: color("primary"), color: color("white") }),
      button({ id: "next", label: ">>", onPress: "next" }),
    ] }),
    row({ id: "vol", gap: space(2), align: "center", children: [
      text({ id: "vol-l", content: "Vol", variant: "caption" }),
      button({ id: "vdown", label: "-", onPress: "vdown" }),
      text({ id: "vol-v", content: [val({ key: "vol" })], cols: 2 }),
      button({ id: "vup", label: "+", onPress: "vup" }),
    ] }),
    stack({ id: "list", fill: true, gap: space(1), children: [
      track("t1", "Morning Light", playing ? first : false),
      track("t2", "Blue Hour", playing ? second : false),
    ] }),
  ] });
const player = machine({
  id: "player",
  initial: "paused",
  context: { pos: int({ value: 3, min: 0, max: 10 }), vol: int({ value: 5, min: 0, max: 10 }) },
  states: {
    paused: { view: view(false, "Morning Light", true, false), on: { toggle: { to: "playing", set: { pos: "+1" } }, prev: "paused", next: "playing2", vup: { to: "paused", set: { vol: "+1" } }, vdown: { to: "paused", set: { vol: "-1" } } } },
    playing: { view: view(true, "Morning Light", true, false), on: { toggle: "paused", prev: "paused", next: "playing2", vup: { to: "playing", set: { vol: "+1" } }, vdown: { to: "playing", set: { vol: "-1" } } }, after: { ms: 1000, to: "playing" } },
    playing2: { view: view(true, "Blue Hour", false, true), on: { toggle: "paused", prev: "playing", next: "playing2", vup: { to: "playing2", set: { vol: "+1" } }, vdown: { to: "playing2", set: { vol: "-1" } } } },
  },
});

// Upload progress: a bar per state (SUI-SPEC-M-PROGRESS). Values are literals; numeric context is a later step.
const bar = (value) =>
  stack({ id: "root", padding: space(4), gap: space(2), children: [
    text({ id: "title", content: "Uploading photos", variant: "heading" }),
    progress({ id: "bar", value, max: 10, cols: 30 }),
    text({ id: "pct", content: `${value * 10}%`, variant: "caption", color: color("text") }),
    button({ id: "next", label: "Next", onPress: "next" }),
  ] });
const upload = machine({
  id: "upload-progress",
  initial: "start",
  states: {
    start: { view: bar(0), on: { next: "half" } },
    half: { view: bar(5), on: { next: "done" } },
    done: { view: bar(10), on: { next: "start" } },
  },
});

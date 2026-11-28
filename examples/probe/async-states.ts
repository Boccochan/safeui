// Probe 22: loading / error / empty / success with a retry loop.
const frame = (body) => stack({ id: "root", padding: space(4), gap: space(3), children: [text({ id: "title", content: "Orders", variant: "heading" }), ...body] });
const asyncList = machine({
  id: "async-states",
  initial: "loading",
  states: {
    loading: { view: frame([text({ id: "msg", content: "Loading...", color: color("text") })]), on: { loaded: "success", failed: "error", none: "empty" } },
    error: { view: frame([text({ id: "msg", content: "Could not load orders", color: color("danger") }), button({ id: "retry", label: "Retry", onPress: "retry" })]), on: { retry: "loading" } },
    empty: { view: frame([text({ id: "msg", content: "No orders yet", color: color("text") }), button({ id: "reload", label: "Reload", onPress: "retry" })]), on: { retry: "loading" } },
    success: { view: frame([text({ id: "o1", content: "#1001 Coffee beans" }), text({ id: "o2", content: "#1002 Filter papers" }), button({ id: "reload", label: "Reload", onPress: "retry" })]), on: { retry: "loading" } },
  },
});

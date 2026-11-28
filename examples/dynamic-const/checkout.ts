const title = text({ id: "title", content: "Order" });
const payButton = button({ id: "pay", label: "Pay", onPress: "pay" });
const notice = layer({ id: "notice", layer: "toast", place: "top-start", width: 200, height: 60, children: [] });

export const base = [title, payButton];

const checkout = machine({
  id: "checkout",
  initial: "idle",
  states: {
    idle: { view: stack({ id: "root", gap: space(4), children: base }), on: { pay: "toast" } },
    toast: { view: stack({ id: "root", gap: space(4), children: [title, payButton, notice] }), on: { dismiss: "idle", pay: "toast" } },
  },
});

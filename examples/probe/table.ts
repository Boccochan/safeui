// Probe 1: data table. Header + rows; numbers should line up (right-aligned) -> `cols` only.
const data = [
  { n: "Alice", role: "Admin", qty: "12", price: "1,200" },
  { n: "Bob", role: "Editor", qty: "8", price: "960" },
  { n: "Chika", role: "Viewer", qty: "130", price: "15,600" },
  { n: "Daichi", role: "Editor", qty: "5", price: "600" },
];
const cell = (id, content, cols, bold) => text({ id, content, cols, variant: bold ? "heading" : "body" });
const line = (d, i) =>
  row({ id: `r${i}`, gap: space(3), children: [cell(`n${i}`, d.n, 10), cell(`ro${i}`, d.role, 8), cell(`q${i}`, d.qty, 5), cell(`p${i}`, d.price, 8), button({ id: `edit${i}`, label: "Edit", onPress: "edit" })] });

const table = machine({
  id: "table",
  initial: "list",
  states: {
    list: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "title", content: "Members", variant: "heading" }),
          row({ id: "head", gap: space(3), children: [cell("hn", "Name", 10), cell("hr", "Role", 8), cell("hq", "Qty", 5), cell("hp", "Price", 8)] }),
          ...data.map(line),
        ],
      }),
      on: { edit: "list" },
    },
  },
});

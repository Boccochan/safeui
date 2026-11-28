// Data table with right-aligned numeric columns (text `align`).
const data = [
  { n: "Alice", role: "Admin", qty: "12", price: "1,200" },
  { n: "Bob", role: "Editor", qty: "8", price: "960" },
  { n: "Chika", role: "Viewer", qty: "130", price: "15,600" },
  { n: "Daichi", role: "Editor", qty: "5", price: "600" },
];
const cell = (id, content, cols, bold, align) => text({ id, content, cols, align, variant: bold ? "heading" : "body" });
const line = (d, i) =>
  row({ id: `r${i}`, gap: space(3), children: [cell(`n${i}`, d.n, 10), cell(`q${i}`, d.qty, 5, false, "end"), cell(`p${i}`, d.price, 8, false, "end"), button({ id: `edit${i}`, label: "Edit", onPress: "edit" })] });

const table = machine({
  id: "table",
  initial: "list",
  states: {
    list: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "title", content: "Members", variant: "heading" }),
          row({ id: "head", gap: space(3), children: [cell("hn", "Name", 10), cell("hq", "Qty", 5, false, "end"), cell("hp", "Price", 8, false, "end")] }),
          ...data.map(line),
        ],
      }),
      on: { edit: "list" },
    },
  },
});

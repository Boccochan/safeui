// M4: a long list in a fixed-height viewport. The content is taller than the box; what is checked is
// what can be seen (rows scrolled out of view are clipped), and the rest of the screen is laid out below it.
const rows = Array.from({ length: 12 }, (_, i) => text({ id: `row-${i + 1}`, content: `Item ${i + 1}`, cols: 10 }));
const scrollList = machine({
  id: "scroll-list",
  initial: "list",
  states: {
    list: {
      view: stack({
        id: "root", padding: space(4), gap: space(3),
        children: [
          text({ id: "title", content: "Inbox", variant: "heading" }),
          stack({ id: "viewport", scroll: 100, padding: space(2), gap: space(1), children: rows }),
          button({ id: "more", label: "Load more", onPress: "more" }),
        ],
      }),
      on: { more: "list" },
    },
  },
});

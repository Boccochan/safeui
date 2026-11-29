// M4: data-driven text. `name` is a bounded text (12 narrow characters), so its worst case is known: the
// card's 12-column box fits it exactly. `bio` may be wider than its box; the author chose to clip it.
const profileCard = machine({
  id: "profile-card",
  initial: "card",
  context: {
    name: t.text({ value: "Ann", maxLen: 12, narrow: true }),
    bio: t.text({ value: "Loves hiking", maxLen: 40 }),
  },
  states: {
    card: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "name", content: [val({ key: "name" })], cols: 12, variant: "heading" }),
          text({ id: "bio", content: [val({ key: "bio" })], cols: 24, overflow: "ellipsis", variant: "caption" }),
          button({ id: "edit", label: "Edit", onPress: "edit" }),
        ],
      }),
      on: { edit: "card" },
    },
  },
});

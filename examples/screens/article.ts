const article = machine({
  id: "article",
  initial: "reading",
  states: {
    reading: {
      view: stack({
        id: "root",
        padding: space(4),
        gap: space(2),
        children: [
          text({ id: "headline", content: "Release notes", variant: "heading", color: color("primary") }),
          text({ id: "byline", content: "Published by the team", variant: "caption" }),
          text({
            id: "summary",
            content: "This release adds typography variants and word wrapping so longer copy can be checked.",
            cols: 28,
            wrap: true,
          }),
          button({ id: "more", label: "Read more", onPress: "more" }),
        ],
      }),
      on: { more: "reading" },
    },
  },
});

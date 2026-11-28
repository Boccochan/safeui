// Pictures and icons (SUI-SPEC-M-IMAGE): fixed-size images from rules.yaml `assets`, alt text required,
// icons from a fixed glyph set with an accessible label.
const photo = (n) => image({ id: `p${n}`, asset: `photo-${n}`, alt: `Holiday photo ${n}`, width: 96, height: 96 });
const photos = machine({
  id: "photos",
  initial: "main",
  states: {
    main: {
      view: stack({ id: "root", padding: space(3), gap: space(2), children: [
        row({ id: "head", gap: space(2), align: "center", children: [
          icon({ id: "i-menu", name: "menu", label: "Menu" }),
          text({ id: "title", content: "Holiday", variant: "heading" }),
          icon({ id: "i-search", name: "search", label: "Search" }),
        ] }),
        row({ id: "r1", gap: space(2), children: [photo(1), photo(2), photo(3)] }),
        row({ id: "r2", gap: space(2), children: [photo(4), photo(5), photo(6)] }),
        row({ id: "bar", gap: space(3), align: "center", children: [
          icon({ id: "i-star", name: "star", label: "Favourite" }),
          button({ id: "share", label: "Share", onPress: "share" }),
        ] }),
      ] }),
      on: { share: "main" },
    },
  },
});

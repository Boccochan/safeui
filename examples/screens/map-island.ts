// M7: a map is an existing component the checker cannot look inside. It is declared as an island: a fixed box,
// an accessible name, the events it may send, and the contract test that keeps the trust honest.
const mapScreen = machine({
  id: "map-screen",
  initial: "map",
  states: {
    map: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "title", content: "Nearby", variant: "heading" }),
          island({
            id: "map", component: "map", width: 280, height: 200, label: "Map of nearby shops",
            role: "application", events: ["pick-shop"], tested: "tests/map.contract.ts",
          }),
          button({ id: "back", label: "Back", onPress: "back" }),
        ],
      }),
      on: { "pick-shop": "map", back: "map" },
    },
  },
});

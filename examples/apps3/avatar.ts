// Choosing a profile picture. The app never sees the file: the host opens its picker, reports the file's media type and
// size, and the library judges them against what the app declared. Every screen that shows the pick must say something
// when it is ready, of the wrong type or too big, so no choice of file can leave the user without an answer.
const avatar = machine({
  id: "avatar",
  initial: "profile",
  context: { saved: t.choice({ value: "no", options: ["no", "yes"] }) },
  files: { photo: fileInput({ pick: "choose", accept: ["image/png", "image/jpeg"], maxKb: 512 }) },
  scenarios: [
    {
      name: "a good picture, a wrong type, a big one",
      steps: [
        { press: "choose" },
        { file: "photo", type: "image/png", kb: 200 },
        { expect: { ctx: { photo: "ready" }, visible: ["photo-ready", "save"], hidden: ["photo-type"] } },
        { press: "choose" },
        { file: "photo", type: "application/pdf", kb: 10 },
        { expect: { ctx: { photo: "rejected.type" }, visible: ["photo-type"], hidden: ["save"] } },
        { press: "choose" },
        { file: "photo", type: "image/jpeg", kb: 513 },
        { expect: { ctx: { photo: "rejected.size" }, visible: ["photo-size"], hidden: ["save"] } },
        { file: "photo", type: "image/jpeg", kb: 512 },
        { press: "save" },
        { expect: { ctx: { photo: "ready", saved: "yes" } } },
      ],
    },
  ],
  states: {
    profile: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "title", content: "Profile picture", variant: "heading", cols: 20 }),
          button({ id: "choose", label: "Choose a picture", onPress: "choose" }),
          text({ id: "photo-ready", content: "Looks good", cols: 16, when: { key: "photo", is: "equals", value: "ready" } }),
          text({ id: "photo-type", content: "Use a PNG or JPEG picture", cols: 28, color: color("danger"), when: { key: "photo", is: "equals", value: "rejected.type" } }),
          text({ id: "photo-size", content: "The picture must be under 512 kB", cols: 34, color: color("danger"), when: { key: "photo", is: "equals", value: "rejected.size" } }),
          button({ id: "save", label: "Save", onPress: "save", when: { key: "photo", is: "equals", value: "ready" } }),
          text({ id: "saved", content: "Saved", cols: 8, when: { key: "saved", is: "equals", value: "yes" } }),
        ],
      }),
      on: { choose: "profile", save: { to: "profile", set: { saved: "yes" } } },
    },
  },
});

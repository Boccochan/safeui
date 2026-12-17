// The same screen in three languages. Messages live in catalogs; `tr` turns one into text parts that follow the locale,
// so every language is checked for width like any other text (Japanese characters take two cells), a message that is
// missing in a language is an error naming it, and the chosen language survives a reload.
const L = i18n({
  key: "lang",
  locales: {
    en: { hello: "Hello, {name}!", items: "{n} items in your cart", language: "Language", buy: "Buy" },
    ja: { hello: "{name}さん、こんにちは!", items: "カートに{n}個の商品", language: "言語", buy: "購入" },
    de: { hello: "Hallo, {name}!", items: "{n} Artikel im Warenkorb", language: "Sprache", buy: "Kaufen" },
  },
});

const greeter = machine({
  id: "greeter",
  initial: "home",
  context: {
    lang: L.locale,
    name: t.text({ value: "Yuki", maxLen: 8 }),
    n: t.int({ value: 2, min: 0, max: 99 }),
  },
  storage: { name: "greeter", version: 1, keys: ["lang"] },
  scenarios: [
    {
      name: "the language is chosen and remembered",
      steps: [
        { expect: { ctx: { lang: "en" } } },
        { input: { lang: "ja" } },
        { press: "more" },
        { expect: { ctx: { lang: "ja", n: "3" } } },
        { reload: "stored" },
        { expect: { ctx: { lang: "ja", n: "2" } } },
      ],
    },
  ],
  states: {
    home: {
      view: stack({
        id: "root", padding: space(4), gap: space(2),
        children: [
          text({ id: "hello", content: L.tr("hello", { name: val({ key: "name" }) }), cols: 33 }),
          text({ id: "items", content: L.tr("items", { n: val({ key: "n" }) }), cols: 26 }),
          row({
            id: "lang-row", gap: space(2), align: "center",
            children: [
              text({ id: "lang-label", content: L.tr("language"), cols: 10 }),
              select({ id: "lang-select", options: ["en", "ja", "de"], bind: "lang", onSelect: "lang" }),
            ],
          }),
          button({ id: "more", label: L.tr("buy"), cols: 8, onPress: "more" }),
        ],
      }),
      on: { lang: "home", more: { to: "home", set: { n: "+1" } } },
    },
  },
});

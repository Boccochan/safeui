// Japanese paragraph wrapped between characters (SUI-SPEC-M-WRAP).
const japanese = machine({
  id: "japanese",
  initial: "main",
  states: {
    main: {
      view: stack({ id: "root", padding: space(4), gap: space(3), children: [
        text({ id: "title", content: "お知らせ 📢", variant: "heading" }),
        text({ id: "body", content: "システムメンテナンスのため、2026年12月1日の午前2時から午前4時まで、サービスを一時停止します。ご不便をおかけしますが、ご理解のほどよろしくお願いいたします。", cols: 28, wrap: true }),
        text({ id: "note", content: "Café ☕ naïve — ok?", cols: 24 }),
        button({ id: "ok", label: "了解しました", onPress: "ok", background: color("primary"), color: color("white") }),
      ] }),
      on: { ok: "main" },
    },
  },
});

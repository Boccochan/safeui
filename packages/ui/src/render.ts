// Spec: SUI-SPEC-UI-RENDER. The renderer is the only place raw CSS is produced.
import type { View } from "./view.ts";

const esc = (s: string): string =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export function renderToHtml(v: View): string {
  const id = `data-safeui-id="${esc(v.id)}"`;
  switch (v.kind) {
    case "stack": {
      const bg = v.background ? `;background:${esc(String(v.background))}` : "";
      const css = `display:flex;flex-direction:column;gap:${v.gap}px${bg}`;
      return `<div ${id} style="${css}">${v.children.map(renderToHtml).join("")}</div>`;
    }
    case "text": {
      const css = v.color ? ` style="color:${esc(String(v.color))}"` : "";
      return `<span ${id}${css}>${esc(v.content)}</span>`;
    }
    case "button":
      return `<button ${id} data-safeui-on-press="${esc(v.onPress)}">${esc(v.label)}</button>`;
  }
}

---
name: safeui-rules-author
description: Turn a natural-language design rule description (palette, spacing scale, forbidden APIs, layers, viewport) into safeui.rules.yaml. Use when the user or designer states design rules in prose.
---

# Authoring safeui.rules.yaml from natural language

1. Read `schema/rules.schema.json` (fields and meaning). Unknown fields are rejected, so use only those.
2. Translate each sentence into exactly one field. Colors -> `palette` names, spacing -> `space_steps` (1 step = 4px), "never use X" -> `forbidden_apis`/`forbidden_props`, stacking order -> `layers`, target screen -> `viewport`.
3. If a sentence cannot be expressed by a field, do not invent one: list it back to the human as "not enforceable yet".
4. Write `safeui.rules.yaml` with `version: 1`, then run `safeui rules-check --rules safeui.rules.yaml` and fix every problem it prints.
5. Show the human a short mapping (sentence -> field) so they can review. The YAML is committed; checks never call the AI again.

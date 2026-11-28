---
name: safeui-repair
description: Fix SafeUI diagnostics (codes SUI0000-SUI0004) in UI code. Use when safeui check, the post-edit hook, or the safeui MCP check tool reports errors.
---

# Repairing SafeUI diagnostics

1. Run `safeui check --rules safeui.rules.yaml --format json <paths>` (or the MCP `check` tool).
2. For each diagnostic read `code`, `location`, `expected`, `found`, `help`. Use `safeui explain <CODE>` if unclear.
3. Apply the fix the `help` describes. Never silence a rule, edit rules.yaml to make a check pass, or remove tests.
4. Rerun until exit code 0. Exit code 2 means `needs_review` items remain: list them for the human, do not approve them yourself.
5. Use the MCP tools `get_rules` and `get_component_spec` to learn allowed tokens and components before writing new UI.

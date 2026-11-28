# evals

Each task: task.md (prompt for an AI agent), broken/ (typical mistake), fixed/ (reference), expect.txt (codes broken must yield).
Deterministic part is tested by cargo test; the agent loop (task.md -> agent -> safeui check) is run by a harness job and scored by pass rate and loop count.

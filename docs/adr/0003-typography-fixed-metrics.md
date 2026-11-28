# ADR 0003: Typography as fixed variants on a monospace grid

- Status: accepted (issue #5)
- Decision: text sizes come from three library-defined variants (body, heading, caption) on the
  monospace face. Each has a fixed cell width (ceil(0.6 x font size)) and line height, so text width
  is cells x cell and wrapped height is lines x line. Word wrapping is greedy at spaces inside a
  `cols` box (max 30 columns, no wide characters), which makes the line count predictable.
- Why not measure real fonts: the checker must stay deterministic and fast with no browser. A grid
  the browser demonstrably agrees with (the oracle compares 70+ rectangles, including wrapped
  heights) gives the same guarantee without font-dependent results.
- Consequences: proportional fonts, other sizes, bold width changes, hyphenation and CJK wrapping
  are out of scope. Adding them means a measured-font mode and a pinned font file, which is a
  separate decision.

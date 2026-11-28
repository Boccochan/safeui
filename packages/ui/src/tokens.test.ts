import { test } from "node:test";
import assert from "node:assert/strict";
import { space } from "./tokens.ts";

test("SUI-SPEC-UI-TOKENS: space tokens map to a 4px scale", () => {
  assert.equal(space(2), 8);
});

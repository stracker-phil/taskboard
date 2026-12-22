import { parsePrefix } from "@burrow/ui";
import { describe, expect, it } from "vitest";
import { PREFIXES, SCOPES } from "./prefixes";

describe("PREFIXES", () => {
  it.each([
    [">", "commands"],
    ["#", "issues"],
    ["/", "lists"],
  ])("reads %s as the %s prefix", (char, mode) => {
    expect(parsePrefix(`${char}sprint`, PREFIXES).prefix?.mode).toBe(mode);
  });
});

describe("SCOPES", () => {
  it("searches issues and lists in Rust by their own scope", () => {
    expect(SCOPES).toEqual({ issues: "issues", lists: "lists" });
  });
});

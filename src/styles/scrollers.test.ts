import { readSources, scrollRuleProblemsIn } from "@burrow/ui/testing";
import { describe, expect, it } from "vitest";

const stylesheets = readSources("src", { extensions: [".css"] });

describe("scroll boxes in the stylesheets", () => {
  it("scan finds the stylesheets", () => {
    expect(stylesheets.length).toBeGreaterThan(5);
  });

  it("follow the family scroll rule in every stylesheet", () => {
    expect(scrollRuleProblemsIn(stylesheets)).toEqual([]);
  });

  it("reports a box that scrolls without the scroller classes", () => {
    expect(scrollRuleProblemsIn([{ path: "planted.css", text: ".list { overflow: auto; }" }])).toHaveLength(1);
  });
});

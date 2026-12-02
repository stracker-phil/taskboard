/// <reference types="node" />
import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { scrollRuleProblems } from "@burrow/ui";
import { describe, expect, it } from "vitest";

// Read from disk: Vitest blanks every CSS module (also `?raw` ones) unless CSS processing is on.
const srcDir = resolve(process.cwd(), "src");

const stylesheets: [string, string][] = readdirSync(srcDir, { recursive: true, encoding: "utf8" })
  .filter((rel: string) => rel.endsWith(".css"))
  .map((rel: string): [string, string] => [join(srcDir, rel), readFileSync(join(srcDir, rel), "utf8")]);

describe("scroll boxes in the stylesheets", () => {
  it("scan finds the stylesheets", () => {
    expect(stylesheets.length).toBeGreaterThan(5);
  });

  it("follow the family scroll rule in every stylesheet", () => {
    const problems = stylesheets.flatMap(([path, css]) => scrollRuleProblems(css, path));
    expect(problems).toEqual([]);
  });
});

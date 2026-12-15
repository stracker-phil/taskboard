import { describe, expect, it } from "vitest";
import type { Person } from "../api";
import { matching } from "./mentions";

const person = (name: string): Person => ({ accountId: name.toLowerCase().replace(/\s+/g, "-"), name, initials: name.slice(0, 2), color: 1 });
const marta = person("Marta Klein");
const jonas = person("Jonas Reiter");

describe("matching", () => {
  const people = [marta, jonas];

  it("matches the start of the full name", () => {
    expect(matching(people, "mar")).toEqual([marta]);
  });

  it("matches the start of any word of the name", () => {
    expect(matching(people, "kl")).toEqual([marta]);
    expect(matching(people, "rei")).toEqual([jonas]);
  });

  it("matches a query that spans words from the start of the name", () => {
    expect(matching(people, "marta k")).toEqual([marta]);
  });

  it("ignores case", () => {
    expect(matching(people, "JON")).toEqual([jonas]);
  });

  it("lists everyone for an empty query", () => {
    expect(matching(people, "")).toEqual(people);
  });

  it("finds nobody when no name starts with the query", () => {
    expect(matching(people, "lein")).toEqual([]);
  });
});

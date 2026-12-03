import { describe, expect, it } from "vitest";
import { clockTime, fullDateTime } from "./relativeTime";

describe("fullDateTime", () => {
  it("spells out the local date and time down to the seconds", () => {
    const text = fullDateTime(new Date(2026, 2, 4, 14, 2, 10).toISOString());

    expect(text).toContain("2026");
    expect(text).toMatch(/14\D02\D10|2\D02\D10/);
  });
});

describe("clockTime", () => {
  it("formats the local hours and minutes of a UTC timestamp", () => {
    const iso = "2026-03-04T09:05:00Z";

    expect(clockTime(iso)).toBe(new Date(iso).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" }));
    expect(clockTime(iso)).toMatch(/\d{2}\D\d{2}/);
  });
});

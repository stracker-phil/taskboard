/// <reference types="node" />
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { paletteColors } from "@burrow/ui/testing";

const SCHEMES = ["light", "dark"] as const;

const sheets = Object.fromEntries(
  SCHEMES.map((scheme) => [scheme, readFileSync(join(resolve(process.cwd(), "src"), "styles", "palettes", `${scheme}.css`), "utf8")]),
);

// "system" is left out: its colors come from the CSS `AccentColor` keyword, which only the browser resolves.
const ACCENTS = ["orange", "gold", "red", "magenta", "purple", "indigo", "blue", "teal", "graphite"] as const;

describe.each(SCHEMES)("%s palette contrast", (scheme) => {
  const css = sheets[scheme];
  const ratio = paletteColors(css);

  describe.each(ACCENTS)("with the %s accent", (accent) => {
    const accentRatio = paletteColors(css, {
      "--accent": `var(--accent-hue-${accent})`,
      "--accent-text": `var(--accent-hue-${accent}-text)`,
    });

    it.each(["--link", "--accent-text"])("%s reads at 4.5:1 on the panel", (fg) => {
      expect(accentRatio(fg, "--panel-bg")).toBeGreaterThanOrEqual(4.5);
    });

    it("selected text reads at 4.5:1 on the selection", () => {
      expect(accentRatio("--selection-text", "--selection-bg")).toBeGreaterThanOrEqual(4.5);
    });

    it("--text-on-accent reads at 4.5:1 on --accent", () => {
      expect(accentRatio("--text-on-accent", "--accent")).toBeGreaterThanOrEqual(4.5);
    });
  });

  it.each(["--text", "--text-strong-body", "--text-secondary", "--text-tertiary", "--text-muted"])(
    "%s reads at 4.5:1 on the panel",
    (fg) => {
      expect(ratio(fg, "--panel-bg")).toBeGreaterThanOrEqual(4.5);
    },
  );

  it.each(["--text-strong-body", "--text-secondary", "--text-tertiary"])("%s reads at 4.5:1 on the sidebar", (fg) => {
    expect(ratio(fg, "--sidebar-bg")).toBeGreaterThanOrEqual(4.5);
  });

  it("muted meta text reads at 3:1 on the sidebar", () => {
    expect(ratio("--text-muted", "--sidebar-bg")).toBeGreaterThanOrEqual(3);
  });

  it("settings nav text reads at 4.5:1 on the settings nav", () => {
    expect(ratio("--text", "--settings-nav-bg")).toBeGreaterThanOrEqual(4.5);
  });

  it("settings nav headings read at 3:1 on the settings nav", () => {
    expect(ratio("--text-muted", "--settings-nav-bg")).toBeGreaterThanOrEqual(3);
  });

  it.each([
    ["--sidebar-bg", "--window-bg"],
    ["--settings-nav-bg", "--settings-chrome"],
  ])("%s is a slightly bluer %s", (tinted, base) => {
    const [r, g, b] = ratio.color(tinted);
    const [br, bg, bb] = ratio.color(base);
    expect([r, g, b]).not.toEqual([br, bg, bb]);
    expect(b - r).toBeGreaterThan(bb - br);
  });

  it.each(["todo", "progress", "review", "blocked", "done"])("the %s status pill reads at 4.5:1", (s) => {
    expect(ratio(`--status-${s}-fg`, `--status-${s}-bg`)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["open", "draft", "merged", "closed"])("the %s pull request pill reads at 4.5:1", (s) => {
    expect(ratio(`--pr-${s}-fg`, `--pr-${s}-bg`)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["pass", "fail", "pending"])("the %s check mark reads at 3:1 on the panel", (s) => {
    expect(ratio(`--pr-check-${s}`, "--panel-bg")).toBeGreaterThanOrEqual(3);
  });

  it.each([1, 2, 3, 4, 5])("epic chip %i reads at 4.5:1", (n) => {
    expect(ratio(`--epic-${n}-fg`, `--epic-${n}-bg`)).toBeGreaterThanOrEqual(4.5);
  });

  it.each(["1", "2", "neutral"])("label chip %s reads at 4.5:1", (n) => {
    expect(ratio(`--label-${n}-fg`, `--label-${n}-bg`)).toBeGreaterThanOrEqual(4.5);
  });

  it.each([
    ["--banner-info-text", "--banner-info-bg"],
    ["--banner-warn-text", "--banner-warn-bg"],
    ["--banner-error-text", "--banner-error-bg"],
    ["--button-primary-text", "--button-primary-bg"],
    ["--settings-text", "--settings-bg"],
    ["--settings-text-secondary", "--settings-bg"],
  ])("%s reads at 4.5:1 on %s", (fg, bg) => {
    expect(ratio(fg, bg)).toBeGreaterThanOrEqual(4.5);
  });

  it("tertiary settings text reads at 3:1 on the settings page", () => {
    expect(ratio("--settings-text-tertiary", "--settings-bg")).toBeGreaterThanOrEqual(3);
  });
});

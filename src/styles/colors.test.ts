import { accentHueTokens, PALETTE_TOKENS } from "@burrow/ui";
import { colorLiteralProblems, paletteProblems, readSources } from "@burrow/ui/testing";
import { describe, expect, it } from "vitest";

const palettesDir = "src/styles/palettes/";

const all = readSources("src");
const paletteFiles = all.filter(({ path }) => path.startsWith(palettesDir) && path.endsWith(".css"));
const scanned = all.filter(({ path }) => !path.startsWith(palettesDir) && !/\.test\.tsx?$/.test(path) && !path.endsWith("types.gen.ts"));

describe("color literals", () => {
  it("scan finds the stylesheets and the sources", () => {
    expect(scanned.filter(({ path }) => path.endsWith(".css")).length).toBeGreaterThan(1);
    expect(scanned.length).toBeGreaterThan(10);
  });

  it("live only in the palette files", () => {
    expect(colorLiteralProblems(scanned)).toEqual([]);
  });

  it("are reported in a stylesheet outside the palettes", () => {
    expect(colorLiteralProblems([{ path: "planted.css", text: "a { color: #fa8d3e; }" }])).toEqual(["planted.css: #fa8d3e"]);
  });
});

describe("palette files", () => {
  it("include the light and the dark palette", () => {
    const names = paletteFiles.map(({ path }) => path.slice(palettesDir.length));
    expect(names).toEqual(expect.arrayContaining(["light.css", "dark.css"]));
  });

  it("define the same custom properties, with every @burrow/ui token and accent hue", () => {
    expect(paletteProblems(paletteFiles)).toEqual([]);
  });

  it("are reported when one lacks a token or defines other properties than the first", () => {
    const planted = [
      { path: "full.css", text: ":root {\n  --own: red;\n}" },
      { path: "empty.css", text: ":root {\n}" },
    ];

    expect(paletteProblems(planted)).toEqual(
      expect.arrayContaining([
        `empty.css: missing ${PALETTE_TOKENS[0]}`,
        `empty.css: missing ${accentHueTokens()[0]}`,
        "empty.css: defines other properties than full.css",
      ]),
    );
  });
});

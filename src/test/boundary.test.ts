import { readSources, tauriImportOffenders } from "@burrow/ui/testing";
import { describe, expect, it } from "vitest";

const files = readSources("src", {
  extensions: [".ts", ".tsx"],
  skip: (path) => /\.test\.|^src\/test\/|^src\/test-setup\.ts$|\.gen\.ts$|\.d\.ts$/.test(path),
});

const allowed = (path: string) => path === "src/api/index.ts" || /^src\/[^/]+\/api\.ts$/.test(path);

describe("module boundaries", () => {
  it("finds the sources it checks", () => {
    expect(files.length).toBeGreaterThan(15);
    expect(files.map((file) => file.path)).toContain("src/api/index.ts");
  });

  it("keeps Tauri imports in src/api/index.ts and src/<module>/api.ts", () => {
    expect(tauriImportOffenders(files, allowed)).toEqual([]);
  });

  it("reports a Tauri import outside the api modules", () => {
    const text = 'import { invoke } from "@tauri-apps/api/core";';
    const planted = ["src/api/index.ts", "src/pins/api.ts", "src/pins/PinnedView.tsx"].map((path) => ({ path, text }));

    expect(tauriImportOffenders(planted, allowed)).toEqual(["src/pins/PinnedView.tsx"]);
  });
});

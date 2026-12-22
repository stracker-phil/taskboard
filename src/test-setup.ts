import "@testing-library/jest-dom/vitest";
import { afterEach, beforeEach, vi } from "vitest";
import { cleanup, configure } from "@testing-library/react";
import { installDomStubs, resetWindowState } from "@burrow/ui/testing";

// `waitFor`/`findBy` wait longer than the 1 s default: a full parallel run slows the heavy view tests.
configure({ asyncUtilTimeout: 3000 });

installDomStubs();

afterEach(cleanup);

// @burrow/ui keeps the open menu, toasts, questions, overlays and more as its own window state. It also forgets
// every autosave: one a module still holds (`state/slices/places.ts`) saves after its delay, but no longer
// because the window hides.
afterEach(resetWindowState);

// The core scopes, imported lazily so a test file's `vi.mock("../api")` is already in place when the store loads.
beforeEach(async () => {
  const { registerCoreScopes } = await import("./commands");
  registerCoreScopes();
});

// A fresh stub per test: `userEvent.setup()` replaces `navigator.clipboard` for the rest of the file.
beforeEach(() => {
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText: vi.fn().mockResolvedValue(undefined) },
  });
});

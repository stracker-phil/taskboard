import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Modal, useOverlay } from "@burrow/ui";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api } from "../api";
import { installCommands, useCommandKeys } from ".";

const mocked = vi.mocked(api, true);

function Keys() {
  useCommandKeys();
  return (
    <>
      <input className="input settings-nav-search" aria-label="Search Settings" />
      <input aria-label="Field" />
      <button type="button">Other</button>
    </>
  );
}

function Popover() {
  useOverlay("popover");
  return null;
}

async function renderKeys(overlay: ReactNode = null) {
  render(
    <>
      <Keys />
      {overlay}
    </>,
  );
  await waitFor(() => expect(mocked.listen).toHaveBeenCalledWith("keybindings_changed", expect.any(Function)));
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  installCommands("main");
});

describe("Settings window keys", () => {
  describe("in the Settings window", () => {
    beforeEach(() => {
      installCommands("settings");
    });

    it("closes the window on Escape", async () => {
      await renderKeys();

      await userEvent.keyboard("{Escape}");

      expect(mocked.runCommand).toHaveBeenCalledWith("window:close");
    });

    it("keeps the window open on Escape while a text field has focus", async () => {
      await renderKeys();
      await userEvent.click(screen.getByRole("textbox", { name: "Field" }));

      await userEvent.keyboard("{Escape}");

      expect(mocked.runCommand).not.toHaveBeenCalled();
    });

    it("keeps the window open on Escape while a popover is open", async () => {
      await renderKeys(<Popover />);

      await userEvent.keyboard("{Escape}");

      expect(mocked.runCommand).not.toHaveBeenCalled();
    });

    it("lets an open dialog take Escape and keeps the window open", async () => {
      const onClose = vi.fn();
      await renderKeys(<Modal onClose={onClose} label="Rename"><button type="button">OK</button></Modal>);

      await userEvent.keyboard("{Escape}");

      expect(onClose).toHaveBeenCalled();
      expect(mocked.runCommand).not.toHaveBeenCalled();
    });

    it("focuses the search field on ⌘F", async () => {
      await renderKeys();

      await userEvent.keyboard("{Meta>}f{/Meta}");

      expect(screen.getByRole("textbox", { name: "Search Settings" })).toHaveFocus();
    });
  });

  describe("in the Taskboard window", () => {
    beforeEach(() => {
      installCommands("main");
    });

    it("leaves Escape alone", async () => {
      await renderKeys();

      await userEvent.keyboard("{Escape}");

      expect(mocked.runCommand).not.toHaveBeenCalled();
    });

    it("leaves ⌘F alone", async () => {
      await renderKeys();

      await userEvent.keyboard("{Meta>}f{/Meta}");

      expect(screen.getByRole("textbox", { name: "Search Settings" })).not.toHaveFocus();
    });
  });
});

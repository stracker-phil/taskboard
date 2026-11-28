import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { resetStore, useStore } from "../state/store";
import { Modal } from "./Modal";

function Host() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Open
      </button>
      {open && (
        <Modal role="alertdialog" labelledBy="t" onClose={() => setOpen(false)}>
          <h2 id="t">Delete it?</h2>
          <button type="button">First</button>
          <button type="button">Last</button>
        </Modal>
      )}
    </>
  );
}

describe("Modal", () => {
  it("focuses its first control when it opens", async () => {
    render(<Host />);

    await userEvent.click(screen.getByRole("button", { name: "Open" }));

    expect(screen.getByRole("alertdialog", { name: "Delete it?" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "First" })).toHaveFocus();
  });

  it("closes on Escape and returns focus to the opener", async () => {
    render(<Host />);
    await userEvent.click(screen.getByRole("button", { name: "Open" }));

    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open" })).toHaveFocus();
  });

  it("closes when the scrim is pressed", async () => {
    render(<Host />);
    await userEvent.click(screen.getByRole("button", { name: "Open" }));

    await userEvent.pointer({ keys: "[MouseLeft]", target: screen.getByRole("alertdialog").parentElement as HTMLElement });

    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });

  it("stays open when the sheet itself is pressed", async () => {
    render(<Host />);
    await userEvent.click(screen.getByRole("button", { name: "Open" }));

    await userEvent.click(screen.getByRole("heading", { name: "Delete it?" }));

    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
  });

  describe("Escape with several overlays open", () => {
    function Stack() {
      const [oldest, setOldest] = useState(true);
      const [newest, setNewest] = useState(true);
      return (
        <>
          {oldest && (
            <Modal labelledBy="a" onClose={() => setOldest(false)}>
              <h2 id="a">Oldest sheet</h2>
            </Modal>
          )}
          {newest && (
            <Modal labelledBy="b" onClose={() => setNewest(false)}>
              <h2 id="b">Newest sheet</h2>
            </Modal>
          )}
        </>
      );
    }

    afterEach(() => resetStore());

    it("closes only the newest sheet, then the next one on the next Escape", async () => {
      render(<Stack />);

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("dialog", { name: "Newest sheet" })).not.toBeInTheDocument();
      expect(screen.getByRole("dialog", { name: "Oldest sheet" })).toBeInTheDocument();
      await userEvent.keyboard("{Escape}");
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    });

    it("leaves the sheet open while the command palette is open over it", async () => {
      resetStore({ paletteOpen: true });
      render(<Stack />);

      await userEvent.keyboard("{Escape}");

      expect(screen.getByRole("dialog", { name: "Newest sheet" })).toBeInTheDocument();
      expect(screen.getByRole("dialog", { name: "Oldest sheet" })).toBeInTheDocument();
    });

    it("closes the sheet on Escape once the palette is closed again", async () => {
      resetStore({ paletteOpen: true });
      render(<Stack />);
      act(() => useStore.getState().setPaletteOpen(false));

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("dialog", { name: "Newest sheet" })).not.toBeInTheDocument();
    });
  });

  it("adds its className to the sheet", () => {
    render(
      <Modal labelledBy="t" className="wide-sheet" onClose={() => {}}>
        <h2 id="t">Wide</h2>
      </Modal>,
    );

    expect(screen.getByRole("dialog", { name: "Wide" })).toHaveClass("dialog", "sheet", "wide-sheet");
  });

  it("keeps Tab inside, wrapping from the last control to the first and back", async () => {
    render(<Host />);
    await userEvent.click(screen.getByRole("button", { name: "Open" }));

    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Last" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "First" })).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(screen.getByRole("button", { name: "Last" })).toHaveFocus();
  });
});

import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { TextFilter } from "./TextFilter";

function Harness({ onEnter, onChange, label }: { onEnter?: (text: string, backwards: boolean) => void; onChange?: (text: string) => void; label?: string }) {
  const [value, setValue] = useState("");
  return (
    <TextFilter
      value={value}
      label={label}
      onEnter={onEnter}
      onChange={(text) => {
        setValue(text);
        onChange?.(text);
      }}
    />
  );
}

const field = (name = "Filter this view") => screen.getByRole("textbox", { name });

describe("TextFilter", () => {
  it("is named Filter this view by default", () => {
    render(<Harness />);

    expect(field()).toHaveAttribute("placeholder", "Filter this view");
  });

  it("takes its name from the label", () => {
    render(<Harness label="Find in this issue" />);

    expect(field("Find in this issue")).toBeInTheDocument();
    expect(screen.queryByRole("textbox", { name: "Filter this view" })).not.toBeInTheDocument();
  });

  describe("typing", () => {
    it("reports the typed text once after the debounce and keeps it when the parent echoes it back", async () => {
      const onChange = vi.fn();
      render(<Harness onChange={onChange} />);

      await userEvent.type(field(), "foo");

      await waitFor(() => expect(onChange).toHaveBeenCalledWith("foo"));
      expect(onChange).toHaveBeenCalledTimes(1);
      expect(field()).toHaveValue("foo");
    });
  });

  describe("a value changed from outside", () => {
    it("shows it and does not report the old text again", async () => {
      const onChange = vi.fn();
      const { rerender } = render(<TextFilter value="" onChange={onChange} />);
      await userEvent.type(field(), "foo");
      await waitFor(() => expect(onChange).toHaveBeenCalledWith("foo"));
      rerender(<TextFilter value="foo" onChange={onChange} />);
      onChange.mockClear();

      rerender(<TextFilter value="" onChange={onChange} />);

      expect(field()).toHaveValue("");
      await new Promise((resolve) => setTimeout(resolve, 200));
      expect(onChange).not.toHaveBeenCalled();
      expect(field()).toHaveValue("");
    });
  });

  describe("Enter", () => {
    it("reports the typed text, not backwards", async () => {
      const onEnter = vi.fn();
      render(<Harness onEnter={onEnter} />);

      await userEvent.type(field(), "payment{Enter}");

      expect(onEnter).toHaveBeenCalledWith("payment", false);
    });

    it("is not reported while an input method is composing text", async () => {
      const onEnter = vi.fn();
      render(<Harness onEnter={onEnter} />);
      await userEvent.type(field(), "payment");

      fireEvent.keyDown(field(), { key: "Enter", isComposing: true });

      expect(onEnter).not.toHaveBeenCalled();
    });

    it("reports backwards with Shift", async () => {
      const onEnter = vi.fn();
      render(<Harness onEnter={onEnter} />);

      await userEvent.type(field(), "payment{Shift>}{Enter}{/Shift}");

      expect(onEnter).toHaveBeenCalledWith("payment", true);
    });
  });

  describe("Escape", () => {
    it("clears the text and reports an empty one", async () => {
      const onChange = vi.fn();
      render(<Harness onChange={onChange} />);
      await userEvent.type(field(), "payment");

      await userEvent.keyboard("{Escape}");

      expect(field()).toHaveValue("");
      expect(onChange).toHaveBeenLastCalledWith("");
    });

    it("keeps the focus while it clears", async () => {
      render(<Harness />);
      await userEvent.type(field(), "payment{Escape}");

      expect(field()).toHaveFocus();
    });

    it("leaves an empty field", async () => {
      render(<Harness />);
      await userEvent.click(field());
      expect(field()).toHaveFocus();

      await userEvent.keyboard("{Escape}");

      expect(field()).not.toHaveFocus();
    });
  });
});

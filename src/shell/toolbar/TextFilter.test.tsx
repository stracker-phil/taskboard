import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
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

const field = (name = "Filter this view") => screen.getByRole("searchbox", { name });

const type = (text: string) => fireEvent.change(field(), { target: { value: text } });

const pastDebounce = () => act(() => vi.advanceTimersByTimeAsync(200));

describe("TextFilter", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("is named Filter this view by default", () => {
    render(<Harness />);

    expect(field()).toHaveAttribute("placeholder", "Filter this view");
  });

  it("takes its name from the label", () => {
    render(<Harness label="Find in this issue" />);

    expect(field("Find in this issue")).toBeInTheDocument();
    expect(screen.queryByRole("searchbox", { name: "Filter this view" })).not.toBeInTheDocument();
  });

  it("shows the status it is given", () => {
    render(<TextFilter value="zebra" onChange={vi.fn()} status="1/3" />);

    expect(screen.getByText("1/3")).toBeInTheDocument();
  });

  describe("typing", () => {
    it("reports the typed text only after the debounce and keeps it when the parent echoes it back", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      const onChange = vi.fn();
      render(<Harness onChange={onChange} />);

      type("foo");
      expect(onChange).not.toHaveBeenCalled();
      await pastDebounce();

      expect(onChange).toHaveBeenLastCalledWith("foo");
      expect(field()).toHaveValue("foo");
    });
  });

  describe("a value changed from outside", () => {
    it("replaces the draft, which is then not reported", async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      const onChange = vi.fn();
      const { rerender } = render(<TextFilter value="" onChange={onChange} />);
      type("foo");

      rerender(<TextFilter value="bar" onChange={onChange} />);
      await pastDebounce();

      expect(field()).toHaveValue("bar");
      expect(onChange).not.toHaveBeenCalled();
    });
  });

  describe("Enter", () => {
    it("reports a pending draft before it hands the text to onEnter, not backwards", () => {
      const reported: unknown[][] = [];
      render(<Harness onChange={(text) => reported.push(["change", text])} onEnter={(text, backwards) => reported.push(["enter", text, backwards])} />);
      type("payment");

      fireEvent.keyDown(field(), { key: "Enter" });

      expect(reported).toEqual([
        ["change", "payment"],
        ["enter", "payment", false],
      ]);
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
    it("clears the text and reports an empty one at once", async () => {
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

    it.each([
      ["isComposing", "", { isComposing: true }],
      ["isComposing", "payment", { isComposing: true }],
      ["WebKit's key code 229", "", { keyCode: 229 }],
      ["WebKit's key code 229", "payment", { keyCode: 229 }],
    ])("keeps the focus when it only ends a composition (%s, text '%s')", async (_name, text, composition) => {
      render(<Harness />);
      await userEvent.click(field());
      type(text);

      fireEvent.keyDown(field(), { key: "Escape", ...composition });

      expect(field()).toHaveFocus();
      expect(field()).toHaveValue(text);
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

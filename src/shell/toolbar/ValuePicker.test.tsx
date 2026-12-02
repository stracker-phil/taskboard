import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Popover } from "@burrow/ui";
import { useRef, useState } from "react";
import { describe, expect, it, vi } from "vitest";
import type { Choice } from "../../api";
import { ValuePicker } from "./ValuePicker";

const CHOICES: Choice[] = [
  { id: "1", name: "To Do" },
  { id: "3", name: "In Progress" },
  { id: "4", name: "Done" },
];

function setup(selected: string[] = [], choices: Choice[] = CHOICES) {
  const onChange = vi.fn();
  render(
    <div>
      <p>Elsewhere</p>
      <ValuePicker id="values" choices={choices} selected={selected} onChange={onChange} />
    </div>,
  );
  return { onChange, field: screen.getByRole("button", { name: /./, expanded: false }) };
}

const optionNames = () => screen.getAllByRole("option").map((o) => o.textContent);

describe("ValuePicker", () => {
  describe("the field", () => {
    it("asks to choose when nothing is picked", () => {
      const { field } = setup();

      expect(field).toHaveTextContent("Choose…");
      expect(field).toHaveAttribute("aria-haspopup", "listbox");
    });

    it("shows its own placeholder when nothing is picked", () => {
      render(<ValuePicker id="values" choices={CHOICES} selected={[]} onChange={vi.fn()} placeholder="None" />);

      expect(screen.getByRole("button")).toHaveTextContent("None");
      expect(screen.getByRole("button")).not.toHaveTextContent("Choose…");
    });

    it("shows the picked names instead of its placeholder", () => {
      render(<ValuePicker id="values" choices={CHOICES} selected={["4"]} onChange={vi.fn()} placeholder="None" />);

      expect(screen.getByRole("button")).toHaveTextContent("Done");
      expect(screen.getByRole("button")).not.toHaveTextContent("None");
    });

    it("shows a single picked name without a count", () => {
      const { field } = setup(["3"]);

      expect(field).toHaveTextContent("In Progress");
      expect(field).not.toHaveTextContent("1");
    });

    it("joins several picked names and shows how many", () => {
      const { field } = setup(["1", "4"]);

      expect(field).toHaveTextContent("To Do, Done");
      expect(field).toHaveTextContent("2");
    });

    it("falls back to the raw value for a value no choice has", () => {
      const { field } = setup(["gone"]);

      expect(field).toHaveTextContent("gone");
    });
  });

  describe("with a summary", () => {
    it("shows the summary instead of the picked names, without a count", () => {
      render(<ValuePicker id="values" choices={CHOICES} selected={["1", "4"]} onChange={vi.fn()} summary="All except In Progress" />);

      const field = screen.getByRole("button");
      expect(field).toHaveTextContent("All except In Progress");
      expect(field).not.toHaveTextContent("To Do, Done");
      expect(field).not.toHaveTextContent("2");
    });

    it("still ticks values in the panel", async () => {
      const onChange = vi.fn();
      render(<ValuePicker id="values" choices={CHOICES} selected={["1"]} onChange={onChange} summary="Only To Do" />);

      await userEvent.click(screen.getByRole("button"));
      await userEvent.click(screen.getByRole("option", { name: "Done" }));

      expect(onChange).toHaveBeenLastCalledWith(["1", "4"]);
    });
  });

  describe("the panel", () => {
    it("opens on click with the search box focused", async () => {
      const { field } = setup();

      await userEvent.click(field);

      expect(field).toHaveAttribute("aria-expanded", "true");
      expect(screen.getByRole("listbox")).toHaveAttribute("aria-multiselectable", "true");
      expect(screen.getByLabelText("Search values")).toHaveFocus();
      expect(optionNames()).toEqual(["To Do", "In Progress", "Done"]);
    });

    it("marks the picked options as selected and lists them first", async () => {
      const { field } = setup(["4", "1"]);

      await userEvent.click(field);

      expect(optionNames()).toEqual(["To Do", "Done", "In Progress"]);
      expect(screen.getByRole("option", { name: "Done" })).toHaveAttribute("aria-selected", "true");
      expect(screen.getByRole("option", { name: "In Progress" })).toHaveAttribute("aria-selected", "false");
    });

    it("closes when the field is clicked again", async () => {
      const { field } = setup();
      await userEvent.click(field);

      await userEvent.click(field);

      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    });

    it("closes on a mousedown outside", async () => {
      const { field } = setup();
      await userEvent.click(field);

      await userEvent.click(screen.getByText("Elsewhere"));

      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    });

    it("stays open on a mousedown inside", async () => {
      const { field } = setup();
      await userEvent.click(field);

      await userEvent.click(screen.getByLabelText("Search values"));

      expect(screen.getByRole("listbox")).toBeInTheDocument();
    });

    it("closes on Escape and returns focus to the field", async () => {
      const { field } = setup();
      await userEvent.click(field);

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
      expect(field).toHaveFocus();
    });
  });

  describe("inside a popover", () => {
    function InPopover({ onClose }: { onClose: () => void }) {
      const anchor = useRef<HTMLButtonElement>(null);
      return (
        <div>
          <p>Elsewhere</p>
          <button ref={anchor} type="button">Filter</button>
          <Popover label="Filter" anchor={anchor} onClose={onClose}>
            <ValuePicker id="values" choices={CHOICES} selected={[]} onChange={vi.fn()} />
          </Popover>
        </div>
      );
    }
    const openList = async (onClose: () => void) => {
      render(<InPopover onClose={onClose} />);
      await userEvent.click(screen.getByRole("button", { name: /Choose/ }));
    };

    it("closes only the list on Escape and leaves the popover open", async () => {
      const onClose = vi.fn();
      await openList(onClose);

      await userEvent.keyboard("{Escape}");

      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
      expect(screen.getByRole("dialog", { name: "Filter" })).toBeInTheDocument();
      expect(onClose).not.toHaveBeenCalled();
    });

    it("closes the popover on the next Escape", async () => {
      const onClose = vi.fn();
      await openList(onClose);
      await userEvent.keyboard("{Escape}");

      await userEvent.keyboard("{Escape}");

      expect(onClose).toHaveBeenCalled();
    });

    it("closes the list on a press outside", async () => {
      await openList(vi.fn());

      await userEvent.click(screen.getByText("Elsewhere"));

      expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    });
  });

  describe("picking", () => {
    it("reports a ticked value together with the picked ones, in the choices' order", async () => {
      const { field, onChange } = setup(["4"]);
      await userEvent.click(field);

      await userEvent.click(screen.getByRole("option", { name: "To Do" }));

      expect(onChange).toHaveBeenLastCalledWith(["1", "4"]);
    });

    it("reports the remaining values when a picked one is unticked", async () => {
      const { field, onChange } = setup(["1", "4"]);
      await userEvent.click(field);

      await userEvent.click(screen.getByRole("option", { name: "To Do" }));

      expect(onChange).toHaveBeenLastCalledWith(["4"]);
    });

    it("reports an empty list when the last value is unticked", async () => {
      const { field, onChange } = setup(["3"]);
      await userEvent.click(field);

      await userEvent.click(screen.getByRole("option", { name: "In Progress" }));

      expect(onChange).toHaveBeenLastCalledWith([]);
    });
  });

  describe("a stable order while open", () => {
    function Stateful({ initial }: { initial: string[] }) {
      const [selected, setSelected] = useState(initial);
      return <ValuePicker id="values" choices={CHOICES} selected={selected} onChange={setSelected} />;
    }
    const openStateful = async (initial: string[]) => {
      render(<Stateful initial={initial} />);
      await userEvent.click(screen.getByRole("button", { expanded: false }));
    };

    it("keeps the option under the cursor when a value is ticked", async () => {
      await openStateful(["4"]);
      const toDo = screen.getByRole("option", { name: "To Do" });

      await userEvent.click(toDo);

      expect(toDo).toHaveAttribute("aria-selected", "true");
      expect(optionNames()).toEqual(["Done", "To Do", "In Progress"]);
    });

    it("keeps the option under the cursor when a picked value is unticked, so the same spot ticks it again", async () => {
      await openStateful(["4"]);

      await userEvent.click(screen.getByRole("option", { name: "Done" }));
      expect(optionNames()).toEqual(["Done", "To Do", "In Progress"]);
      await userEvent.click(screen.getAllByRole("option")[0]);

      expect(screen.getByRole("option", { name: "Done" })).toHaveAttribute("aria-selected", "true");
    });

    it("lists the values picked meanwhile first once the list is reopened", async () => {
      await openStateful(["4"]);
      await userEvent.click(screen.getByRole("option", { name: "In Progress" }));
      await userEvent.click(screen.getByRole("option", { name: "Done" }));
      const field = screen.getByRole("button", { expanded: true });

      await userEvent.click(field);
      await userEvent.click(field);

      expect(optionNames()).toEqual(["In Progress", "To Do", "Done"]);
    });
  });

  describe("search", () => {
    it("filters the options by name, ignoring case", async () => {
      const { field } = setup();
      await userEvent.click(field);

      await userEvent.type(screen.getByLabelText("Search values"), "pRoG");

      expect(optionNames()).toEqual(["In Progress"]);
    });

    it("finds an epic by the key in its label", async () => {
      const { field } = setup([], [
        { id: "NW-1020", name: "NW-1020 · Payment page" },
        { id: "NW-1021", name: "NW-1021 · Search" },
      ]);
      await userEvent.click(field);

      await userEvent.type(screen.getByLabelText("Search values"), "nw-1020");

      expect(optionNames()).toEqual(["NW-1020 · Payment page"]);
    });

    it("says so when no value matches", async () => {
      const { field } = setup();
      await userEvent.click(field);

      await userEvent.type(screen.getByLabelText("Search values"), "zzz");

      expect(screen.getByText("No value matches.")).toBeInTheDocument();
      expect(screen.queryAllByRole("option")).toHaveLength(0);
    });
  });
});

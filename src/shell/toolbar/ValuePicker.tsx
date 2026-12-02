import { Check, ChevronDown, Search } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { isTopOverlay, useOverlay } from "@burrow/ui";
import type { Choice } from "../../api";

interface Props {
  id: string;
  choices: Choice[];
  selected: string[];
  /** Runs on every tick, so the view refreshes as values are picked. */
  onChange: (values: string[]) => void;
  /** What the field says while nothing is picked. */
  placeholder?: string;
  /** Replaces the picked names on the field, e.g. "All except Test". */
  summary?: string;
}

/** A condition's values: the field shows the picked names; clicking it opens a searchable list with a
 *  checkbox per value. As many values as wanted; each tick applies at once. */
export function ValuePicker({ id, choices, selected, onChange, placeholder = "Choose…", summary }: Props) {
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState("");
  // The values picked when the list opened lead it; ticking one only changes its box, never the order.
  const [leading, setLeading] = useState<string[]>([]);
  const rootRef = useRef<HTMLDivElement>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const fieldRef = useRef<HTMLButtonElement>(null);
  useOverlay("popover", panelRef, open);

  useEffect(() => {
    if (!open) return;
    searchRef.current?.focus();
    const onPress = (e: MouseEvent) => {
      if (isTopOverlay(panelRef.current) && !rootRef.current?.contains(e.target as Node)) setOpen(false);
    };
    // Capture phase, stopped here: the sheet or popover the picker sits in stays open.
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.isComposing || !isTopOverlay(panelRef.current)) return;
      e.stopPropagation();
      setOpen(false);
      fieldRef.current?.focus();
    };
    document.addEventListener("mousedown", onPress);
    window.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("mousedown", onPress);
      window.removeEventListener("keydown", onKey, true);
    };
  }, [open]);

  const names = selected.map((value) => choices.find((c) => c.id === value)?.name ?? value);
  const needle = search.trim().toLowerCase();
  const shown = needle ? choices.filter((c) => c.name.toLowerCase().includes(needle)) : choices;
  const ordered = [...shown.filter((c) => leading.includes(c.id)), ...shown.filter((c) => !leading.includes(c.id))];
  const toggle = (value: string) =>
    onChange(selected.includes(value) ? selected.filter((v) => v !== value) : choices.map((c) => c.id).filter((c) => c === value || selected.includes(c)));

  return (
    <div ref={rootRef} className="value-picker">
      <button
        ref={fieldRef}
        id={id}
        type="button"
        className="condition-row__value value-picker__field"
        aria-haspopup="listbox"
        aria-expanded={open}
        title={summary ?? names.join(", ")}
        onClick={() => {
          if (!open) setLeading(selected);
          setOpen(!open);
        }}
      >
        <span className="value-picker__names">{summary ?? (names.length > 0 ? names.join(", ") : placeholder)}</span>
        {summary === undefined && names.length > 1 && <span className="value-picker__count">{names.length}</span>}
        <ChevronDown size={13} strokeWidth={2} aria-hidden="true" />
      </button>
      {open && (
        <div ref={panelRef} className="value-picker__panel">
          <label className="value-picker__search">
            <Search size={13} strokeWidth={2} aria-hidden="true" />
            <input ref={searchRef} aria-label="Search values" placeholder="Search" value={search} onChange={(e) => setSearch(e.target.value)} />
          </label>
          <div className="value-picker__list scroller" role="listbox" aria-multiselectable="true" aria-label="Values">
            {ordered.length === 0 && <p className="value-picker__empty">No value matches.</p>}
            {ordered.map((choice) => {
              const on = selected.includes(choice.id);
              return (
                <button key={choice.id} type="button" role="option" aria-selected={on} className="value-picker__option" onClick={() => toggle(choice.id)}>
                  <span className={on ? "value-picker__box value-picker__box--on" : "value-picker__box"} aria-hidden="true">
                    {on && <Check size={11} strokeWidth={3} />}
                  </span>
                  <span className="value-picker__name">{choice.name}</span>
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}

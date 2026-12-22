import { type KeyboardEvent, type Ref, useEffect, useState } from "react";
import { SearchField } from "@burrow/ui";
import { useShortcuts } from "../../commands/useShortcuts";

const DEBOUNCE_MS = 80;

interface Props {
  value: string;
  onChange: (text: string) => void;
  inputRef?: Ref<HTMLInputElement>;
  /** The placeholder and the field's name. */
  label?: string;
  /** Enter (backwards with ⇧), with the text as typed. */
  onEnter?: (text: string, backwards: boolean) => void;
  /** Shown at the field's end, in a slot that keeps its width. */
  status?: string;
}

/** The text field of the toolbar ("Filter this view") and the Issue view's find. Escape clears it, then leaves it. */
export function TextFilter({ value, onChange, inputRef, label = "Filter this view", onEnter, status }: Props) {
  const [draft, setDraft] = useState(value);
  // The value the field last saw; one it didn't report itself (Clear search) replaces what was typed.
  const [known, setKnown] = useState(value);
  if (value !== known) {
    setKnown(value);
    setDraft(value);
  }
  const { title } = useShortcuts();
  useEffect(() => {
    if (draft === value) return;
    const timer = setTimeout(() => {
      setKnown(draft);
      onChange(draft);
    }, DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [draft, value, onChange]);

  const report = (text: string) => {
    setKnown(text);
    onChange(text);
  };
  const type = (text: string) => {
    setDraft(text);
    if (!text) report("");
  };
  const enter = (text: string, backwards: boolean) => {
    if (text !== value) report(text);
    onEnter?.(text, backwards);
  };
  // The field keeps the Escape that clears it, so one that arrives here finds nothing to clear.
  const leave = (e: KeyboardEvent<HTMLElement>) => {
    // WebKit reports the key press that ends a composition with `isComposing` false and key code 229.
    if (e.nativeEvent.isComposing || e.nativeEvent.keyCode === 229) return;
    if (e.key === "Escape" && e.target instanceof HTMLElement) e.target.blur();
  };

  return (
    <div className="text-filter" title={title(label, "toolbar.search")} onKeyDown={leave}>
      <SearchField label={label} value={draft} onChange={type} onEnter={onEnter && enter} status={status} inputRef={inputRef} />
    </div>
  );
}

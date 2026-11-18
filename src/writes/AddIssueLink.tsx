import { Plus } from "lucide-react";
import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { api } from "../api";
import { Disclosure } from "../components/Disclosure";
import { attempt } from "../state/requests";
import { useStore } from "../state/store";

/** The Links section's "Link issue" button and the key form it opens. */
export function AddIssueLink({ issueId }: { issueId: string }) {
  const [open, setOpen] = useState(false);
  const [key, setKey] = useState("");
  const [sending, setSending] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (open) field.current?.focus({ preventScroll: true });
  }, [open]);

  const close = () => {
    setKey("");
    setOpen(false);
  };
  const add = (e: FormEvent) => {
    e.preventDefault();
    if (key.trim() === "" || sending) return;
    setSending(true);
    void attempt(api.issueAddIssueLink(issueId, key.trim()), "Could not link the issues").then((outcome) => {
      setSending(false);
      if (!outcome) return;
      useStore.getState().toast("success", outcome.done);
      close();
    });
  };
  const onKeyDown = (e: KeyboardEvent) => {
    // Typing here never reaches the page's key commands.
    e.stopPropagation();
    if (e.key === "Escape") close();
  };

  return (
    <>
      <div className="issue-links__row">
        <button type="button" className="btn issue-links__add" aria-expanded={open} onClick={() => setOpen(true)}>
          <Plus size={13} strokeWidth={2.2} aria-hidden="true" />
          Link issue
        </button>
      </div>
      <Disclosure open={open}>
        <form className="issue-link-form" onSubmit={add} onKeyDown={onKeyDown}>
          <input
            ref={field}
            className="web-link-form__field issue-link-form__key"
            aria-label="Issue key"
            placeholder="NW-123"
            value={key}
            disabled={sending}
            spellCheck={false}
            autoCapitalize="characters"
            onChange={(e) => setKey(e.target.value)}
          />
          <span className="issue-link-form__relation">relates to</span>
          <button type="button" className="btn" onClick={close}>
            Cancel
          </button>
          <button type="submit" className="btn btn-primary" disabled={key.trim() === "" || sending}>
            {sending ? "Linking…" : "Add"}
          </button>
        </form>
      </Disclosure>
    </>
  );
}

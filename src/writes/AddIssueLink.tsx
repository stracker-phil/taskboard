import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { api } from "../api";
import { Disclosure } from "../components/Disclosure";
import { attempt } from "../state/requests";
import { useStore } from "../state/store";
import { toast } from "../components/Toasts";

/** Whether the issue's "Link issue" form is open (the meta line's chip, L, the palette). */
export const useIssueLinkFormOpen = (issueId: string) => useStore((s) => s.issueForm?.issueId === issueId && s.issueForm.kind === "issueLink");

/** The Links section's key form; the placeholder is the issue's own key, the shape another one takes. */
export function AddIssueLink({ issueId, issueKey }: { issueId: string; issueKey: string }) {
  const open = useIssueLinkFormOpen(issueId);
  const closeIssueForm = useStore((s) => s.closeIssueForm);
  const [key, setKey] = useState("");
  const [sending, setSending] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (open) field.current?.focus({ preventScroll: true });
  }, [open]);

  const close = () => {
    setKey("");
    closeIssueForm();
  };
  const add = (e: FormEvent) => {
    e.preventDefault();
    if (key.trim() === "" || sending) return;
    setSending(true);
    void attempt(api.issueAddIssueLink(issueId, key.trim()), "Could not link the issues").then((outcome) => {
      setSending(false);
      if (!outcome) return;
      toast("success", outcome.done);
      close();
    });
  };
  const onKeyDown = (e: KeyboardEvent) => {
    // Typing here never reaches the page's key commands.
    e.stopPropagation();
    if (e.key === "Escape") close();
  };

  return (
    <Disclosure open={open}>
      <form className="issue-link-form" onSubmit={add} onKeyDown={onKeyDown}>
        <input
          ref={field}
          className="web-link-form__field issue-link-form__key"
          aria-label="Issue key"
          placeholder={issueKey}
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
        <button type="submit" className="btn btn--primary" disabled={key.trim() === "" || sending}>
          {sending ? "Linking…" : "Add"}
        </button>
      </form>
    </Disclosure>
  );
}

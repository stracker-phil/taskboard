import { useRef, useState } from "react";
import { flushSync } from "react-dom";
import { Prec } from "@codemirror/state";
import { keymap } from "@codemirror/view";
import { MarkdownEditor, type MarkdownKeys, type MentionSource } from "@burrow/ui/markdown";
import { api } from "../api";
import { useIssueMentionable } from "../queries/issues";
import { attempt } from "../state/requests";
import { useStore } from "../state/store";
import { matching } from "./mentions";
import { useJiraChange } from "./useJiraChanges";
import { toast } from "../components/Toasts";

/** Jira's comments have no underline and no task list; ⌘K makes a link while the field has focus. */
const KEYS: Partial<MarkdownKeys> = { underline: null, task: null, link: "Mod-k" };

/** ⌘↩ sends through the form, Escape leaves the field; both before CodeMirror's own keys. */
const EXTENSIONS = [
  Prec.high(
    keymap.of([
      {
        key: "Mod-Enter",
        run: (view) => {
          view.dom.closest("form")?.requestSubmit();
          return true;
        },
      },
      {
        key: "Escape",
        run: (view) => {
          view.contentDOM.blur();
          return true;
        },
      },
    ]),
  ),
];

/** Absent while changes to Jira, or comments, are off. */
export function CommentBox({ issueId }: { issueId: string }) {
  const jiraChanges = useJiraChange("comment");
  const text = useStore((s) => s.commentDrafts[issueId] ?? "");
  const setDraft = useStore((s) => s.setCommentDraft);
  const setText = (next: string) => setDraft(issueId, next);
  const [sending, setSending] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const { data: team = [] } = useIssueMentionable(issueId, jiraChanges);
  const mentions: MentionSource = { items: (query) => matching(team, query).map((p) => ({ label: p.name, insert: `@${p.name} ` })) };
  if (!jiraChanges) return null;
  const empty = text.trim() === "";
  const send = () => {
    if (empty || sending) return;
    setSending(true);
    void attempt(api.issueComment(issueId, text), "Could not add the comment").then((outcome) => {
      if (!outcome) return setSending(false);
      flushSync(() => {
        setSending(false);
        setText("");
      });
      // Blurring hands the keys back to the Issue view.
      const focused = document.activeElement;
      if (focused instanceof HTMLElement && box.current?.contains(focused)) focused.blur();
      toast("success", outcome.done);
    });
  };
  return (
    <form
      className="comment-box"
      onSubmit={(e) => {
        e.preventDefault();
        send();
      }}
    >
      {/* Typing here never reaches the page's bubbling key listeners (the hover peek). */}
      <div ref={box} className="comment-box__field" inert={sending} onKeyDown={(e) => e.stopPropagation()}>
        <MarkdownEditor
          className="comment-box__input"
          value={text}
          onChange={setText}
          documentKey={issueId}
          label="Add a comment"
          placeholder="Add a comment…"
          keys={KEYS}
          clickableTasks={false}
          mentions={mentions}
          extensions={EXTENSIONS}
        />
      </div>
      <div className="comment-box__actions">
        <span className="comment-box__hint">Markdown · @ mentions · ⌘↩ to send</span>
        <button type="submit" className="btn btn--primary" disabled={empty || sending}>
          {sending ? "Sending…" : "Comment"}
        </button>
      </div>
    </form>
  );
}

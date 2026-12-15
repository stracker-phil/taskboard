import { QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { acceptCompletion, currentCompletions } from "@codemirror/autocomplete";
import { EditorView } from "@codemirror/view";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";

vi.mock("../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../test/apiMock")).createApiMock() }));

import { api, type Person, type WriteOutcome } from "../api";
import { createQueryClient } from "../queries/queryClient";
import { resetStore, useStore } from "../state/store";
import { behaviour, settings } from "../test/settings";
import { CommentBox } from "./CommentBox";

const mocked = vi.mocked(api, true);

const allowChanges = (on = true) => mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: on }) }));
const toasts = () => shownToasts().map((t) => [t.kind, t.message]);
const draft = (id = "10042") => useStore.getState().commentDrafts[id] ?? "";

// jsdom has no layout: CodeMirror's measuring asks ranges for rectangles, so they are empty.
beforeAll(() => {
  const noRects = () => Object.assign([], { item: () => null }) as unknown as DOMRectList;
  Range.prototype.getClientRects ??= noRects;
  Range.prototype.getBoundingClientRect ??= () => new DOMRect(0, 0, 0, 0);
});

function renderBox() {
  return render(
    <QueryClientProvider client={createQueryClient()}>
      <CommentBox issueId="10042" />
    </QueryClientProvider>,
  );
}

const box = () => screen.findByRole("textbox", { name: "Add a comment" });
const viewOf = (field: HTMLElement) => EditorView.findFromDOM(field.closest<HTMLElement>(".cm-editor")!)!;
const textOf = (field: HTMLElement) => viewOf(field).state.doc.toString();

function type(field: HTMLElement, text: string) {
  const view = viewOf(field);
  act(() => {
    const at = view.state.selection.main.head;
    view.dispatch({ changes: { from: at, insert: text }, selection: { anchor: at + text.length }, userEvent: "input.type" });
  });
}

function select(field: HTMLElement, anchor: number, head = anchor) {
  act(() => viewOf(field).dispatch({ selection: { anchor, head } }));
}

const sendWithKeys = () => userEvent.keyboard("{Meta>}{Enter}{/Meta}");

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  allowChanges();
});

describe("CommentBox", () => {
  it("is absent while changes to Jira are off", async () => {
    allowChanges(false);
    renderBox();
    await vi.waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

    expect(screen.queryByRole("textbox", { name: "Add a comment" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Comment" })).not.toBeInTheDocument();
  });

  it("is absent while commenting is switched off, though changes to Jira are on", async () => {
    mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true, disabledChanges: ["comment"] }) }));
    renderBox();
    await vi.waitFor(() => expect(mocked.getSettings).toHaveBeenCalled());

    expect(screen.queryByRole("textbox", { name: "Add a comment" })).not.toBeInTheDocument();
  });

  it("stays when only another kind of change is switched off", async () => {
    mocked.getSettings.mockResolvedValue(settings({ behaviour: behaviour({ allowJiraChanges: true, disabledChanges: ["assign", "addWebLink"] }) }));
    renderBox();

    expect(await box()).toBeInTheDocument();
  });

  it("hints at Markdown, mentions and the send shortcut", async () => {
    renderBox();
    await box();

    expect(screen.getByText("Markdown · @ mentions · ⌘↩ to send")).toBeInTheDocument();
  });

  it("keeps Comment disabled until there is text beyond whitespace", async () => {
    renderBox();
    const input = await box();
    expect(screen.getByRole("button", { name: "Comment" })).toBeDisabled();

    type(input, "   ");
    expect(screen.getByRole("button", { name: "Comment" })).toBeDisabled();

    type(input, "Looks good");
    expect(screen.getByRole("button", { name: "Comment" })).toBeEnabled();
  });

  it("stores what is typed as the issue's draft", async () => {
    renderBox();

    type(await box(), "Ready for review");

    expect(draft()).toBe("Ready for review");
  });

  it("shows the stored draft of the issue", async () => {
    resetStore({ commentDrafts: { "10042": "Left for later" } });
    renderBox();

    expect(await box()).toHaveTextContent("Left for later");
    expect(screen.getByRole("button", { name: "Comment" })).toBeEnabled();
  });

  describe("sending", () => {
    it("sends the text when Comment is clicked, then empties the field and confirms", async () => {
      mocked.issueComment.mockResolvedValue({ done: "Commented on NW-1042", reverse: null });
      renderBox();
      const input = await box();
      type(input, "Ready for review");

      await userEvent.click(screen.getByRole("button", { name: "Comment" }));

      expect(mocked.issueComment).toHaveBeenCalledWith("10042", "Ready for review");
      await vi.waitFor(() => expect(textOf(input)).toBe(""));
      expect(draft()).toBe("");
      expect(toasts()).toEqual([["success", "Commented on NW-1042"]]);
    });

    it("sends the text on ⌘↩, then empties the field and gives up the focus", async () => {
      mocked.issueComment.mockResolvedValue({ done: "Commented on NW-1042", reverse: null });
      renderBox();
      const input = await box();
      act(() => viewOf(input).focus());
      type(input, "Ready for review");
      expect(input).toHaveFocus();

      await sendWithKeys();

      expect(mocked.issueComment).toHaveBeenCalledWith("10042", "Ready for review");
      await vi.waitFor(() => expect(textOf(input)).toBe(""));
      expect(input).not.toHaveFocus();
      expect(toasts()).toEqual([["success", "Commented on NW-1042"]]);
    });

    it("does not send an empty or blank comment on ⌘↩", async () => {
      renderBox();
      const input = await box();
      act(() => viewOf(input).focus());
      type(input, "  ");

      await sendWithKeys();

      expect(mocked.issueComment).not.toHaveBeenCalled();
    });

    it("reads Sending… while the comment is on its way and sends nothing more on another ⌘↩", async () => {
      let finish: (outcome: WriteOutcome) => void = () => {};
      mocked.issueComment.mockReturnValue(new Promise((resolve) => (finish = resolve)));
      renderBox();
      const input = await box();
      act(() => viewOf(input).focus());
      type(input, "Ready for review");

      await sendWithKeys();

      expect(await screen.findByRole("button", { name: "Sending…" })).toBeDisabled();
      await sendWithKeys();
      expect(mocked.issueComment).toHaveBeenCalledTimes(1);

      finish({ done: "Commented on NW-1042", reverse: null });
      expect(await screen.findByRole("button", { name: "Comment" })).toBeDisabled();
    });

    it("keeps the text, shows an error toast and allows sending again when Jira refuses the comment", async () => {
      mocked.issueComment.mockRejectedValueOnce({ kind: "auth", message: "No permission to comment", code: null });
      renderBox();
      const input = await box();
      type(input, "Ready for review");

      await userEvent.click(screen.getByRole("button", { name: "Comment" }));

      await vi.waitFor(() => expect(toasts()).toEqual([["error", "Could not add the comment: No permission to comment"]]));
      expect(textOf(input)).toBe("Ready for review");
      expect(draft()).toBe("Ready for review");
      expect(screen.getByRole("button", { name: "Comment" })).toBeEnabled();

      mocked.issueComment.mockResolvedValue({ done: "Commented on NW-1042", reverse: null });
      await userEvent.click(screen.getByRole("button", { name: "Comment" }));
      await vi.waitFor(() => expect(textOf(input)).toBe(""));
    });
  });

  describe("drafts per issue", () => {
    const client = createQueryClient();
    const boxFor = (...ids: string[]) => (
      <QueryClientProvider client={client}>
        {ids.map((id) => (
          <section key={id} aria-label={`Issue ${id}`}>
            <CommentBox issueId={id} />
          </section>
        ))}
      </QueryClientProvider>
    );
    const boxIn = (id: string) => within(screen.getByRole("region", { name: `Issue ${id}` })).findByRole("textbox", { name: "Add a comment" });

    it("shows an empty field for another issue when the same box switches to it, and brings the draft back on return", async () => {
      const view = render(boxFor("10042"));
      type(await boxIn("10042"), "Draft for A");

      view.rerender(boxFor("10077"));
      expect(await boxIn("10077")).not.toHaveTextContent("Draft for A");
      expect(textOf(await boxIn("10077"))).toBe("");

      view.rerender(boxFor("10042"));
      expect(await boxIn("10042")).toHaveTextContent("Draft for A");
    });

    it("keeps the text of two boxes for different issues apart", async () => {
      render(boxFor("10042", "10077"));

      type(await boxIn("10042"), "About A");
      type(await boxIn("10077"), "About B");

      expect(textOf(await boxIn("10042"))).toBe("About A");
      expect(textOf(await boxIn("10077"))).toBe("About B");
    });

    it("clears the draft once the comment is sent, so a new box for that issue is empty", async () => {
      mocked.issueComment.mockResolvedValue({ done: "Commented on NW-1042", reverse: null });
      const view = render(boxFor("10042"));
      const input = await boxIn("10042");
      type(input, "Ready for review");
      await userEvent.click(screen.getByRole("button", { name: "Comment" }));
      await vi.waitFor(() => expect(textOf(input)).toBe(""));

      view.unmount();
      render(boxFor("10042"));

      expect(textOf(await boxIn("10042"))).toBe("");
    });

    it("keeps the draft when the send is refused", async () => {
      mocked.issueComment.mockRejectedValue({ kind: "auth", message: "No permission to comment", code: null });
      const view = render(boxFor("10042"));
      type(await boxIn("10042"), "Ready for review");
      await userEvent.click(screen.getByRole("button", { name: "Comment" }));
      await vi.waitFor(() => expect(toasts()).toEqual([["error", "Could not add the comment: No permission to comment"]]));

      view.unmount();
      render(boxFor("10042"));

      expect(textOf(await boxIn("10042"))).toBe("Ready for review");
    });
  });

  describe("keys", () => {
    it("keeps typed keys and ⌘↩ from reaching the page's shortcuts", async () => {
      const page = vi.fn();
      document.addEventListener("keydown", page);
      renderBox();
      const input = await box();
      act(() => viewOf(input).focus());

      await userEvent.keyboard("j");
      await sendWithKeys();

      document.removeEventListener("keydown", page);
      expect(page).not.toHaveBeenCalled();
    });

    it("leaves the field on Escape", async () => {
      renderBox();
      const input = await box();
      act(() => viewOf(input).focus());
      expect(input).toHaveFocus();

      await userEvent.keyboard("{Escape}");

      expect(input).not.toHaveFocus();
    });

    it.each([
      ["⌘B wraps the selection in bold markers", "b", "**hello** world"],
      ["⌘I wraps the selection in italic markers", "i", "*hello* world"],
      ["⌘K turns the selection into a link with an empty address", "k", "[hello]() world"],
    ])("%s", async (_, key, expected) => {
      renderBox();
      const input = await box();
      act(() => viewOf(input).focus());
      type(input, "hello world");
      select(input, 0, 5);

      await userEvent.keyboard(`{Meta>}${key}{/Meta}`);

      expect(draft()).toBe(expected);
    });
  });

  describe("mentions", () => {
    const marta: Person = { accountId: "acc-marta", name: "Marta Klein", initials: "MK", color: 1 };
    const jonas: Person = { accountId: "acc-jonas", name: "Jonas Reiter", initials: "JR", color: 2 };

    beforeEach(() => {
      mocked.issueMentionable.mockResolvedValue([marta, jonas]);
    });

    async function typeInto(text: string) {
      renderBox();
      const input = await box();
      await vi.waitFor(() => expect(mocked.issueMentionable).toHaveBeenCalledWith("10042"));
      await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
      act(() => viewOf(input).focus());
      type(input, text);
      return input;
    }

    const offered = (input: HTMLElement) => currentCompletions(viewOf(input).state).map((row) => row.label);

    it("offers only the people matching the typed @name", async () => {
      const input = await typeInto("Thanks @ma");

      await vi.waitFor(() => expect(offered(input)).toEqual(["Marta Klein"]));
    });

    it("offers everyone once only the @ is typed", async () => {
      const input = await typeInto("@");

      await vi.waitFor(() => expect(offered(input)).toEqual(["Marta Klein", "Jonas Reiter"]));
    });

    it("inserts the chosen person's full name and a space in place of the typed @name", async () => {
      const input = await typeInto("Thanks @jo");
      await vi.waitFor(() => expect(offered(input)).toEqual(["Jonas Reiter"]));

      await vi.waitFor(() => {
        let accepted = false;
        act(() => {
          accepted = acceptCompletion(viewOf(input));
        });
        expect(accepted).toBe(true);
      });

      expect(draft()).toBe("Thanks @Jonas Reiter ");
    });

    it("offers nobody for an @ inside a word", async () => {
      const input = await typeInto("write to a@ma");
      await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

      expect(offered(input)).toEqual([]);
    });
  });
});

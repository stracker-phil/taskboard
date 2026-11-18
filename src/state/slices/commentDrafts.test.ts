import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { resetStore, useStore } from "../store";

const drafts = () => useStore.getState().commentDrafts;

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
});

describe("setCommentDraft", () => {
  it("keeps a separate draft per issue", () => {
    useStore.getState().setCommentDraft("10042", "First");
    useStore.getState().setCommentDraft("10077", "Second");
    useStore.getState().setCommentDraft("10042", "First, edited");

    expect(drafts()).toEqual({ "10042": "First, edited", "10077": "Second" });
  });

  it("drops the entry when the text is emptied, leaving other drafts alone", () => {
    useStore.getState().setCommentDraft("10042", "First");
    useStore.getState().setCommentDraft("10077", "Second");

    useStore.getState().setCommentDraft("10042", "");

    expect(drafts()).toEqual({ "10077": "Second" });
  });
});

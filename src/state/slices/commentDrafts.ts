import type { Slice } from "../store";

export interface CommentDraftsSlice {
  /** Unsent comment text by issue id, shared by every tab showing that issue; never saved. */
  commentDrafts: Record<string, string>;
  /** Empty text drops the draft. */
  setCommentDraft: (issueId: string, text: string) => void;
}

export const commentDraftsSlice: Slice<CommentDraftsSlice> = {
  create: (set) => ({
    commentDrafts: {},
    setCommentDraft: (issueId, text) =>
      set((state) => {
        const drafts = { ...state.commentDrafts, [issueId]: text };
        if (text === "") delete drafts[issueId];
        return { commentDrafts: drafts };
      }),
  }),
};

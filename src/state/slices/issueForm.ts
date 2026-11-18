import type { Slice } from "../store";

/** A form the Issue view grows open under its section: linking another issue or adding a web link. */
export type IssueFormKind = "issueLink" | "webLink";

export interface IssueFormSlice {
  /** The open form and the issue it belongs to; one at a time. */
  issueForm: { issueId: string; kind: IssueFormKind } | null;
  openIssueForm: (issueId: string, kind: IssueFormKind) => void;
  closeIssueForm: () => void;
}

export const issueFormSlice: Slice<IssueFormSlice> = {
  create: (set) => ({
    issueForm: null,
    openIssueForm: (issueId, kind) => set({ issueForm: { issueId, kind } }),
    closeIssueForm: () => set({ issueForm: null }),
  }),
};

import { beforeEach, describe, expect, it } from "vitest";
import { resetStore, useStore } from "../store";

beforeEach(() => {
  resetStore();
});

describe("issue form slice", () => {
  it("starts with no form open", () => {
    expect(useStore.getState().issueForm).toBeNull();
  });

  it.each(["issueLink", "webLink"] as const)("opens the %s form for an issue", (kind) => {
    useStore.getState().openIssueForm("10042", kind);

    expect(useStore.getState().issueForm).toEqual({ issueId: "10042", kind });
  });

  it("replaces the open form when another one opens, so only one is open at a time", () => {
    useStore.getState().openIssueForm("10042", "issueLink");

    useStore.getState().openIssueForm("10042", "webLink");

    expect(useStore.getState().issueForm).toEqual({ issueId: "10042", kind: "webLink" });
  });

  it("closes the open form", () => {
    useStore.getState().openIssueForm("10042", "issueLink");

    useStore.getState().closeIssueForm();

    expect(useStore.getState().issueForm).toBeNull();
  });

  it("closing with no form open leaves it closed", () => {
    useStore.getState().closeIssueForm();

    expect(useStore.getState().issueForm).toBeNull();
  });
});

import { Palette } from "@burrow/ui";
import { render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { issueHit, parts } from "../test/palette";
import { IssueContent, rowOf } from "./PaletteRows";

describe("IssueContent", () => {
  it("shows the key and the summary with the match in bold", () => {
    render(<IssueContent hit={issueHit({ summary: parts("Fix the ", ["contact"], " form") })} />);

    expect(screen.getByText("NW-43")).toBeInTheDocument();
    expect(screen.getByText("contact").tagName).toBe("STRONG");
    expect(screen.getByText("Fix the").tagName).not.toBe("STRONG");
  });

  it("shows no badge for an issue that is still there", () => {
    render(<IssueContent hit={issueHit()} />);

    expect(screen.queryByText("gone")).not.toBeInTheDocument();
  });

  it("marks an issue that is gone", () => {
    render(<IssueContent hit={issueHit({ gone: true })} />);

    expect(screen.getByText("gone")).toBeInTheDocument();
  });

  it("shows no comment line for a match in the summary", () => {
    render(<IssueContent hit={issueHit()} />);

    expect(screen.queryByText(/Matched in comment/)).not.toBeInTheDocument();
  });

  it("shows the words around a match in a comment, the match in bold", () => {
    const comment = parts("asked for a ", ["refund"], " twice");
    const { container } = render(<IssueContent hit={issueHit({ matchedIn: "comment", comment })} />);

    expect(container).toHaveTextContent("Matched in comment: “asked for a refund twice”");
    expect(screen.getByText("refund").tagName).toBe("STRONG");
  });
});

describe("rowOf for an issue", () => {
  const renderRow = () => {
    const row = rowOf({ kind: "issue", hit: issueHit({ summary: parts("Fix the ", ["contact"], " form") }) }, undefined, true);
    render(<Palette query="contact" sections={[{ rows: [row] }]} onQueryChange={vi.fn()} onRun={vi.fn()} onClose={vi.fn()} />);
    return screen.getByRole("option", { name: "NW-43 Fix the contact form" });
  };

  it("names the option by its key and plain summary", () => {
    expect(renderRow()).toBeInTheDocument();
  });

  it("shows the status as a pill", () => {
    expect(within(renderRow()).getByText("In Progress")).toBeInTheDocument();
  });

  it("carries the issue id for automation", () => {
    expect(renderRow()).toHaveAttribute("data-issue-id", "10043");
  });
});

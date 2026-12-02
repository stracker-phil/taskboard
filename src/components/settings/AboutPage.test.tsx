import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { shownToasts } from "@burrow/ui";

vi.mock("../../api", async (orig) => ({ ...(await orig<object>()), api: (await import("../../test/apiMock")).createApiMock() }));

import { api } from "../../api";
import { createQueryClient } from "../../queries/queryClient";
import { resetStore } from "../../state/store";
import { AboutPage } from "./AboutPage";

const mocked = vi.mocked(api, true);
const toasts = () => shownToasts().map((t) => t.message);

function renderPage() {
  render(
    <QueryClientProvider client={createQueryClient()}>
      <AboutPage />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  resetStore();
  mocked.appInfo.mockResolvedValue({ name: "Taskboard", version: "4.5.6" });
});

describe("AboutPage", () => {
  it("shows the app name as the header and the version alone in the Version row", async () => {
    renderPage();

    expect(await screen.findByText("4.5.6")).toBeInTheDocument();
    expect(screen.getByText("Taskboard")).toBeInTheDocument();
    expect(screen.getByText("Version")).toBeInTheDocument();
  });

  it("shows the app icon as a decorative image above the app name", async () => {
    const { container } = render(
      <QueryClientProvider client={createQueryClient()}>
        <AboutPage />
      </QueryClientProvider>,
    );
    await screen.findByText("4.5.6");

    const icon = container.querySelector("img");
    expect(icon).toHaveAttribute("src", expect.stringContaining("128x128"));
    expect(icon).toHaveAttribute("alt", "");
    expect(icon!.compareDocumentPosition(screen.getByText("Taskboard")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("opens the data folder through the app:data command", async () => {
    renderPage();

    await userEvent.click(screen.getByRole("button", { name: "Show Data Folder" }));

    expect(mocked.runCommand).toHaveBeenCalledWith("app:data");
  });

  it("shows an error toast when the data folder cannot be opened", async () => {
    mocked.runCommand.mockRejectedValueOnce({ kind: "io", message: "No such folder", code: null });
    renderPage();

    await userEvent.click(screen.getByRole("button", { name: "Show Data Folder" }));

    await waitFor(() => expect(toasts()).toContain("Could not open the data folder: No such folder"));
  });

  it("opens the log folder from its button", async () => {
    renderPage();

    await userEvent.click(screen.getByRole("button", { name: "Open Log Folder" }));

    expect(mocked.openLogFolder).toHaveBeenCalled();
  });

  it("shows an error toast when the log folder cannot be opened", async () => {
    mocked.openLogFolder.mockRejectedValueOnce({ kind: "io", message: "No such folder", code: null });
    renderPage();

    await userEvent.click(screen.getByRole("button", { name: "Open Log Folder" }));

    await waitFor(() => expect(toasts()).toContain("Could not open the log folder: No such folder"));
  });
});

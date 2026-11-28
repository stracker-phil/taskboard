import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { restoreDocumentVisibility, setDocumentVisibility } from "../test/visibility";
import { useDocumentVisible } from "./useDocumentVisible";

afterEach(restoreDocumentVisibility);

describe("useDocumentVisible", () => {
  it("is true while the window shows", () => {
    const { result } = renderHook(() => useDocumentVisible());

    expect(result.current).toBe(true);
  });

  it("is false when the window starts hidden", () => {
    setDocumentVisibility("hidden");

    const { result } = renderHook(() => useDocumentVisible());

    expect(result.current).toBe(false);
  });

  it("follows the window as it hides and shows again", () => {
    const { result } = renderHook(() => useDocumentVisible());

    act(() => setDocumentVisibility("hidden"));
    expect(result.current).toBe(false);

    act(() => setDocumentVisibility("visible"));
    expect(result.current).toBe(true);
  });
});

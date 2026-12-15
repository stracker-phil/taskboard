import { vi } from "vitest";

/** The stubbed `navigator.clipboard.writeText` from `test-setup.ts`. */
export const clipboardWrites = () => vi.mocked(navigator.clipboard.writeText);

/** Makes the next clipboard write fail, as when the webview denies clipboard access. */
export function failNextClipboardWrite() {
  clipboardWrites().mockRejectedValueOnce(new Error("Clipboard is not available"));
}

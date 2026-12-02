import { toast as showToast, type ToastAction, type ToastKind } from "@burrow/ui";
import { api } from "../api";

export { Toasts } from "@burrow/ui";

/** Shows a toast in the window; an error toast also reaches the log. */
export function toast(kind: ToastKind, message: string, action?: ToastAction) {
  if (kind === "error") void api.logError(message).catch(() => {});
  showToast(kind, message, action);
}

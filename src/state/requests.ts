import { createRequestHelpers } from "@burrow/ui";
import { api, toAppError } from "../api";
import { toast } from "../components/Toasts";

/** Failures show as `failure: <reason>` in an error toast, which also logs them. */
export const { fail, attempt, succeeded, refusalOf } = createRequestHelpers({
  messageOf: (e) => toAppError(e).message,
  fieldMessageOf: (e) => {
    const err = toAppError(e);
    return err.kind === "invalid_input" && err.field ? err.field.message : null;
  },
  report: (text) => toast("error", text),
});

/** Runs a command of the Rust command bus; a failure shows as `failure: <reason>`. */
export function runBusCommand(id: string, failure: string) {
  void api.runCommand(id).catch((e) => fail(e, failure));
}

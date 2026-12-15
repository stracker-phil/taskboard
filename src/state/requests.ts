import { createRequestHelpers } from "@burrow/ui";
import { api, toAppError } from "../api";
import { toast } from "../components/Toasts";
import { recordUsage } from "../usage/usage";

/** Failures show as `failure: <reason>` in an error toast, which also logs them. */
export const { fail, attempt, succeeded, refusalOf } = createRequestHelpers({
  // Every failure the owner sees passes here: its kind goes to the usage log.
  messageOf: (e) => {
    const error = toAppError(e);
    recordUsage({ event: "error", kind: error.kind });
    return error.message;
  },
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

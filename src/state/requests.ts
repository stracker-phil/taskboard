import { createErrorReporting } from "@burrow/ui";
import { api, toAppError } from "../api";

/** Failures show as `label: <reason>` in an error toast; the log gets the label and the kind, never
 *  the message, which can quote an issue. So a label is fixed text, never a name from Jira. */
export const { fail, attempt, succeeded, refusalOf, showError, reportUncaught } = createErrorReporting({
  readError: toAppError,
  log: (line) => api.logError(line),
});

/** Runs a command of the Rust command bus; a failure shows as `failure: <reason>`. */
export function runBusCommand(id: string, failure: string) {
  void api.runCommand(id).catch((e) => fail(e, failure));
}

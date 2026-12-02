import { useWindowErrors } from "@burrow/ui";
import { toAppError } from "../api";
import { toast } from "../components/Toasts";

const report = (error: unknown) => toast("error", `Unexpected error: ${toAppError(error).message}`);

/** Shows an uncaught error or rejected promise of the page as an error toast (which also logs it). */
export function useErrorToasts() {
  useWindowErrors(report);
}

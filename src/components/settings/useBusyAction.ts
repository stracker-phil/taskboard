import { useState } from "react";
import { toAppError, type AppError } from "../../api";
import { fail } from "../../state/requests";

/** What the last action of a group said, under its buttons. */
export interface ActionResult {
  ok: boolean;
  text: string;
}

/** Field errors by `field.path` (`siteUrl`, `sync.focusedMinutes`, …). */
export type FieldErrors = Record<string, string>;

/** The field error of an `invalid_input` rejection, or null for any other error. */
export function fieldErrorOf(err: AppError): FieldErrors | null {
  return err.kind === "invalid_input" && err.field ? { [err.field.path]: err.field.message } : null;
}

/** A field's answer to a rejected save (`FieldCommit`): Rust's message for the field, which stays under it; any
 *  other failure is toasted and the field keeps `failure` as its reason. */
export function refusalOf(e: unknown, failure: string): string {
  const err = toAppError(e);
  if (err.kind === "invalid_input" && err.field) return err.field.message;
  fail(err, failure);
  return failure;
}

/** Runs one action of a group at a time; `busy` while it runs. The action's rejection reaches `onError` as an
 *  `AppError`. */
export function useBusyAction(): [boolean, (action: () => Promise<void>, onError: (err: AppError) => void) => Promise<void>] {
  const [busy, setBusy] = useState(false);
  const run = async (action: () => Promise<void>, onError: (err: AppError) => void) => {
    setBusy(true);
    try {
      await action();
    } catch (e) {
      onError(toAppError(e));
    } finally {
      setBusy(false);
    }
  };
  return [busy, run];
}

import type { UsageEvent, Via } from "../api";
import { api } from "../api";

/** Where the command running now came from; `null` when Rust recorded it already (a menu or notification). */
let currentVia: Via | null = "key";

/** Records one event of the usage log (catalog `usage-log`, ADR 0078); Rust drops it while recording is off. */
export function recordUsage(event: UsageEvent) {
  void api.usageRecord(event).catch(() => {});
}

/** Runs `run` with its commands recorded as coming from `via`. */
export function runVia<T>(via: Via | null, run: () => T): T {
  const before = currentVia;
  currentVia = via;
  try {
    return run();
  } finally {
    currentVia = before;
  }
}

/** Records a command by id from where it was started; by default the owner pressed its key. */
export function recordCommand(id: string) {
  if (currentVia) recordUsage({ event: "command", id, via: currentVia });
}

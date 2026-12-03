/** The local clock time of a UTC timestamp ("14:02"). */
export function clockTime(iso: string): string {
  return new Date(iso).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
}

const FULL = new Intl.DateTimeFormat(undefined, { dateStyle: "full", timeStyle: "medium" });

/** The full local date and time of a UTC timestamp ("Wednesday, 11 November 2026 at 14:02:10"). */
export function fullDateTime(iso: string): string {
  return FULL.format(new Date(iso));
}

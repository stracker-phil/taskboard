import type { ReactNode } from "react";
import { ErrorBoundary as BurrowErrorBoundary } from "@burrow/ui";
import { api } from "../api";

const logCrash = (report: string) => void api.logError(report).catch(() => {});
const openLog = () => void api.openLogFolder().catch(() => {});

/** Burrow's crash screen; the crash goes to the log, which its button opens. */
export function ErrorBoundary({ children }: { children: ReactNode }) {
  return (
    <BurrowErrorBoundary onCrash={logCrash} onOpenLog={openLog}>
      {children}
    </BurrowErrorBoundary>
  );
}

import type { ReactNode } from "react";
import { ErrorBoundary as BurrowErrorBoundary } from "@burrow/ui";
import { api } from "../api";

/** A component in React's stack with its script position: `Board@tauri://localhost/index.js:1:20` in WebKit,
 *  `    at Board (…/index.js:1:20)` in the tests. */
const STACK_LINE = /^[\w$.() ]*@[\w-]+:\/\/\S+:\d+:\d+$|^\s+at \S+ \(\S+:\d+:\d+\)$/;

/** Only the components of a crash: its message can quote an issue. */
function logCrash(report: string) {
  const stack = report.split("\n").filter((line) => STACK_LINE.test(line));
  void api.logError(["UI crash", ...stack].join("\n")).catch(() => {});
}

const openLog = () => void api.openLogFolder().catch(() => {});

/** Burrow's crash screen; the crash goes to the log, which its button opens. */
export function ErrorBoundary({ children }: { children: ReactNode }) {
  return (
    <BurrowErrorBoundary onCrash={logCrash} onOpenLog={openLog}>
      {children}
    </BurrowErrorBoundary>
  );
}

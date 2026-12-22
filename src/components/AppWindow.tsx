import type { ReactNode } from "react";
import { WindowRoot } from "@burrow/ui";
import { api } from "../api";
import { reportUncaught } from "../state/requests";

/** A component in React's stack with its script position: `Board@tauri://localhost/index.js:1:20` in WebKit,
 *  `    at Board (…/index.js:1:20)` in the tests. */
const STACK_LINE = /^[\w$.() ]*@[\w-]+:\/\/\S+:\d+:\d+$|^\s+at \S+ \(\S+:\d+:\d+\)$/;

/** Only the components of a crash: its message can quote an issue. */
function logCrash(report: string) {
  const stack = report.split("\n").filter((line) => STACK_LINE.test(line));
  void api.logError(["UI crash", ...stack].join("\n")).catch(() => {});
}

const openLog = () => void api.openLogFolder().catch(() => {});

/** Burrow's `WindowRoot` around a window's page, reporting errors and crashes the way Taskboard does. */
export function AppWindow({ children }: { children: ReactNode }) {
  return (
    <WindowRoot onError={reportUncaught} onCommandError={reportUncaught} onCrash={logCrash} onOpenLog={openLog}>
      {children}
    </WindowRoot>
  );
}

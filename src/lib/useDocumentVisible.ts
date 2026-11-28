import { useEffect, useState } from "react";
import { isDocumentVisible } from "./documentVisible";

/** Whether the window shows (not closed to the Dock or minimized). */
export function useDocumentVisible(): boolean {
  const [visible, setVisible] = useState(isDocumentVisible);
  useEffect(() => {
    const update = () => setVisible(isDocumentVisible());
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
  return visible;
}

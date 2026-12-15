import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { applyAppearance, askedConfirmation, askedPrompt, installNativeMenuGuard, shownMenu } from "@burrow/ui";
import { installModules } from "./modules";
import { useStore } from "./state/store";
import "./styles";

installModules("main");
applyAppearance();
installNativeMenuGuard();

// Lets scripts/dev/js.sh drive the debug build: the store, and the open question, prompt or menu to answer or run.
// Release builds don't hand them to the page.
if (import.meta.env.VITE_DEV_HOOKS === "1") {
  window.taskboard = useStore;
  window.taskboardOverlays = { askedConfirmation, askedPrompt, shownMenu };
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </React.StrictMode>,
);

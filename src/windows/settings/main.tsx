import React from "react";
import ReactDOM from "react-dom/client";
import { applyRememberedAppearance } from "@burrow/ui";
import { installModules } from "../../modules";
import { useStore } from "../../state/store";
import "../../styles";
import { SettingsApp } from "./SettingsApp";

installModules("settings");
applyRememberedAppearance();

if (import.meta.env.VITE_DEV_HOOKS === "1") window.taskboard = useStore;

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <SettingsApp />
  </React.StrictMode>,
);

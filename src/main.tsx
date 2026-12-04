import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { applyTheme } from "./theme/useApplyTheme";
import { readSystemTheme, resolveTheme, useThemeStore } from "./theme/themeStore";
import "@fontsource-variable/atkinson-hyperlegible-next";
import "@fontsource-variable/atkinson-hyperlegible-mono";
import "./theme/tokens.css";
import "./theme/base.css";
import "./ui/ui.css";
import "./shell/shell.css";
import "./theme/motion.css";

// Set the theme before the first render to avoid a wrong-theme flash.
applyTheme(resolveTheme(useThemeStore.getState().mode, readSystemTheme()));

const root = ReactDOM.createRoot(document.getElementById("root") as HTMLElement);
const render = (view: React.ReactNode) => root.render(<React.StrictMode>{view}</React.StrictMode>);

// The component gallery is a development page; the import is dropped from production builds.
if (import.meta.env.DEV && window.location.pathname === "/dev/components") {
  void import("./dev/ComponentGallery").then(({ ComponentGallery }) => render(<ComponentGallery />));
} else {
  render(<App />);
}

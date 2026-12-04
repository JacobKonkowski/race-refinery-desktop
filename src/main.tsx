import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { dismissBootSplash, prepareInitialTheme } from "./boot";
import "@fontsource/inter/latin-400.css";
import "@fontsource/inter/latin-500.css";
import "@fontsource/inter/latin-600.css";
import "@fontsource/barlow-semi-condensed/latin-600.css";
import "@fontsource/jetbrains-mono/latin-400.css";
import "@fontsource/jetbrains-mono/latin-600.css";
import "./styles/tokens.css";
import "./styles/app.css";
import "./styles/shell.css";
import "./styles/home.css";
import "./styles/analyze.css";
import "./styles/overlays.css";

async function boot() {
  // Window is already visible with the HTML splash; stay there only while
  // real boot work runs (settings → theme vars).
  await prepareInitialTheme();

  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  );

  requestAnimationFrame(() => dismissBootSplash());
}

void boot();

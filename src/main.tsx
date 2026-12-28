import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./index.css";
import { applyThemeToDocument, loadThemeState } from "./theme/themeEngine";

// Apply persisted theme synchronously before first render to prevent FOUC
applyThemeToDocument(loadThemeState());

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>
);

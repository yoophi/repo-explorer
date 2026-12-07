import { StrictMode } from "react";
import ReactDOM from "react-dom/client";
import { App } from "@/app";
import { startDocumentTheme } from "@/app/theme";
import "@/app/styles/index.css";

const stopDocumentTheme = startDocumentTheme();
import.meta.hot?.dispose(stopDocumentTheme);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

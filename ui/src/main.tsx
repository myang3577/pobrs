import "@fontsource/geist-sans/400.css";
import "@fontsource/geist-sans/500.css";
import "@fontsource/geist-sans/600.css";
import "@fontsource/geist-mono/400.css";
import "@fontsource/geist-mono/500.css";
import "./styles.css";
import "./assets/ui-art/ui-art.css";
import { App } from "./App";
import { StrictMode } from "react";
import { createIpcClient } from "./backend/ipc";
import { createRoot } from "react-dom/client";

const rootElement = document.querySelector("#root");
if (rootElement !== null) {
  createRoot(rootElement).render(
    <StrictMode>
      <App client={createIpcClient()} />
    </StrictMode>,
  );
}

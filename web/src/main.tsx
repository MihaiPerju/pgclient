import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { demoGateway } from "./demoGateway";
import type { Gateway } from "./gateway";
import { httpGateway } from "./httpGateway";
import "./app.css";
import { takeToken } from "./serveToken";
import { tauriGateway } from "./tauriGateway";
import { ThemeProvider } from "./theme";

/** The desktop window, a tab served by pgclient-serve, or the public demo. */
function chooseGateway(): Gateway {
  if ("__TAURI_INTERNALS__" in window) return tauriGateway;
  if (!document.querySelector('meta[name="pgclient-serve"]')) return demoGateway;
  const { token, cleanUrl } = takeToken(window.location.href, window.localStorage);
  if (cleanUrl) window.history.replaceState(null, "", cleanUrl);
  return httpGateway(token ?? "");
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ThemeProvider>
      <App gateway={chooseGateway()} />
    </ThemeProvider>
  </StrictMode>,
);

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter";
import { MotionConfig } from "motion/react";

import { __Notifications } from "./components/feedback/__notifications";
import { __App } from "./landing/__app";
import "./styles/globals.css";

const __params             = new URLSearchParams(window.location.search);
const __view               = __params.get("view");
const __notification_view  = __view === "notifications";
const __notification_demo  = __params.get("preview") === "1";

const __is_tauri = Boolean(
  (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ ||
  window.location.protocol === "tauri:" ||
  window.location.hostname === "tauri.localhost",
);

document.documentElement.dataset.host = __is_tauri ? "native" : "web";
document.documentElement.dataset.view = __notification_view ? "notifications" : "app";
document.documentElement.dataset.preview = __notification_demo ? "true" : "false";
document.addEventListener("contextmenu", (event) => event.preventDefault());

const __root = document.getElementById("root");

if (!__root) {
  throw new Error("root element is missing");
}

createRoot(__root).render(

  <StrictMode>
    <MotionConfig reducedMotion="user">
      {__notification_view ? <__Notifications preview={__notification_demo} /> : <__App />}
    </MotionConfig>
  </StrictMode>,

);

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter";
import { MotionConfig } from "motion/react";

import { __App } from "./landing/__app";
import "./styles.css";

const __is_tauri = Boolean(
  (window as Window & { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ ||
  window.location.protocol === "tauri:" ||
  window.location.hostname === "tauri.localhost",
);

document.documentElement.dataset.host = __is_tauri ? "native" : "web";
document.addEventListener("contextmenu", (event) => event.preventDefault());

const __root = document.getElementById("root");

if (!__root) {
  throw new Error("root element is missing");
}

createRoot(__root).render(

  <StrictMode>
    <MotionConfig reducedMotion="user">
      <__App />
    </MotionConfig>
  </StrictMode>,

);

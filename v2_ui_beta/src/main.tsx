import "@fontsource-variable/inter";
import { MotionConfig } from "motion/react";
import { lazy, StrictMode, Suspense } from "react";
import { createRoot } from "react-dom/client";

import { __App } from "./landing/__app";
import "./styles.css";

const __Login = lazy(() => import("./landing/__login").then((module) => ({ default: module.__Login })));
const __root  = document.getElementById("root");
const __host  = "__TAURI_INTERNALS__" in window ? "tauri" : "web";
const __login = new URLSearchParams(window.location.search).get("login") === "true";

document.documentElement.dataset.host = __host;

if (!__root) throw new Error("Root element was not found");

document.documentElement.className = "size-full min-w-0 overflow-hidden bg-transparent antialiased";
document.body.className             = "m-0 size-full min-w-0 overflow-hidden bg-transparent";
__root.className                    = "size-full min-w-0 overflow-hidden";

createRoot(__root).render(

  <StrictMode>
    <MotionConfig reducedMotion="user">
      {__login ? <Suspense fallback={null}><__Login /></Suspense> : <__App />}
    </MotionConfig>
  </StrictMode>,

);

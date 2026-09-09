import "@fontsource-variable/inter";
import { MotionConfig } from "motion/react";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { __Entry } from "./landing/__entry";
import { get_runtime_mode } from "./lib/__bridge";
import { trim_react_measures } from "./lib/__dev_performance";
import "./styles.css";

const __root = document.getElementById("root");
const __host = "__TAURI_INTERNALS__" in window ? "tauri" : "web";
const __mode = get_runtime_mode();

document.documentElement.dataset.host = __host;
document.documentElement.dataset.mode = __mode;

if (import.meta.env.DEV) {

  const __stop = trim_react_measures();

  import.meta.hot?.dispose(__stop);

}

if (!__root) throw new Error("Root element was not found");

document.documentElement.className = "size-full min-w-0 overflow-hidden bg-transparent antialiased";
document.body.className             = "m-0 size-full min-w-0 overflow-hidden bg-transparent";
__root.className                    = "size-full min-w-0 overflow-hidden";

createRoot(__root).render(

  <StrictMode>
    <MotionConfig reducedMotion="user">
      <__Entry />
    </MotionConfig>
  </StrictMode>,

);

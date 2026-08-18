import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter";

import { __App } from "./landing/__app";
import "./styles.css";

const __root = document.getElementById("root");

if (!__root) {
  throw new Error("root element is missing");
}

createRoot(__root).render(

  <StrictMode>
    <__App />
  </StrictMode>,

);

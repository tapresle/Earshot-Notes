import React from "react";
import ReactDOM from "react-dom/client";
import { Overlay } from "../features/overlay/Overlay";
import "../styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Overlay />
  </React.StrictMode>,
);

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles/index.css";
import { App } from "./app/App";

// Playwright runs the UI against a mocked backend (`vite --mode e2e`). In every other
// build MODE is a different constant, so this branch and the mock are compiled out.
if (import.meta.env.MODE === "e2e") {
  const { installMockBackend } = await import("./e2e/mockBackend");
  installMockBackend();
}

const root = document.getElementById("root");
if (!root) throw new Error("#root element is missing from index.html");

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

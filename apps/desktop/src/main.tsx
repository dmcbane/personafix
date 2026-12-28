import React, { lazy, Suspense } from "react";
import ReactDOM from "react-dom/client";
import ErrorBoundary from "./components/ErrorBoundary";
import "./index.css";

// Global unhandled promise rejection handler
window.addEventListener("unhandledrejection", (event) => {
  console.error("Unhandled promise rejection:", event.reason);
});

// Phones have screens of their own. `?phone` shows them in a browser.
const phone = /Android|iPhone|iPad/.test(navigator.userAgent) || new URLSearchParams(location.search).has("phone");
const Shell = lazy(() => (phone ? import("./phone/Phone") : import("./Desktop")));

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      <Suspense fallback={null}>
        <Shell />
      </Suspense>
    </ErrorBoundary>
  </React.StrictMode>,
);

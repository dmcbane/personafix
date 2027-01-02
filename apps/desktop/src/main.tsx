import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { startAppearance } from "./appearance";
import Books from "./books/Books";
import BookText from "./components/BookText";
import ErrorBoundary from "./components/ErrorBoundary";
import "./index.css";

// Global unhandled promise rejection handler
window.addEventListener("unhandledrejection", (event) => {
  console.error("Unhandled promise rejection:", event.reason);
});

startAppearance();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      <App />
      <BookText />
      <Books />
    </ErrorBoundary>
  </React.StrictMode>,
);

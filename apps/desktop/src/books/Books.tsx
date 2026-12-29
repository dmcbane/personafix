import { lazy, Suspense } from "react";
import ErrorBoundary from "../components/ErrorBoundary";
import { useSettingsStore } from "../store/settingsStore";
import ShelfList from "./ShelfList";
import { useBooks } from "./shelf";

// What shows PDFs is big, and only needed for reading.
const Reader = lazy(() => import("./Reader"));

/** Once in the app: the list of the user's books, and the one that is read. */
export default function Books() {
  // So that all of it changes with the language.
  useSettingsStore((s) => s.language);
  const { listed, reading } = useBooks();
  return (
    <>
      {listed && <ShelfList onClose={() => useBooks.setState({ listed: false })} />}
      {reading && (
        <ErrorBoundary>
          <Suspense>
            <Reader key={`${reading.file} ${reading.page}`} reading={reading} onClose={() => useBooks.setState({ reading: null })} />
          </Suspense>
        </ErrorBoundary>
      )}
    </>
  );
}

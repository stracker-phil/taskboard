/** Makes the document report `state` and fires `visibilitychange`; wrap in `act` when a component listens. */
export function setDocumentVisibility(state: "visible" | "hidden") {
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => state });
  document.dispatchEvent(new Event("visibilitychange"));
}

/** Gives the document its own visibility back; call in `afterEach`. */
export function restoreDocumentVisibility() {
  delete (document as { visibilityState?: unknown }).visibilityState;
}

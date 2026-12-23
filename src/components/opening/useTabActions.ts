import { useCallback } from "react";
import { useNavigate, useRouterState } from "@tanstack/react-router";
import { useDocuments, type DocId } from "@/stores/documentStore";
import { useCloseGuard } from "@/stores/closeGuardStore";
import { hasUnsavedWork } from "@/lib/unsavedWork";

/** Shows and closes a tab. The X of a tab and the close-tab key both close
 * through here, so both ask about unsaved work. */
export function useTabActions() {
  const navigate = useNavigate();
  const pathname = useRouterState({ select: (state) => state.location.pathname });

  const activate = useCallback(
    (path: string) => {
      useDocuments.getState().setActive(path);
      void navigate({ to: "/workspace/$docId", params: { docId: encodeURIComponent(path) } });
    },
    [navigate],
  );

  // The actual tab removal, unconditional. `closeTab` below gates this
  // behind the close guard when the document has unsaved work (plan 050
  // task D2-UX-2, R3); it runs when the guard answers "proceed" (the work
  // was saved or discarded).
  const performClose = useCallback(
    (id: DocId) => {
      const { documents: open, activeDocId, close, setActive } = useDocuments.getState();
      const documents = Array.from(open.values());
      const index = documents.findIndex((document) => document.id === id);
      const remaining = documents.filter((document) => document.id !== id);
      close(id);

      if (activeDocId !== id) return;
      const next = remaining[Math.max(0, index - 1)] ?? remaining[0];
      if (next) {
        setActive(next.id);
        if (pathname.startsWith("/workspace/")) activate(next.path);
      } else if (pathname.startsWith("/workspace/")) {
        void navigate({ to: "/projects" });
      }
    },
    [activate, navigate, pathname],
  );

  const closeTab = useCallback(
    (id: DocId) => {
      if (!hasUnsavedWork(id)) {
        performClose(id);
        return;
      }
      void useCloseGuard
        .getState()
        .request("tab", [id])
        .then((answer) => {
          if (answer === "proceed") performClose(id);
        });
    },
    [performClose],
  );

  return { activate, closeTab };
}

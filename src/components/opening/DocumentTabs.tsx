import { FileText, X } from "lucide-react";
import { useRouterState } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { useDocuments, type OpenDocument } from "@/stores/documentStore";
import { useHasUnsavedWork } from "@/lib/unsavedWork";
import { SignatureMark } from "./SignatureMark";
import { useTabActions } from "./useTabActions";

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

export function DocumentTabs() {
  const { t } = useTranslation("common");
  const documentMap = useDocuments((state) => state.documents);
  const documents = Array.from(documentMap.values());
  const activeDocId = useDocuments((state) => state.activeDocId);
  const { activate, closeTab } = useTabActions();
  // On another page the top bar marks the place, so no document is marked.
  const inWorkspace = useRouterState({
    select: (state) => state.location.pathname.startsWith("/workspace/"),
  });

  if (documents.length === 0) return null;

  return (
    // relative: the hidden text of `SignatureMark` stays inside the row.
    <div className="relative flex h-9 shrink-0 border-b border-[var(--color-border)] bg-[var(--color-surface-raised)] px-2">
      <nav
        aria-label={t("opening.open_documents")}
        className="flex min-w-0 flex-1 items-end gap-0.5 overflow-x-auto"
      >
        {documents.map((document) => (
          <DocumentTabItem
            key={document.id}
            document={document}
            active={inWorkspace && document.id === activeDocId}
            onActivate={() => activate(document.path)}
            onClose={() => closeTab(document.id)}
          />
        ))}
      </nav>
      <SignatureMark />
    </div>
  );
}

/** One open document. The active tab follows the Kaliber tab: the selected
 * fill, bold text and a square accent mark. The mark slot is always there,
 * so a selection never moves a name. */
function DocumentTabItem({
  document,
  active,
  onActivate,
  onClose,
}: {
  document: OpenDocument;
  active: boolean;
  onActivate: () => void;
  onClose: () => void;
}) {
  const { t } = useTranslation("common");
  const dirty = useHasUnsavedWork(document.id);
  const name = fileName(document.path);

  return (
    <div
      className={`flex h-8 max-w-56 shrink-0 items-center rounded-t-[var(--radius-sm)] ${
        active
          ? "bg-[var(--color-surface-selected)] font-bold text-[var(--color-text)]"
          : "text-[var(--color-text-muted)] hover:bg-[var(--color-surface-hover)] hover:text-[var(--color-text)]"
      }`}
    >
      <button
        type="button"
        className="flex min-w-0 flex-1 items-center gap-2 py-1.5 pl-2 text-sm"
        title={document.path}
        aria-current={active ? "page" : undefined}
        onClick={onActivate}
      >
        <span
          aria-hidden="true"
          className={`h-1.5 w-1.5 shrink-0 ${active ? "bg-[var(--color-accent)]" : "bg-transparent"}`}
        />
        <FileText className="h-3.5 w-3.5 shrink-0" />
        <span className="truncate">{name}</span>
        {dirty && (
          <span
            className="h-1.5 w-1.5 shrink-0 bg-[var(--color-text)]"
            aria-label={t("opening.unsaved_changes")}
          />
        )}
      </button>
      <button
        type="button"
        className="k-x-btn mr-1"
        aria-label={t("opening.close_document", { name })}
        onClick={onClose}
      >
        <X className="h-3.5 w-3.5" />
      </button>
    </div>
  );
}
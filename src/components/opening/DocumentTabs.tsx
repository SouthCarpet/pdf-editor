import { useEffect, useRef } from "react";
import { FileText, X } from "lucide-react";
import { useRouterState } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { useDocuments, type OpenDocument } from "@/stores/documentStore";
import { fileName } from "@/lib/filePath";
import { useSignatureLine } from "@/hooks/useSignatureLine";
import { useHasUnsavedWork } from "@/lib/unsavedWork";
import { SignatureMark } from "./SignatureMark";
import { useTabActions } from "./useTabActions";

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

  const signature = useSignatureLine();
  const tabs = useRef<HTMLElement>(null);
  const shownDocId = inWorkspace ? activeDocId : null;

  // With many tabs the active one can be outside the row, also after the
  // signature text took its room.
  useEffect(() => {
    const active = tabs.current?.querySelector("[aria-current]")?.parentElement;
    active?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, [shownDocId, signature?.short]);

  if (documents.length === 0) return null;

  return (
    // relative: the hidden text of `SignatureMark` stays inside the row.
    <div className="relative flex h-9 shrink-0 border-b border-[var(--color-border)] bg-[var(--color-surface-raised)] px-2">
      <nav
        ref={tabs}
        aria-label={t("opening.open_documents")}
        className="flex min-w-0 flex-1 items-end gap-0.5 overflow-x-auto"
      >
        {documents.map((document) => (
          <DocumentTabItem
            key={document.id}
            document={document}
            active={document.id === shownDocId}
            onActivate={() => activate(document.path)}
            onClose={() => closeTab(document.id)}
          />
        ))}
      </nav>
      <SignatureMark line={signature} />
    </div>
  );
}

/** One open document. The active tab has the selected fill and bold text, and a
 * round dot means an unsaved change. The dot and the bold name always have
 * their place, so neither moves a tab. */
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
        <FileText className="h-3.5 w-3.5 shrink-0" />
        <span
          data-label={name}
          className="min-w-0 after:invisible after:block after:h-0 after:overflow-hidden after:font-bold after:content-[attr(data-label)]"
        >
          <span className="block truncate">{name}</span>
        </span>
        {/* The space parts the name from the word of the dot for a screen reader. */}
        {dirty && " "}
        <span
          data-tab-dot=""
          role={dirty ? "img" : undefined}
          aria-label={dirty ? t("opening.unsaved_changes") : undefined}
          className={`h-2 w-2 shrink-0 rounded-full ${dirty ? "bg-[var(--color-text)]" : ""}`}
        />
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

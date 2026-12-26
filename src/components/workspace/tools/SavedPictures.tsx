import { useState } from "react";
import { Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { SignatureKind, SignatureRecord } from "@/bindings";
import { ConfirmDeleteDialog } from "@/components/projects/ConfirmDeleteDialog";
import { Button } from "@/components/ui/button";
import { documentsUsingPicture } from "@/lib/stampUse";
import { cn } from "@/lib/utils";
import { useSignatureStore } from "@/stores/signatureStore";
import { useLocalPngUrl } from "../useLocalPngUrl";

interface Props {
  kind: SignatureKind;
  title: string;
  emptyText: string;
  /** The picture that is chosen, or null. Without it, a click places the
   * picture on the page and nothing stays chosen. */
  chosenId?: string | null;
  onChoose: (picture: SignatureRecord) => void;
  /** The picture left the library, so nothing may wait to place it. */
  onDeleted: (picture: SignatureRecord) => void;
}

/** The saved pictures of one kind: choose one, or delete it. */
export function SavedPictures({ kind, title, emptyText, chosenId, onChoose, onDeleted }: Props) {
  const { t, i18n } = useTranslation("workspace");
  const items = useSignatureStore((state) => state.items).filter((item) => item.kind === kind);
  const loading = useSignatureStore((state) => state.loading);
  const remove = useSignatureStore((state) => state.remove);
  const [deleteTarget, setDeleteTarget] = useState<SignatureRecord | null>(null);
  const [inUseText, setInUseText] = useState<string | null>(null);

  function askToDelete(picture: SignatureRecord) {
    const documents = documentsUsingPicture(picture.file_path);
    if (documents.length === 0) {
      setInUseText(null);
      setDeleteTarget(picture);
      return;
    }
    const names = new Intl.ListFormat(i18n.language, { type: "conjunction" }).format(documents);
    setInUseText(t("signature.in_use", { name: picture.name, documents: names }));
  }

  async function deletePicture() {
    if (deleteTarget === null) return;
    setDeleteTarget(null);
    if (await remove(deleteTarget.id)) onDeleted(deleteTarget);
  }

  return (
    <div>
      <h3 className="mb-2 text-xs font-medium">{title}</h3>
      {loading && (
        <p className="text-xs text-[var(--color-text-muted)]">{t("signature.loading")}</p>
      )}
      {!loading && items.length === 0 && (
        <p className="text-xs text-pretty text-[var(--color-text-muted)]">{emptyText}</p>
      )}
      <div className="space-y-2">
        {items.map((picture) => (
          <SavedPicture
            key={picture.id}
            picture={picture}
            isChosen={chosenId === undefined ? undefined : chosenId === picture.id}
            onChoose={() => onChoose(picture)}
            onDelete={() => askToDelete(picture)}
          />
        ))}
      </div>
      {inUseText !== null && (
        <p role="alert" className="mt-2 text-xs text-pretty text-[var(--color-danger)]">
          {inUseText}
        </p>
      )}
      <ConfirmDeleteDialog
        open={deleteTarget !== null}
        title={t("signature.delete_named", { name: deleteTarget?.name })}
        body={t("signature.delete_confirm", { name: deleteTarget?.name })}
        onConfirm={() => void deletePicture()}
        onCancel={() => setDeleteTarget(null)}
      />
    </div>
  );
}

function SavedPicture({
  picture,
  isChosen,
  onChoose,
  onDelete,
}: {
  picture: SignatureRecord;
  isChosen: boolean | undefined;
  onChoose: () => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation("workspace");
  const url = useLocalPngUrl(picture.file_path);
  return (
    <div
      className={cn(
        "flex items-center gap-2 rounded-md p-2",
        isChosen ? "bg-[var(--color-surface-selected)]" : "bg-[var(--color-surface-raised)]"
      )}
    >
      <button
        type="button"
        onClick={onChoose}
        aria-pressed={isChosen}
        aria-label={
          isChosen === undefined
            ? t("signature.place_named", { name: picture.name })
            : t("stamp.choose_named", { name: picture.name })
        }
        className="min-h-[var(--control-h)] min-w-0 flex-1 rounded-sm text-left transition-colors hover:bg-[var(--color-surface-hover)] focus-visible:ring-2 focus-visible:ring-[var(--color-focus)] focus-visible:ring-offset-2 focus-visible:outline-none"
      >
        {url !== null && (
          // White paper in each theme: a dark pen would not show on a dark tile.
          <img
            src={url}
            alt=""
            className="h-10 w-full bg-white object-contain outline -outline-offset-1 outline-[var(--color-border)]"
          />
        )}
        <span className="mt-1 block truncate px-1 text-xs">{picture.name}</span>
      </button>
      <Button
        type="button"
        size="icon"
        variant="ghost"
        onClick={onDelete}
        aria-label={t("signature.delete_named", { name: picture.name })}
      >
        <Trash2 className="size-4" aria-hidden="true" />
      </Button>
    </div>
  );
}

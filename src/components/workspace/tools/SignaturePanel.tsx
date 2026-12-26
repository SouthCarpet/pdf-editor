import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { PenLine, Upload } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { SignatureRecord } from "@/bindings";
import { Button } from "@/components/ui/button";
import { useSignatureStore } from "@/stores/signatureStore";
import { SavedPictures } from "./SavedPictures";
import { SignatureDrawingDialog } from "./SignatureDrawingDialog";
import {
  BUNDLED_STAMPS,
  bundledStampBytes,
  bundledStampDataUrl,
  type BundledStamp,
} from "./signatureStampAssets";

interface Props {
  onChoose: (signature: SignatureRecord) => void;
  onDeleted: (signature: SignatureRecord) => void;
}

export function SignaturePanel({ onChoose, onDeleted }: Props) {
  const { t } = useTranslation("workspace");
  const error = useSignatureStore((state) => state.error);
  const load = useSignatureStore((state) => state.load);
  const importPath = useSignatureStore((state) => state.importPath);
  const createFromPngBytes = useSignatureStore((state) => state.createFromPngBytes);
  const [drawingOpen, setDrawingOpen] = useState(false);

  const errorText = error === null ? null : t("signature.error", { error });

  useEffect(() => {
    void load();
  }, [load]);

  async function uploadPng() {
    const selected = await open({
      multiple: false,
      directory: false,
      filters: [{ name: "PNG", extensions: ["png"] }],
    });
    if (typeof selected !== "string") return;
    const signature = await importPath(selected, "signature");
    if (signature !== null) onChoose(signature);
  }

  async function chooseStamp(stamp: BundledStamp) {
    const signature = await createFromPngBytes(
      bundledStampBytes(stamp),
      t(stamp.nameKey),
      "signature",
    );
    if (signature !== null) onChoose(signature);
  }

  return (
    <section aria-labelledby="signature-panel-title" className="space-y-4">
      <div>
        <h2 id="signature-panel-title" className="text-sm font-semibold text-balance">
          {t("signature.title")}
        </h2>
        <p className="mt-1 text-xs text-pretty text-[var(--color-text-muted)]">
          {t("signature.description")}
        </p>
      </div>

      <div className="grid grid-cols-2 gap-2">
        <Button onClick={() => setDrawingOpen(true)} className="min-h-[var(--control-h)] gap-2">
          <PenLine className="size-4" aria-hidden="true" />
          {t("signature.draw")}
        </Button>
        <Button
          variant="outline"
          onClick={() => void uploadPng()}
          className="min-h-[var(--control-h)] gap-2"
        >
          <Upload className="size-4" aria-hidden="true" />
          {t("signature.upload")}
        </Button>
      </div>

      <SavedPictures
        kind="signature"
        title={t("signature.saved")}
        emptyText={t("signature.empty")}
        onChoose={onChoose}
        onDeleted={onDeleted}
      />

      <div>
        <h3 className="mb-2 text-xs font-medium">{t("signature.stamps.title")}</h3>
        <div className="grid gap-2">
          {BUNDLED_STAMPS.map((stamp) => (
            <button
              key={stamp.id}
              type="button"
              onClick={() => void chooseStamp(stamp)}
              className="min-h-[var(--control-h)] rounded-md bg-[var(--color-surface-raised)] p-2 text-left transition-colors hover:bg-[var(--color-surface-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--color-focus)] focus-visible:ring-offset-2"
            >
              <img
                src={bundledStampDataUrl(stamp)}
                alt={t(stamp.nameKey)}
                className="h-10 w-full object-contain outline -outline-offset-1 outline-[var(--color-border)]"
              />
            </button>
          ))}
        </div>
      </div>

      {errorText !== null && !drawingOpen && (
        <p role="alert" className="text-xs text-[var(--color-danger)]">
          {errorText}
        </p>
      )}

      <SignatureDrawingDialog
        open={drawingOpen}
        error={errorText}
        onClose={() => setDrawingOpen(false)}
        onSave={async (bytes, name) => {
          const signature = await createFromPngBytes(bytes, name, "signature");
          if (signature === null) return false;
          setDrawingOpen(false);
          onChoose(signature);
          return true;
        }}
      />
    </section>
  );
}

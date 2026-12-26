import { useEffect, useState } from "react";
import { PenLine, Upload } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { SignatureRecord } from "@/bindings";
import { Button } from "@/components/ui/button";
import { pickPictureFile } from "@/lib/pickPictureFile";
import { useSignatureStore } from "@/stores/signatureStore";
import { PictureDialog } from "./PictureDialog";
import { SavedPictures } from "./SavedPictures";
import { SignatureDrawingDialog } from "./SignatureDrawingDialog";

interface Props {
  onChoose: (signature: SignatureRecord) => void;
  onDeleted: (signature: SignatureRecord) => void;
}

export function SignaturePanel({ onChoose, onDeleted }: Props) {
  const { t } = useTranslation("workspace");
  const error = useSignatureStore((state) => state.error);
  const load = useSignatureStore((state) => state.load);
  const [drawingOpen, setDrawingOpen] = useState(false);
  const [pictureFile, setPictureFile] = useState<string | null>(null);

  useEffect(() => {
    void load();
  }, [load]);

  function choose(signature: SignatureRecord) {
    setDrawingOpen(false);
    setPictureFile(null);
    onChoose(signature);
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

      <div className="flex flex-wrap gap-2">
        <Button
          onClick={() => setDrawingOpen(true)}
          className="min-h-[var(--control-h)] grow gap-2"
        >
          <PenLine className="size-4" aria-hidden="true" />
          {t("signature.draw")}
        </Button>
        <Button
          variant="outline"
          onClick={() => void pickPictureFile(t("picture.file_type")).then(setPictureFile)}
          className="min-h-[var(--control-h)] grow gap-2"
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

      {error !== null && (
        <p role="alert" className="text-xs text-pretty text-[var(--color-danger)]">
          {error}
        </p>
      )}

      <SignatureDrawingDialog
        open={drawingOpen}
        onClose={() => setDrawingOpen(false)}
        onSaved={choose}
      />
      {pictureFile !== null && (
        <PictureDialog
          path={pictureFile}
          kind="signature"
          onClose={() => setPictureFile(null)}
          onStored={choose}
        />
      )}
    </section>
  );
}

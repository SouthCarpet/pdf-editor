import { useEffect, useState } from "react";
import { ImagePlus } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { SignatureRecord } from "@/bindings";
import { Button } from "@/components/ui/button";
import { pickPictureFile } from "@/lib/pickPictureFile";
import { useSignatureStore } from "@/stores/signatureStore";
import { PictureDialog } from "./PictureDialog";
import { SavedPictures } from "./SavedPictures";
import { TextStampForm } from "./TextStampForm";

interface Props {
  onChoose: (stamp: SignatureRecord) => void;
  onDeleted: (stamp: SignatureRecord) => void;
}

export function StampPanel({ onChoose, onDeleted }: Props) {
  const { t } = useTranslation("workspace");
  const error = useSignatureStore((state) => state.error);
  const load = useSignatureStore((state) => state.load);
  const [pictureFile, setPictureFile] = useState<string | null>(null);

  useEffect(() => {
    void load();
  }, [load]);

  function choose(stamp: SignatureRecord) {
    setPictureFile(null);
    onChoose(stamp);
  }

  return (
    <section aria-labelledby="stamp-panel-title" className="space-y-4">
      <div>
        <h2 id="stamp-panel-title" className="text-sm font-semibold text-balance">
          {t("stamp.title")}
        </h2>
        <p className="mt-1 text-xs text-pretty text-[var(--color-text-muted)]">
          {t("stamp.description")}
        </p>
      </div>

      <TextStampForm onCreated={choose} />

      <Button
        variant="outline"
        onClick={() => void pickPictureFile(t("picture.file_type")).then(setPictureFile)}
        className="w-full gap-2"
      >
        <ImagePlus className="size-4" aria-hidden="true" />
        {t("stamp.from_picture")}
      </Button>

      <SavedPictures
        kind="stamp"
        title={t("stamp.saved")}
        emptyText={t("stamp.empty")}
        onChoose={onChoose}
        onDeleted={onDeleted}
      />

      {error !== null && (
        <p role="alert" className="text-xs text-pretty text-[var(--color-danger)]">
          {error}
        </p>
      )}
      {pictureFile !== null && (
        <PictureDialog
          path={pictureFile}
          kind="stamp"
          onClose={() => setPictureFile(null)}
          onStored={choose}
        />
      )}
    </section>
  );
}

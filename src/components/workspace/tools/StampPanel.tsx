import { useEffect, useState } from "react";
import { ImagePlus } from "lucide-react";
import { useTranslation } from "react-i18next";
import type { SignatureRecord } from "@/bindings";
import { Button } from "@/components/ui/button";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { pickPictureFile } from "@/lib/pickPictureFile";
import { useSignatureStore } from "@/stores/signatureStore";
import { PictureDialog } from "./PictureDialog";
import { SavedPictures } from "./SavedPictures";
import { TextStampForm } from "./TextStampForm";
import { WatermarkSection } from "./WatermarkSection";

interface Props {
  docId: string;
  pageCount: number;
  onChoose: (stamp: SignatureRecord) => void;
  onDeleted: (stamp: SignatureRecord) => void;
  /** No stamp waits for a click on the page any more. */
  onStopPlacing: () => void;
}

/** A stamp goes to one place, or as a watermark on the pages. */
export function StampPanel({ docId, pageCount, onChoose, onDeleted, onStopPlacing }: Props) {
  const { t } = useTranslation("workspace");
  const error = useSignatureStore((state) => state.error);
  const load = useSignatureStore((state) => state.load);
  const [pictureFile, setPictureFile] = useState<string | null>(null);
  const [isWatermark, setIsWatermark] = useState(false);
  const [watermark, setWatermark] = useState<SignatureRecord | null>(null);

  useEffect(() => {
    void load();
  }, [load]);

  function choose(stamp: SignatureRecord) {
    setPictureFile(null);
    if (isWatermark) setWatermark(stamp);
    else onChoose(stamp);
  }

  function forget(stamp: SignatureRecord) {
    if (watermark?.id === stamp.id) setWatermark(null);
    onDeleted(stamp);
  }

  function changeUse(use: string) {
    // A click on the choice that is on gives an empty text.
    if (use === "") return;
    setIsWatermark(use === "pages");
    onStopPlacing();
  }

  return (
    <section aria-labelledby="stamp-panel-title" className="space-y-4">
      <div>
        <h2 id="stamp-panel-title" className="text-sm font-semibold text-balance">
          {t("stamp.title")}
        </h2>
        <p className="mt-1 text-xs text-pretty text-[var(--color-text-muted)]">
          {t(isWatermark ? "stamp.watermark.description" : "stamp.description")}
        </p>
      </div>

      <ToggleGroup
        type="single"
        value={isWatermark ? "pages" : "place"}
        onValueChange={changeUse}
        aria-label={t("stamp.use.title")}
      >
        <ToggleGroupItem value="place">{t("stamp.use.place")}</ToggleGroupItem>
        <ToggleGroupItem value="pages">{t("stamp.use.pages")}</ToggleGroupItem>
      </ToggleGroup>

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
        chosenId={isWatermark ? (watermark?.id ?? null) : undefined}
        onChoose={choose}
        onDeleted={forget}
      />

      {isWatermark && <WatermarkSection docId={docId} pageCount={pageCount} stamp={watermark} />}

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

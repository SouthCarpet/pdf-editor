import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  commands,
  type PictureBackground,
  type PictureFile,
  type PicturePreview,
  type SignatureKind,
  type SignatureRecord,
} from "@/bindings";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { SliderRow } from "@/components/ui/slider-row";
import { NO_FILL_PATTERN } from "@/lib/color";
import { saveErrorText } from "@/lib/saveError";
import { useSignatureStore } from "@/stores/signatureStore";

const FIRST_TOLERANCE = 30;

interface Props {
  /** The picked file. */
  path: string;
  kind: SignatureKind;
  onClose: () => void;
  onStored: (picture: SignatureRecord) => void;
}

/** A picture file becomes a signature or a stamp. The user sees it first,
 * with or without its white background. */
export function PictureDialog({ path, kind, onClose, onStored }: Props) {
  const { t } = useTranslation("workspace");
  const importPicture = useSignatureStore((state) => state.importPicture);
  const [file, setFile] = useState<PictureFile | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [removesWhite, setRemovesWhite] = useState(false);
  const [tolerance, setTolerance] = useState(FIRST_TOLERANCE);
  const [saving, setSaving] = useState(false);
  const wantedTolerance = removesWhite ? tolerance : null;
  const cleaned = useWithoutWhite(file, wantedTolerance);

  useEffect(() => {
    let isOpen = true;
    void commands.pictureOpen(path).then((result) => {
      if (!isOpen) return;
      if (result.status === "error") {
        setError(saveErrorText(result.error));
        return;
      }
      setFile(result.data);
      setName(result.data.name);
      setRemovesWhite(result.data.background === "white");
    });
    return () => {
      isOpen = false;
    };
  }, [path]);

  async function store() {
    setSaving(true);
    setError(null);
    const stored = await importPicture({
      path,
      name: name.trim(),
      kind,
      tolerance: wantedTolerance,
    });
    setSaving(false);
    if (stored.ok) onStored(stored.picture);
    else setError(stored.error);
  }

  return (
    <Dialog open onOpenChange={(next) => !next && onClose()}>
      <DialogContent
        closeLabel={t("common:close")}
        className="w-[min(560px,calc(100vw-2rem))] space-y-4"
      >
        <DialogHeader>
          <DialogTitle>
            {t(kind === "stamp" ? "picture.stamp_title" : "picture.signature_title")}
          </DialogTitle>
          <DialogDescription>{t("picture.description")}</DialogDescription>
        </DialogHeader>
        {file === null && error === null && (
          <p className="text-xs text-[var(--color-text-muted)]">{t("picture.loading")}</p>
        )}
        {file !== null && (
          <>
            <PicturePreviewArea png={cleaned?.png ?? file.preview} />
            {cleaned?.empty && (
              <p role="status" className="text-xs text-pretty">
                {t("picture.nothing_left")}
              </p>
            )}
            <WhiteChoice
              background={file.background}
              checked={removesWhite}
              onChange={setRemovesWhite}
            />
            {removesWhite && (
              <SliderRow
                label={t("picture.tolerance")}
                value={tolerance}
                min={5}
                max={80}
                step={1}
                display={String(tolerance)}
                onChange={setTolerance}
              />
            )}
            <label className="block text-xs font-medium">
              {t("picture.name")}
              <input
                value={name}
                onChange={(event) => setName(event.target.value)}
                className="k-input w-full min-w-0"
              />
            </label>
          </>
        )}
        {error !== null && (
          <p role="alert" className="text-xs text-pretty text-[var(--color-danger)]">
            {error}
          </p>
        )}
        <DialogFooter>
          <Button type="button" variant="ghost" onClick={onClose}>
            {t("common:cancel")}
          </Button>
          <Button
            type="button"
            onClick={() => void store()}
            disabled={file === null || saving || name.trim() === ""}
          >
            {t(kind === "stamp" ? "picture.save_stamp" : "picture.save_signature")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/**
 * The small picture without its white, or null when the white stays. Each
 * position of the slider asks Rust, and the answers can come in any order, so
 * only the answer for the last position counts.
 */
function useWithoutWhite(
  file: PictureFile | null,
  tolerance: number | null
): PicturePreview | null {
  const [cleaned, setCleaned] = useState<PicturePreview | null>(null);
  const preview = file?.preview;

  useEffect(() => {
    if (preview === undefined || tolerance === null) return;
    let isLast = true;
    void commands.pictureWithoutWhite(preview, tolerance).then((result) => {
      if (isLast && result.status === "ok") setCleaned(result.data);
    });
    return () => {
      isLast = false;
    };
  }, [preview, tolerance]);

  return tolerance === null ? null : cleaned;
}

function PicturePreviewArea({ png }: { png: number[] }) {
  const { t } = useTranslation("workspace");
  const url = useMemo(() => {
    const binary = Array.from(png, (byte) => String.fromCharCode(byte)).join("");
    return `data:image/png;base64,${btoa(binary)}`;
  }, [png]);
  return (
    <div
      className="flex h-56 items-center justify-center border border-[var(--color-border)] p-2"
      style={{ background: NO_FILL_PATTERN }}
    >
      <img src={url} alt={t("picture.preview")} className="max-h-full max-w-full object-contain" />
    </div>
  );
}

function WhiteChoice({
  background,
  checked,
  onChange,
}: {
  background: PictureBackground;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  const { t } = useTranslation("workspace");
  const isOffered = background === "white";
  return (
    <div className="space-y-1 text-xs">
      <label className="flex items-center gap-2">
        <Checkbox
          checked={checked}
          disabled={!isOffered}
          aria-describedby={isOffered ? undefined : "white-choice-reason"}
          onCheckedChange={(next) => onChange(next === true)}
        />
        {t("picture.remove_white")}
      </label>
      {!isOffered && (
        <p id="white-choice-reason" className="text-pretty text-[var(--color-text-muted)]">
          {t(background === "transparent" ? "picture.is_transparent" : "picture.no_white_border")}
        </p>
      )}
    </div>
  );
}

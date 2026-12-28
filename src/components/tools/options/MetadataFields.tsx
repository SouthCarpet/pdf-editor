// Which fields of the document information go. The first box takes them all.
import { useRef } from "react";
import { useTranslation } from "react-i18next";
import type { MetadataField } from "@/bindings";
import { CheckField, SubOptions } from "./fields";
import { METADATA_FIELDS } from "./defaults";

interface Props {
  value: MetadataField[];
  onChange: (fields: MetadataField[]) => void;
}

export function MetadataFields({ value, onChange }: Props) {
  const { t } = useTranslation("tools");
  const box = useRef<HTMLDivElement>(null);
  const labels: Record<MetadataField, string> = {
    title: t("optimize.metadata.title"),
    author: t("optimize.metadata.author"),
    subject: t("optimize.metadata.subject"),
    keywords: t("optimize.metadata.keywords"),
    creator: t("optimize.metadata.creator"),
    producer: t("optimize.metadata.producer"),
    creation_date: t("optimize.metadata.creation_date"),
    mod_date: t("optimize.metadata.mod_date"),
  };

  function toggle(field: MetadataField, removed: boolean) {
    const next = METADATA_FIELDS.filter((other) =>
      other === field ? removed : value.includes(other),
    );
    // The last box takes the whole list away, and the focus with it.
    if (next.length === 0) box.current?.querySelector("input")?.focus();
    onChange(next);
  }

  return (
    <div ref={box} className="space-y-3">
      <CheckField
        label={t("optimize.remove_metadata")}
        checked={value.length > 0}
        onChange={(all) => onChange(all ? [...METADATA_FIELDS] : [])}
      />
      {value.length > 0 && (
        <SubOptions>
          <fieldset
            className="grid grid-cols-2 gap-x-4 gap-y-2"
            aria-label={t("optimize.metadata_fields")}
          >
            {METADATA_FIELDS.map((field) => (
              <CheckField
                key={field}
                label={labels[field]}
                checked={value.includes(field)}
                onChange={(removed) => toggle(field, removed)}
              />
            ))}
          </fieldset>
        </SubOptions>
      )}
    </div>
  );
}

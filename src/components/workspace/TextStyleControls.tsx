// The font, size, colour and alignment of a text. The annotation panel and
// the bar on the page show the same controls in the same order.
import { useEffect, useRef, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
  AlignCenter,
  AlignLeft,
  AlignRight,
  AlignVerticalJustifyCenter,
  AlignVerticalJustifyEnd,
  AlignVerticalJustifyStart,
  Bold,
  Italic,
  Strikethrough,
  Underline,
  type LucideIcon,
} from "lucide-react";
import type { SystemFont, TextStyle } from "@/bindings";
import { ColorPicker } from "@/components/ui/color-picker";
import { FontPicker } from "@/components/ui/font-picker";
import { FontSizeField } from "@/components/ui/font-size-field";
import { findFace, isBold, resolveFace, useFontList } from "@/lib/fontList";
import { hexToRgb01, rgb01ToHex } from "./pendingAnnotationGeometry";
import { useMissingCharacters } from "./useMissingCharacters";

const DEFAULT_SIZE_PT = 12;
const COLOR_KEY = "annotation.freetext";

interface TextStyleControlsProps {
  style: TextStyle;
  /** The text that will have the style, for the note about characters that
   * the font does not have. */
  text: string;
  onChange: (style: TextStyle) => void;
}

function withFace(style: TextStyle, face: SystemFont): TextStyle {
  return {
    ...style,
    font_family: face.family,
    font_postscript_name: face.postscript_name,
    bold: isBold(face),
    italic: face.italic,
  };
}

/** Takes the family that the user chose. A family from the list that is
 * still loading waits for its faces. */
function useFamilyChoice(style: TextStyle, onChange: (style: TextStyle) => void) {
  const latest = useRef<{ style: TextStyle; onChange: (style: TextStyle) => void } | null>(null);
  useEffect(() => {
    latest.current = { style, onChange };
    return () => {
      latest.current = null;
    };
  }, [style, onChange]);

  return async (family: string) => {
    const faceOf = () => {
      const now = latest.current?.style ?? style;
      return resolveFace(useFontList.getState().fonts, family, now.bold, now.italic);
    };
    if (faceOf() === null) await useFontList.getState().load();
    const face = faceOf();
    if (face !== null) latest.current?.onChange(withFace(latest.current.style, face));
  };
}

export function TextStyleControls({ style, text, onChange }: TextStyleControlsProps) {
  const { t } = useTranslation("workspace");
  const load = useFontList((s) => s.load);
  const chooseFamily = useFamilyChoice(style, onChange);

  useEffect(() => void load(), [load]);

  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
      <div className="min-w-40 max-w-64 flex-1">
        <FontPicker family={style.font_family} onChoose={(family) => void chooseFamily(family)} />
      </div>
      <StyleToggles style={style} onChange={onChange} />
      <FontSizeField
        value={style.size_pt ?? DEFAULT_SIZE_PT}
        onChange={(size_pt) => onChange({ ...style, size_pt })}
      />
      <ColorPicker
        label={t("pending_annotation.color_label")}
        toolKey={COLOR_KEY}
        value={rgb01ToHex(style.color)}
        onChange={(hex) => onChange({ ...style, color: hexToRgb01(hex) })}
      />
      <AlignmentButtons style={style} onChange={onChange} />
      <FontProblemNote style={style} text={text} />
    </div>
  );
}

type StyleProps = Omit<TextStyleControlsProps, "text">;

function StyleToggles({ style, onChange }: StyleProps) {
  const { t } = useTranslation("workspace");
  const fonts = useFontList((s) => s.fonts);
  const loading = useFontList((s) => s.state === "loading");

  /** Bold and Italic change the face, so the family must have that face. */
  function faceToggle(bold: boolean, italic: boolean, tooltip: string) {
    const face = findFace(fonts, style.font_family, bold, italic);
    const missing = {
      "false-false": t("pending_annotation.no_regular", { font: style.font_family }),
      "true-false": t("pending_annotation.no_bold", { font: style.font_family }),
      "false-true": t("pending_annotation.no_italic", { font: style.font_family }),
      "true-true": t("pending_annotation.no_bold_italic", { font: style.font_family }),
    }[`${bold}-${italic}`];
    const reason = loading ? t("common:font_picker.loading") : missing;
    return {
      disabled: face === null,
      title: face === null ? reason : tooltip,
      onClick: () => face !== null && onChange(withFace(style, face)),
    };
  }

  return (
    <ButtonGroup label={t("pending_annotation.style")}>
      <IconToggle
        icon={Bold}
        label={t("pending_annotation.bold")}
        pressed={style.bold}
        {...faceToggle(!style.bold, style.italic, t("pending_annotation.bold_tooltip"))}
      />
      <IconToggle
        icon={Italic}
        label={t("pending_annotation.italic")}
        pressed={style.italic}
        {...faceToggle(style.bold, !style.italic, t("pending_annotation.italic_tooltip"))}
      />
      <IconToggle
        icon={Underline}
        label={t("pending_annotation.underline")}
        title={t("pending_annotation.underline_tooltip")}
        pressed={style.underline}
        onClick={() => onChange({ ...style, underline: !style.underline })}
      />
      <IconToggle
        icon={Strikethrough}
        label={t("pending_annotation.strikethrough")}
        title={t("pending_annotation.strikethrough_tooltip")}
        pressed={style.strikethrough}
        onClick={() => onChange({ ...style, strikethrough: !style.strikethrough })}
      />
    </ButtonGroup>
  );
}

function AlignmentButtons({ style, onChange }: StyleProps) {
  const { t } = useTranslation("workspace");
  const horizontal = [
    { value: "left", icon: AlignLeft, label: t("pending_annotation.align_left"), title: t("pending_annotation.align_left_tooltip") },
    { value: "center", icon: AlignCenter, label: t("pending_annotation.align_center"), title: t("pending_annotation.align_center_tooltip") },
    { value: "right", icon: AlignRight, label: t("pending_annotation.align_right"), title: t("pending_annotation.align_right_tooltip") },
  ] as const;
  const vertical = [
    { value: "top", icon: AlignVerticalJustifyStart, label: t("pending_annotation.align_top"), title: t("pending_annotation.align_top_tooltip") },
    { value: "middle", icon: AlignVerticalJustifyCenter, label: t("pending_annotation.align_middle"), title: t("pending_annotation.align_middle_tooltip") },
    { value: "bottom", icon: AlignVerticalJustifyEnd, label: t("pending_annotation.align_bottom"), title: t("pending_annotation.align_bottom_tooltip") },
  ] as const;
  return (
    <div className="flex gap-3">
      <ButtonGroup label={t("pending_annotation.horizontal_alignment")}>
        {horizontal.map(({ value, ...button }) => (
          <IconToggle
            key={value}
            {...button}
            pressed={style.align === value}
            onClick={() => onChange({ ...style, align: value })}
          />
        ))}
      </ButtonGroup>
      <ButtonGroup label={t("pending_annotation.vertical_alignment")}>
        {vertical.map(({ value, ...button }) => (
          <IconToggle
            key={value}
            {...button}
            pressed={style.vertical_align === value}
            onClick={() => onChange({ ...style, vertical_align: value })}
          />
        ))}
      </ButtonGroup>
    </div>
  );
}

function ButtonGroup({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div role="group" aria-label={label} className="flex">
      {children}
    </div>
  );
}

interface IconToggleProps {
  icon: LucideIcon;
  label: string;
  /** What the button does, or why it cannot do it. */
  title: string;
  pressed: boolean;
  disabled?: boolean;
  onClick: () => void;
}

function IconToggle({ icon: Icon, label, pressed, ...button }: IconToggleProps) {
  return (
    <button
      type="button"
      aria-label={label}
      aria-pressed={pressed}
      {...button}
      className="k-btn k-btn-secondary k-icon-btn relative -ml-px rounded-none first:ml-0 first:rounded-l-[var(--radius-md)] last:rounded-r-[var(--radius-md)] focus-visible:z-10 aria-pressed:z-[1] enabled:aria-pressed:border-[var(--color-accent)] aria-pressed:bg-[var(--color-surface-selected)]"
    >
      <Icon className="h-4 w-4" aria-hidden="true" />
    </button>
  );
}

/** A space or a control character has no picture, so its code is shown. */
function characterName(character: string): string {
  if (/[^\s\p{C}\p{M}]/u.test(character)) return character;
  return `U+${(character.codePointAt(0) ?? 0).toString(16).toUpperCase().padStart(4, "0")}`;
}

function FontProblemNote({ style, text }: { style: TextStyle; text: string }) {
  const { t } = useTranslation("workspace");
  const problem = useMissingCharacters(style.font_postscript_name, text);
  if (problem === null) return null;
  const note =
    problem === "not_available"
      ? t("errors:font_not_available", { font: style.font_postscript_name })
      : t("pending_annotation.missing_characters", {
          font: style.font_family,
          characters: problem.characters.map(characterName).join(" "),
        });
  return (
    <p role="status" className="basis-full text-xs text-[var(--color-warning)]">
      {note}
    </p>
  );
}

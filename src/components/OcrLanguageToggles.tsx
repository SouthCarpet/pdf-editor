// The installed OCR languages as buttons. OCR of the open document and the
// OCR of Optimize show the same ones.
interface Props {
  available: readonly string[];
  selected: readonly string[];
  onChange: (languages: string[]) => void;
}

export function OcrLanguageToggles({ available, selected, onChange }: Props) {
  const toggle = (language: string) =>
    onChange(
      selected.includes(language)
        ? selected.filter((other) => other !== language)
        : [...selected, language],
    );
  return (
    <div className="flex flex-wrap gap-1">
      {available.map((language) => (
        <button
          type="button"
          key={language}
          aria-pressed={selected.includes(language)}
          onClick={() => toggle(language)}
          className="k-toggle"
        >
          {language}
        </button>
      ))}
    </div>
  );
}

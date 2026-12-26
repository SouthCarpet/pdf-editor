import { Slider } from "@/components/ui/slider";

interface Props {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  /** The value with its unit. */
  display: string;
  onChange: (value: number) => void;
}

/** A slider with its name before it and its value after it. */
export function SliderRow({ label, value, min, max, step, display, onChange }: Props) {
  return (
    <div className="flex items-center gap-2 text-xs">
      <span className="w-20 shrink-0 text-[var(--color-text-muted)]">{label}</span>
      <Slider
        aria-label={label}
        aria-valuetext={display}
        value={[value]}
        min={min}
        max={max}
        step={step}
        onValueChange={([next]) => onChange(next)}
        className="flex-1"
      />
      <span className="w-12 shrink-0 text-right tabular-nums">{display}</span>
    </div>
  );
}

// A field for a value that is no text, such as a list of pages. The text stays
// as the user types it: "1, " on the way to "1, 3" keeps its comma.
import { useId, useState } from "react";
import { Input } from "@/components/ui/input";
import { FieldError } from "./fields";

interface Props<T> {
  label: string;
  hint?: string;
  placeholder?: string;
  value: T;
  write: (value: T) => string;
  /** Undefined: the text is no such value. */
  read: (text: string) => T | undefined;
  /** What the step gets for a wrong text. Without it the last right value stays. */
  whenWrong?: T;
  /** The sentence for a wrong text. */
  problem: string;
  onChange: (value: T) => void;
}

const isSame = (left: unknown, right: unknown) => JSON.stringify(left) === JSON.stringify(right);

export function TypedField<T>(props: Props<T>) {
  const { label, hint, placeholder, value, write, read, whenWrong, problem, onChange } = props;
  const id = useId();
  const [typed, setTyped] = useState({ text: write(value), value });
  // A value that this field did not send, such as the one of another preset.
  const text = isSame(typed.value, value) ? typed.text : write(value);
  const isWrong = read(text) === undefined;

  function change(next: string) {
    const found = read(next) ?? whenWrong ?? value;
    setTyped({ text: next, value: found });
    if (!isSame(found, value)) onChange(found);
  }

  return (
    <div className="k-field-block">
      <label className="k-label" htmlFor={id}>
        {label}
      </label>
      <Input
        id={id}
        type="text"
        value={text}
        placeholder={placeholder}
        aria-invalid={isWrong}
        aria-describedby={isWrong ? `${id}-problem` : undefined}
        onChange={(event) => change(event.target.value)}
      />
      {isWrong && <FieldError id={`${id}-problem`}>{problem}</FieldError>}
      {hint && <p className="k-caption">{hint}</p>}
    </div>
  );
}

/** One page of the document. The user counts from 1, the value from 0. */
export function PageNumberField(props: {
  label: string;
  index: number;
  problem: string;
  onChange: (index: number) => void;
}) {
  return (
    <TypedField
      label={props.label}
      value={props.index}
      write={(index) => String(index + 1)}
      read={(text) => (/^[1-9]\d*$/.test(text.trim()) ? Number(text) - 1 : undefined)}
      problem={props.problem}
      onChange={props.onChange}
    />
  );
}

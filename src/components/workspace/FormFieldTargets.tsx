// The fields of the form as click targets on the page. The page itself draws
// them, so a target is transparent. It lies under the items that wait for a
// save, and it is there only while no placement waits for its click: then the
// click puts the new field or the picture on the page.
import { Group, Rect } from "react-konva";
import type { ScreenField } from "./formFieldBoxes";

interface Props {
  fields: readonly ScreenField[];
  onSelect: (fieldId: string) => void;
}

export function FormFieldTargets({ fields, onSelect }: Props) {
  return (
    <Group>
      {fields.map(({ fieldId, box }, index) => (
        <Rect
          key={`${fieldId}:${index}`}
          name={`form-field-${fieldId}`}
          {...box}
          fill="transparent"
          onClick={() => onSelect(fieldId)}
          onTap={() => onSelect(fieldId)}
        />
      ))}
    </Group>
  );
}

// A frame around each box of the selected form field on this page.
import { useEffect, useRef } from "react";
import type { FieldSelection } from "@/stores/openFormStore";
import type { ScreenRect } from "./detectedFieldGeometry";
import type { ScreenField } from "./formFieldBoxes";

interface Props {
  fields: readonly ScreenField[];
  selection: FieldSelection;
}

export function SelectedFieldMark({ fields, selection }: Props) {
  const boxes = fields.filter(({ fieldId }) => fieldId === selection.fieldId);
  return boxes.map(({ box }, index) => (
    <Frame
      key={`${selection.serial}:${index}`}
      box={box}
      comesIntoView={index === 0 && selection.by === "list"}
    />
  ));
}

function Frame({ box, comesIntoView }: { box: ScreenRect; comesIntoView: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  // Once for each request: a later zoom or a scroll of the user stays.
  const isWanted = useRef(comesIntoView);
  useEffect(() => {
    if (!isWanted.current) return;
    isWanted.current = false;
    ref.current?.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  }, []);
  return (
    <div
      ref={ref}
      aria-hidden="true"
      data-selected-field
      className="pointer-events-none absolute scroll-m-8 outline-2 outline-offset-1 outline-[var(--color-accent)]"
      style={{ left: box.x, top: box.y, width: box.width, height: box.height }}
    />
  );
}

// Plan 050 task D2-UX: the one Konva `Stage` the Edit tool's page view
// needs. A field-fill click and a pending-annotation drag both need real
// pointer hit-testing, and two overlapping `Stage`s always block each
// other's clicks (a `Stage`'s container `<div>` covers the full page area
// and intercepts every pointer event over it, drawn shape or not) - so this
// composes the detected-fields layer and the pending-FreeText preview into
// one `OverlayCanvas` instead of stacking two.
import type { PageViewport } from "pdfjs-dist";
import type { DetectedFormField } from "@/bindings";
import type { ClientAnnotation } from "@/stores/annotationsStore";
import { DetectedFieldsGroup } from "./DetectedFieldsOverlay";
import type { ScreenField } from "./formFieldBoxes";
import { FormFieldTargets } from "./FormFieldTargets";
import type { ScreenRect } from "./detectedFieldGeometry";
import { OverlayCanvas } from "./OverlayCanvas";
import { PendingFormValueLayer } from "./PendingFormValueLayer";
import { PendingFreeTextLayer } from "./PendingFreeTextLayer";
import type { PendingFormValue } from "./pendingFormValues";
import { PendingStampLayer } from "./PendingStampLayer";
import { PendingOwnFieldLayer } from "./PendingOwnFieldLayer";
import { PendingShapeLayer } from "./PendingShapeLayer";
import { ShapeSelection, ShapeTargets } from "./PendingShapeTargets";
import { shapesOnPage, type ShapePlace } from "./pendingShapeGeometry";
import { useShapeEditing } from "./useShapeEditing";
import { OwnFieldHandles } from "./OwnFieldHandles";
import type { OwnFieldKind } from "@/bindings";

interface Props {
  width: number;
  height: number;
  page: number;
  viewport: PageViewport;
  detectedFields: DetectedFormField[] | null;
  filledIds: Set<string>;
  onPickField: (field: DetectedFormField, screenRect: ScreenRect) => void;
  pendingAnnotations: ClientAnnotation[];
  /** Plan 119 p1c: typed AcroForm values, drawn read-only at their widgets. */
  formValues: PendingFormValue[];
  selectedPendingId: string | null;
  onSelectPending: (clientId: string) => void;
  onPendingRectChange: (clientId: string, rect: [number, number, number, number]) => void;
  onShapeChange: (clientId: string, place: ShapePlace) => void;
  stampPlacement: { imagePath: string; aspectRatio: number } | null;
  pageWidth: number;
  pageHeight: number;
  onPlaceStamp: (rect: [number, number, number, number]) => void;
  fieldPlacement?: OwnFieldKind | null;
  onPlaceField?: (rect: [number, number, number, number]) => void;
  ownFieldsEditable?: boolean;
  /** The fields of the form that a click selects. */
  formFields?: readonly ScreenField[];
  onSelectFormField?: (fieldId: string) => void;
}

interface PreviewProps {
  width: number;
  height: number;
  page: number;
  viewport: PageViewport;
  pendingAnnotations: ClientAnnotation[];
  formValues: PendingFormValue[];
  pageWidth: number;
  pageHeight: number;
}

const ignore = () => { };

/** Plan 119 p1: the pending values of this page (plan 119 p1c: and the
 * typed AcroForm values), drawn but not editable,
 * for every tool and sub-tool that does not mount `EditPageOverlay`. The
 * stage takes no pointer events, so the tool's own overlay (crop, OCR
 * selection) still gets every click. */
export function PendingPreviewOverlay({
  width,
  height,
  page,
  viewport,
  pendingAnnotations,
  formValues,
  pageWidth,
  pageHeight,
}: PreviewProps) {
  const shapes = shapesOnPage(pendingAnnotations, page);
  return (
    <>
      <PendingShapeLayer width={width} height={height} viewport={viewport} shapes={shapes} />
      <OverlayCanvas width={width} height={height} interactive={false}>
        <PendingStampLayer
          page={page}
          pageWidth={pageWidth}
          pageHeight={pageHeight}
          viewport={viewport}
          annotations={pendingAnnotations}
          selectedId={null}
          placement={null}
          onSelect={ignore}
          onRectChange={ignore}
          onPlace={ignore}
        />
        <PendingFreeTextLayer
          page={page}
          viewport={viewport}
          annotations={pendingAnnotations}
          selectedId={null}
          onSelect={ignore}
          onRectChange={ignore}
        />
        <PendingFormValueLayer page={page} viewport={viewport} values={formValues} />
        <PendingOwnFieldLayer
          interactive={false}
          page={page}
          viewport={viewport}
          annotations={pendingAnnotations}
          selectedId={null}
          onSelect={ignore}
          onRectChange={ignore}
        />
      </OverlayCanvas>
    </>
  );
}

export function EditPageOverlay({
  width,
  height,
  page,
  viewport,
  detectedFields,
  filledIds,
  onPickField,
  pendingAnnotations,
  formValues,
  selectedPendingId,
  onSelectPending,
  onPendingRectChange,
  onShapeChange,
  stampPlacement,
  pageWidth,
  pageHeight,
  onPlaceStamp,
  fieldPlacement = null,
  onPlaceField,
  ownFieldsEditable = true,
  formFields = [],
  onSelectFormField = ignore,
}: Props) {
  const selectedOwnField = pendingAnnotations.find((field) =>
    field.type === "form_field" && !field.__deleted && field.page === page && field.__clientId === selectedPendingId);
  const shapes = useShapeEditing(pendingAnnotations, page, {
    viewport,
    selectedId: selectedPendingId,
    onSelect: onSelectPending,
    onChange: onShapeChange,
  });
  return (
    <>
      <PendingShapeLayer width={width} height={height} viewport={viewport} shapes={shapes.shown} />
      <OverlayCanvas width={width} height={height}>
        <ShapeTargets {...shapes} />
        <PendingStampLayer
          page={page}
          pageWidth={pageWidth}
          pageHeight={pageHeight}
          viewport={viewport}
          annotations={pendingAnnotations}
          selectedId={selectedPendingId}
          placement={stampPlacement}
          onSelect={onSelectPending}
          onRectChange={onPendingRectChange}
          onPlace={onPlaceStamp}
        />
        {detectedFields !== null && detectedFields.length > 0 && (
          <DetectedFieldsGroup
            fields={detectedFields}
            viewport={viewport}
            filledIds={filledIds}
            onPick={onPickField}
          />
        )}
        {stampPlacement === null && fieldPlacement === null && (
          <FormFieldTargets fields={formFields} onSelect={onSelectFormField} />
        )}
        <PendingFreeTextLayer
          page={page}
          viewport={viewport}
          annotations={pendingAnnotations}
          selectedId={selectedPendingId}
          onSelect={onSelectPending}
          onRectChange={onPendingRectChange}
        />
        <PendingFormValueLayer page={page} viewport={viewport} values={formValues} />
        <ShapeSelection {...shapes} />
        <PendingOwnFieldLayer
          interactive={ownFieldsEditable}
          page={page}
          viewport={viewport}
          annotations={pendingAnnotations}
          selectedId={selectedPendingId}
          onSelect={onSelectPending}
          onRectChange={onPendingRectChange}
          placement={fieldPlacement}
          onPlace={onPlaceField}
        />
      </OverlayCanvas>
      {ownFieldsEditable && selectedOwnField && (
        <OwnFieldHandles viewport={viewport} field={selectedOwnField} onRectChange={onPendingRectChange} />
      )}
    </>
  );
}

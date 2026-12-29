import { useRef } from "react";
import { FileDropzone, type FileKinds } from "@/components/FileDropzone";
import { FileList } from "./FileList";
import type { ListedFile } from "./useFileList";

interface ToolFilesProps extends FileKinds {
  files: readonly ListedFile[];
  multiple?: boolean;
  onAdd: (paths: string[]) => void;
  onRemove: (id: string) => void;
  /** Only for a tool where the order of the files counts. */
  onMove?: (id: string, to: number) => void;
}

/** The place where a tool takes its files, and the list of them. */
export function ToolFiles({ files, multiple = true, onAdd, onRemove, onMove, ...kinds }: ToolFilesProps) {
  const zone = useRef<HTMLDivElement>(null);
  return (
    <div className="space-y-6">
      <div ref={zone}>
        <FileDropzone {...kinds} multiple={multiple} onFiles={onAdd} />
      </div>
      <FileList
        files={files}
        onRemove={onRemove}
        onMove={onMove}
        onEmpty={() => zone.current?.querySelector("button")?.focus()}
      />
    </div>
  );
}

interface ToolFileProps extends FileKinds {
  path: string | null;
  onChange: (path: string | null) => void;
}

/** The same for a tool that takes one file. The next file takes its place. */
export function ToolFile({ path, onChange, ...kinds }: ToolFileProps) {
  return (
    <ToolFiles
      {...kinds}
      files={path === null ? [] : [{ id: path, path }]}
      multiple={false}
      onAdd={([first]) => onChange(first)}
      onRemove={() => onChange(null)}
    />
  );
}

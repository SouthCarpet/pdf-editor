// Writes a staged plan of Organize: one tool command for each stage of the
// `ApplyPlan` (reorder, imports, blank pages, turns).
import { commands } from "@/bindings";
import type { ToolError, ToolWriteResult } from "@/lib/documentSave";
import type { WorkFiles } from "@/lib/workFiles";
import { mergeImportSplit, type ApplyStage } from "../tools/organizeModel";

/** A command of an Organize run failed; `error` is the command's error. */
class StageFailed extends Error {
  constructor(readonly error: ToolError) {
    super(error.key);
  }
}

/**
 * One Organize run. It applies the stages of an `ApplyPlan`, one tool
 * command for each stage, and writes every stage into a new file in the app
 * work folder, never next to the user's file (spec 6.8). The files come from
 * the `WorkFiles` of the save, which deletes all of them when the save ends.
 */
class OrganizeRun {
  private pendingExtract: { path: string; count: number } | null = null;
  private hasCurrent = false;

  constructor(
    public current: string,
    private pageCount: number,
    private readonly work: WorkFiles,
  ) {}

  async applyAll(stages: ApplyStage[]): Promise<void> {
    for (const stage of stages) await this.applyStage(stage);
  }

  /** Runs `write` into a new work file and gives the path of that file. */
  private async toWorkFile(
    label: string,
    write: (output: string) => Promise<ToolWriteResult>,
  ): Promise<string> {
    const path = await this.work.newFile(label);
    if (path.status === "error") throw new StageFailed(path.error);
    const result = await write(path.data);
    if (result.status === "error") throw new StageFailed(result.error);
    return path.data;
  }

  private async applyStage(stage: ApplyStage): Promise<void> {
    const input = this.current;
    const job_id = crypto.randomUUID();
    switch (stage.type) {
      case "reorder":
        this.current = await this.toWorkFile("reorder", (output) =>
          commands.reorderPagesCmd({ input, output, new_order: stage.new_order, job_id }),
        );
        this.pageCount = stage.new_order.length;
        this.hasCurrent = true;
        return;
      case "extract_import": {
        const { pages } = stage;
        const path = await this.toWorkFile("extract", (output) =>
          commands.extractPagesCmd({ input: stage.input, pages, output, job_id }),
        );
        this.pendingExtract = { path, count: pages.length };
        return;
      }
      case "merge_import":
        return this.merge(stage.after_page_index);
      case "insert_blank": {
        const { after_page_index, width, height } = stage;
        this.current = await this.toWorkFile("blank", (output) =>
          commands.insertBlankPageCmd({ input, output, after_page_index, width, height, job_id }),
        );
        this.pageCount += 1;
        this.hasCurrent = true;
        return;
      }
      case "rotate":
        this.current = await this.toWorkFile("rotate", (output) =>
          commands.rotatePagesCmd({ input, output, rotations: stage.rotations, job_id }),
        );
    }
  }

  private async merge(afterPageIndex: number): Promise<void> {
    const extracted = this.pendingExtract;
    if (!extracted) return;
    this.pendingExtract = null;
    if (!this.hasCurrent || this.pageCount === 0) {
      this.current = extracted.path;
      this.pageCount = extracted.count;
      this.hasCurrent = true;
      return;
    }
    const inputs = await this.mergeInputs(afterPageIndex, extracted.path);
    this.current = await this.toWorkFile("merge", (output) =>
      commands.mergePdfsCmd({ inputs, output, job_id: crypto.randomUUID() }),
    );
    this.pageCount += extracted.count;
  }

  /** The files to merge, in order, so the import lands after `afterPageIndex`. */
  private async mergeInputs(afterPageIndex: number, imported: string): Promise<string[]> {
    const split = mergeImportSplit(afterPageIndex, this.pageCount);
    if (split.mode === "prepend") return [imported, this.current];
    if (split.mode === "append") return [this.current, imported];
    const input = this.current;
    const extract = (label: string, pages: number[]) =>
      this.toWorkFile(label, (output) =>
        commands.extractPagesCmd({ input, pages, output, job_id: crypto.randomUUID() }),
      );
    const prefix = await extract("prefix", split.prefix);
    const suffix = await extract("suffix", split.suffix);
    return [prefix, imported, suffix];
  }
}

/**
 * The `write` step of an Organize save: it applies `stages` to `source` in
 * work files of `work` and copies the result to `output` (also a work file).
 * `commitToolOutput` deletes every one of them, after a success and after a
 * failure, and reports a file that stays.
 */
export async function writeOrganized(
  source: string,
  pageCount: number,
  stages: ApplyStage[],
  output: string,
  work: WorkFiles,
): Promise<ToolWriteResult> {
  const run = new OrganizeRun(source, pageCount, work);
  try {
    await run.applyAll(stages);
    return await commands.saveDocument(run.current, output, null);
  } catch (e) {
    if (e instanceof StageFailed) return { status: "error", error: e.error };
    throw e;
  }
}

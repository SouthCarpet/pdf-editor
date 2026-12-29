import { useEffect, useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { Input } from "@/components/ui/input";
import { ToolFile } from "@/components/files/ToolFiles";
import { useToolFile } from "@/components/files/useFileList";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { AlertNote, TextField } from "./options/fields";
import { RecoveryWarningModal } from "@/components/recovery/RecoveryWarningModal";
import { ToolRun } from "./ToolRun";
import { useToolJob } from "@/hooks/useToolJob";
import type { ToolAnswer } from "@/lib/jobs";
import { commands, type UnlockArgs } from "@/tauri/commands";
import type { CommandError } from "@/lib/workFiles";
import { saveErrorText } from "@/lib/saveError";
import { pickTarget } from "@/lib/pickTarget";

type Stage =
  | { kind: "idle" }
  | { kind: "detecting" }
  | { kind: "ready"; encrypted: boolean }
  | { kind: "prompt" }
  | { kind: "done"; outputs: string[] }
  | { kind: "error"; error: CommandError };

// password_invalid / password_required → re-prompt; other errors stick.
function isPasswordError({ key }: CommandError): boolean {
  return key === "password_required" || key === "password_invalid";
}

function stageFound(found: Awaited<ReturnType<typeof commands.detectPdfEncryption>>): Stage {
  return found.status === "ok"
    ? { kind: "ready", encrypted: found.data }
    : { kind: "error", error: found.error };
}

/** `before` is what the page knew about the file before the run. */
function stageAfter(answer: ToolAnswer, before: Stage): Stage {
  if (answer.status === "ok") return { kind: "done", outputs: answer.data.output_paths };
  if (answer.error.key === "cancelled") return before;
  return isPasswordError(answer.error) ? { kind: "prompt" } : { kind: "error", error: answer.error };
}

// The status line under the file: inspecting, not encrypted, error or saved.
function StageNote({ stage }: { stage: Stage }) {
  const { t } = useTranslation();
  switch (stage.kind) {
    case "detecting":
      return <p className="k-caption">{t("tools:unlock.inspecting")}</p>;
    case "ready":
      return stage.encrypted ? null : (
        <AlertNote kind="info">{t("tools:unlock.not_encrypted")}</AlertNote>
      );
    case "error":
      return (
        <AlertNote kind="error">{saveErrorText(stage.error)}</AlertNote>
      );
    case "done":
      return <AlertNote kind="success">{t("tools:unlock.saved_to", { path: stage.outputs[0] })}</AlertNote>;
    default:
      return null;
  }
}

/** A file that asks for a password got none, so its job failed. */
async function unlock(args: UnlockArgs): Promise<ToolAnswer> {
  const result = await commands.unlockPdfCmd(args);
  if (result.status === "error") return result;
  if (result.data.type === "ok") {
    return { status: "ok", data: { output_paths: result.data.output_paths } };
  }
  return { status: "error", error: { key: "password_required", data: null } };
}

export function UnlockTool() {
  const { t } = useTranslation();
  const chosen = useToolFile();
  return (
    <ToolPage title={t("tools.unlock")} description={t("tools:unlock.description")}>
      <ToolFile chosen={chosen} />
      {/* The key: a new file starts with no password and no old answer. */}
      <UnlockFile key={chosen.version} file={chosen.path} />
      <ProgressList tools={["unlock"]} />
    </ToolPage>
  );
}

/** What the app finds about the file, its password and its run. */
function UnlockFile({ file }: { file: string | null }) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [password, setPassword] = useState("");
  const [stage, setStage] = useState<Stage>({ kind: file === null ? "idle" : "detecting" });
  const [recoveryWarningOpen, setRecoveryWarningOpen] = useState(false);
  const job = useToolJob("unlock");

  useEffect(() => {
    if (file === null) return;
    let isWanted = true;
    void commands.detectPdfEncryption(file).then((found) => {
      if (isWanted) setStage(stageFound(found));
    });
    return () => {
      isWanted = false;
    };
  }, [file]);

  async function onRun() {
    if (!file) return;
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "unlocked.pdf",
    });
    if (!out) return;
    setStage({ kind: "idle" });
    const answer = await job.run(
      (job_id) => unlock({ input: file, output: out, password: password || null, job_id }),
      [file],
    );
    setStage(stageAfter(answer, stage));
  }

  const showPrompt = stage.kind === "prompt" || (stage.kind === "ready" && stage.encrypted);

  return (
    <>
      <StageNote stage={stage} />
      {showPrompt && (
        <TextField label={t("tools:unlock.password_label")}>
          <Input
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            placeholder={t("tools:unlock.password_label")}
          />
        </TextField>
      )}
      <ToolRun
        label={t("tools:unlock.run")}
        isReady={file !== null && stage.kind !== "detecting"}
        job={job}
        onRun={onRun}
      >
        {stage.kind === "prompt" && (
          <button
            type="button"
            className="k-btn k-btn-ghost k-btn-auto"
            onClick={() => setRecoveryWarningOpen(true)}
          >
            {t("tools:unlock.forgot_password")}
          </button>
        )}
      </ToolRun>
      <RecoveryWarningModal
        open={recoveryWarningOpen}
        onCancel={() => setRecoveryWarningOpen(false)}
        onConfirm={() => {
          setRecoveryWarningOpen(false);
          navigate({
            to: "/tools/unlock/recovery",
            search: file ? { input: file } : {},
          });
        }}
      />
    </>
  );
}

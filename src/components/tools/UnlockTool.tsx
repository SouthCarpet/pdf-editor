import { useRef, useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ToolFile } from "@/components/files/ToolFiles";
import { ProgressList } from "@/components/ProgressList";
import { ToolPage } from "@/components/ToolPage";
import { AlertNote, TextField } from "./options/fields";
import { RecoveryWarningModal } from "@/components/recovery/RecoveryWarningModal";
import { commands } from "@/bindings";
import type { CommandError } from "@/lib/workFiles";
import { saveErrorText } from "@/lib/saveError";
import { useJobsStore } from "@/stores/jobsStore";
import { pickTarget } from "@/lib/pickTarget";

type Stage =
  | { kind: "idle" }
  | { kind: "detecting" }
  | { kind: "ready"; encrypted: boolean }
  | { kind: "prompt" }
  | { kind: "running" }
  | { kind: "done"; outputs: string[] }
  | { kind: "error"; error: CommandError };

// password_invalid / password_required → re-prompt; other errors stick.
function isPasswordError({ key }: CommandError): boolean {
  return key === "password_required" || key === "password_invalid";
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

export function UnlockTool() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const [file, setFile] = useState<string | null>(null);
  const [password, setPassword] = useState("");
  const [stage, setStage] = useState<Stage>({ kind: "idle" });
  const [recoveryWarningOpen, setRecoveryWarningOpen] = useState(false);
  const { start, finish, fail } = useJobsStore();

  /** The file on the page now: an answer about another one comes too late. */
  const current = useRef<string | null>(null);

  async function changeFile(f: string | null) {
    current.current = f;
    setFile(f);
    setStage({ kind: "idle" });
    setPassword("");
    if (!f) return;
    setStage({ kind: "detecting" });
    const res = await commands.detectPdfEncryption(f);
    if (current.current !== f) return;
    setStage(res.status === "ok" ? { kind: "ready", encrypted: res.data } : { kind: "error", error: res.error });
  }

  async function onRun() {
    if (!file) return;
    const out = await pickTarget({
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: "unlocked.pdf",
    });
    if (!out) return;
    const id = crypto.randomUUID();
    start(id, "unlock", [file]);
    setStage({ kind: "running" });
    const res = await commands.unlockPdfCmd({
      input: file,
      output: out,
      password: password || null,
      job_id: id,
    });
    if (res.status === "ok") {
      if (res.data.type === "ok") {
        setStage({ kind: "done", outputs: res.data.output_paths });
        finish(id, res.data.output_paths);
      } else {
        setStage({ kind: "prompt" });
      }
      return;
    }
    fail(id, res.error);
    setStage(isPasswordError(res.error) ? { kind: "prompt" } : { kind: "error", error: res.error });
  }

  const showPrompt = stage.kind === "prompt" || (stage.kind === "ready" && stage.encrypted);

  return (
    <ToolPage title={t("tools.unlock")} description={t("tools:unlock.description")}>
      <ToolFile path={file} onChange={(path) => void changeFile(path)} />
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
      <div className="flex items-center gap-2">
        <Button
          disabled={!file || stage.kind === "running" || stage.kind === "detecting"}
          onClick={onRun}
        >
          {t("tools:unlock.run")}
        </Button>
        {stage.kind === "prompt" && (
          <button
            type="button"
            className="k-btn k-btn-ghost k-btn-auto"
            onClick={() => setRecoveryWarningOpen(true)}
          >
            {t("tools:unlock.forgot_password")}
          </button>
        )}
      </div>
      <ProgressList />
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
    </ToolPage>
  );
}

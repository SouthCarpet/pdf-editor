// Where Cargo puts the programs that a test starts.
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const CRATE = resolve(dirname(fileURLToPath(import.meta.url)), "../../src-tauri");

/** The path of a debug build, for example `examples/save_steps.exe`. Cargo
 * builds into `CARGO_TARGET_DIR` when that is set. */
export function debugBuild(
  program: string,
  targetDir: string | undefined = process.env.CARGO_TARGET_DIR,
): string {
  return resolve(targetDir || resolve(CRATE, "target"), "debug", program);
}

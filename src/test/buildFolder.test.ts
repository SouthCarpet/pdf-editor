// Oracle: The Cargo Book, "Environment Variables", `CARGO_TARGET_DIR`: the
// folder for all build output. Without it, `target` of the crate.
import { resolve } from "node:path";
import { afterEach, expect, it, vi } from "vitest";
import { debugBuild } from "./buildFolder";

afterEach(() => vi.unstubAllEnvs());

it("a build is in CARGO_TARGET_DIR when that is set", () => {
  vi.stubEnv("CARGO_TARGET_DIR", resolve("other-builds"));

  expect(debugBuild("examples/save_steps.exe")).toBe(
    resolve("other-builds/debug/examples/save_steps.exe"),
  );
});

it.each([undefined, ""])("a build is in the crate when the folder is %j", (value) => {
  vi.stubEnv("CARGO_TARGET_DIR", value);

  expect(debugBuild("pdf-editor.exe")).toBe(resolve("src-tauri/target/debug/pdf-editor.exe"));
});

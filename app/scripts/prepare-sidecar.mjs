// 把 cargo 构建的 myapigw CLI 拷成 Tauri sidecar。
// externalBin 要求 `binaries/<name>-<target-triple>` 的命名。
//
// 用法：node scripts/prepare-sidecar.mjs [--debug]
import { execSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const appDir = join(dirname(fileURLToPath(import.meta.url)), "..");
const debug = process.argv.includes("--debug");
const profile = debug ? "debug" : "release";

const triple = execSync("rustc -vV", { encoding: "utf8" }).match(/^host: (.+)$/m)[1];
const source = join(appDir, "..", "target", profile, "myapigw");

if (!existsSync(source)) {
  console.error(
    `找不到 ${source} —— 先跑 cargo build ${debug ? "" : "--release "}-p myapigw`,
  );
  process.exit(1);
}

const outDir = join(appDir, "src-tauri", "binaries");
mkdirSync(outDir, { recursive: true });
const target = join(outDir, `myapigw-${triple}`);
copyFileSync(source, target);
console.log(`sidecar → ${target}`);

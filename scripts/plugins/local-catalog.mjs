import { execFileSync } from "node:child_process"
import {
  existsSync,
  readFileSync,
  writeFileSync,
  cpSync,
  mkdirSync,
  mkdtempSync,
  lstatSync,
  renameSync,
} from "node:fs"
import { resolve, join } from "node:path"
import { injectFilesManifest } from "./lib/extension-files.mjs"
const market = resolve(process.argv[2] ?? "../../../组织/kindred-plugin-market/plugin-market")
const rows = JSON.parse(
  execFileSync(process.execPath, [join(market, "scripts/discover-repositories.mjs")], {
    encoding: "utf8",
  }),
)
if (!rows.length) throw new Error("No local plugins")
const staging = resolve("src-tauri/resources/extensions")
mkdirSync(staging, { recursive: true })
const unique = mkdtempSync(resolve("node_modules/.bench-plugins-"))
for (const { id, base } of rows) {
  const dest = join(unique, id)
  const files = join(base, "assets")
  if (!existsSync(join(files, "index.html"))) throw new Error("Build first: " + id)
  cpSync(files, dest, {
    recursive: true,
    filter: (src) => {
      if (lstatSync(src).isSymbolicLink()) throw new Error("Symlink in " + id)
      return true
    },
  })
  const m = JSON.parse(readFileSync(join(base, "manifest.json")))
  if (m.id !== id || m.distribution !== "bundled") throw new Error("Unexpected manifest")
  writeFileSync(join(dest, "manifest.json"), JSON.stringify(m, null, 2))
  injectFilesManifest(dest)
}
for (const { id } of rows) {
  const target = join(staging, id)
  if (existsSync(target)) {
    const manifest = JSON.parse(readFileSync(join(target, "manifest.json")))
    if (manifest.id !== id || manifest.distribution !== "bundled")
      throw new Error("Unexpected target")
    renameSync(target, join(unique, "previous-" + id))
  }
  try {
    renameSync(join(unique, id), target)
  } catch (error) {
    const previous = join(unique, "previous-" + id)
    if (existsSync(previous)) renameSync(previous, target)
    throw error
  }
}
const catalog = rows.filter((row) => row.capability !== "none").map(({ base, ...row }) => row)
writeFileSync("mobile/assets/catalog.json", JSON.stringify(catalog, null, 2) + "\n")
console.log("Local plugins:", rows.map((row) => row.id).join(", "))

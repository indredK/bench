import fs from "node:fs"
import path from "node:path"
import { pathToFileURL } from "node:url"

function parseArgs(argv) {
  const args = {}
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i]
    if (!token.startsWith("--")) continue
    args[token.slice(2)] = argv[i + 1]
    i += 1
  }
  return args
}

const requiredPlatforms = ["darwin-aarch64", "darwin-x86_64", "windows-x86_64"]

// D-021: Windows release builds are temporarily disabled in CI; when
// `BENCH_RELEASE_WINDOWS_DISABLED` is set, no windows-x86_64 manifest is
// produced and it is dropped from the required platforms. Default (unset)
// still requires it so re-enabling Windows CI restores fail-closed strictness.
export function windowsRequirementsEnabled(env = process.env) {
  const flag = env.BENCH_RELEASE_WINDOWS_DISABLED
  return flag !== "true" && flag !== "1"
}

export function macosX64RequirementsEnabled(env = process.env) {
  const flag = env.BENCH_RELEASE_MACOS_X64_DISABLED
  return flag !== "true" && flag !== "1"
}

/**
 * 聚合目标 updater manifest 为 latest.json (A3-5: 抽为可测函数, CLI 入口
 * 仅在直接执行时运行)。
 *
 * @param {object} params
 * @param {string} params.assetsDir
 * @param {string} params.tag
 * @param {string} params.repo
 * @param {{ body?: string, publishedAt?: string }} params.releaseMetadata
 * @param {boolean} [params.requireWindows=true] D-021: Windows CI 暂停时传 false。
 * @param {boolean} [params.requireMacosX64=true] 仅发 Apple Silicon 包时传 false。
 * @returns {{ version: string, notes: string, pub_date: string, platforms: Record<string, { signature: string, url: string }> }}
 */
export function generateUpdaterJson({
  assetsDir,
  tag,
  repo,
  releaseMetadata,
  requireWindows = true,
  requireMacosX64 = true,
}) {
  if (!assetsDir || !tag || !repo || !releaseMetadata) {
    throw new Error("Usage: generateUpdaterJson({ assetsDir, tag, repo, releaseMetadata })")
  }

  const manifestFiles = fs
    .readdirSync(assetsDir)
    .filter((name) => name.startsWith("updater-manifest-") && name.endsWith(".json"))

  if (manifestFiles.length === 0) {
    throw new Error(`No updater manifest files were found in ${assetsDir}`)
  }

  const platforms = {}
  const usedFiles = new Map()

  for (const manifestFile of manifestFiles) {
    const manifestPath = path.join(assetsDir, manifestFile)
    const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"))
    const assetPath = path.join(assetsDir, manifest.file)
    const signaturePath = path.join(assetsDir, manifest.signature)

    if (!fs.existsSync(assetPath)) {
      throw new Error(`Updater asset not found: ${assetPath}`)
    }
    if (!fs.existsSync(signaturePath)) {
      throw new Error(`Updater signature not found: ${signaturePath}`)
    }
    if (platforms[manifest.platform]) {
      throw new Error(`Duplicate updater platform in ${manifestFile}: ${manifest.platform}`)
    }
    if (usedFiles.has(manifest.file)) {
      throw new Error(
        `Updater asset ${manifest.file} is referenced by both ${usedFiles.get(manifest.file)} and ${manifest.platform}`,
      )
    }
    usedFiles.set(manifest.file, manifest.platform)

    platforms[manifest.platform] = {
      signature: fs.readFileSync(signaturePath, "utf8").trim(),
      url: `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(manifest.file)}`,
    }
  }

  const required = requiredPlatforms.filter((platform) => {
    if (!requireWindows && platform === "windows-x86_64") return false
    if (!requireMacosX64 && platform === "darwin-x86_64") return false
    return true
  })
  const missingPlatforms = required.filter((platform) => !platforms[platform])
  if (missingPlatforms.length > 0) {
    throw new Error(
      `latest.json is missing required updater platforms: ${missingPlatforms.join(", ")}`,
    )
  }

  const latest = {
    version: tag.replace(/^v/, ""),
    notes: releaseMetadata.body || "",
    pub_date: releaseMetadata.publishedAt || new Date().toISOString(),
    platforms,
  }

  const outputPath = path.join(assetsDir, "latest.json")
  fs.writeFileSync(outputPath, `${JSON.stringify(latest, null, 2)}\n`)
  return latest
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = parseArgs(process.argv.slice(2))
  const assetsDir = args["assets-dir"]
  const tag = args.tag
  const repo = args.repo
  const releaseMetadataFile = args["release-metadata"]

  if (!assetsDir || !tag || !repo || !releaseMetadataFile) {
    throw new Error(
      "Usage: node scripts/release/generate-updater-json.mjs --assets-dir <dir> --tag <tag> --repo <owner/repo> --release-metadata <file>",
    )
  }

  const releaseMetadata = JSON.parse(fs.readFileSync(releaseMetadataFile, "utf8"))
  generateUpdaterJson({
    assetsDir,
    tag,
    repo,
    releaseMetadata,
    requireWindows: windowsRequirementsEnabled(),
    requireMacosX64: macosX64RequirementsEnabled(),
  })
  console.log(`generated ${path.join(assetsDir, "latest.json")}`)
}

#!/usr/bin/env node
/**
 * 零编译 Ed25519 minisign 签名校验脚本（替代 CI publish 中的 `cargo run --bin verify_updater_manifest`）。
 * 依赖 Node.js 原生 `node:crypto`，秒级校验 latest.json 中全部平台资产与 minisign 签名。
 */
import crypto from "node:crypto"
import fs from "node:fs"
import path from "node:path"
import { pathToFileURL } from "node:url"

function parseArgs(argv) {
  const args = {}
  for (let i = 0; i < argv.length; i += 1) {
    if (argv[i].startsWith("--")) {
      args[argv[i].slice(2)] = argv[i + 1]
      i += 1
    }
  }
  return args
}

export function decodeMinisignPubkey(pubkeyB64) {
  const text = Buffer.from(pubkeyB64.trim(), "base64").toString("utf8")
  const lines = text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean)
  const keyLine = lines.find((line) => !line.startsWith("untrusted comment:"))
  if (!keyLine) throw new Error("Invalid minisign pubkey: missing key line")
  const raw = Buffer.from(keyLine, "base64")
  if (raw.length !== 42 || raw.subarray(0, 2).toString("ascii") !== "Ed") {
    throw new Error(`Invalid minisign pubkey binary format (len=${raw.length})`)
  }
  const keyId = raw.subarray(2, 10)
  const pubKeyBytes = raw.subarray(10, 42)
  // Ed25519 SubjectPublicKeyInfo DER prefix (12 bytes) + 32-byte raw public key
  const derPrefix = Buffer.from("302a300506032b6570032100", "hex")
  const keyObject = crypto.createPublicKey({
    key: Buffer.concat([derPrefix, pubKeyBytes]),
    format: "der",
    type: "spki",
  })
  return { keyId, keyObject }
}

export function verifyMinisignFile(assetPath, sigB64, { keyId, keyObject }) {
  const sigText = Buffer.from(sigB64.trim(), "base64").toString("utf8")
  const rawLines = sigText.split(/\r?\n/).filter((line) => line.length > 0)
  const sigLine = rawLines[1]?.trim()
  const trustedCommentLine = rawLines[2]
  const globalSigLine = rawLines[3]?.trim()
  const TRUSTED_PREFIX = "trusted comment: "
  if (!sigLine || !trustedCommentLine?.startsWith(TRUSTED_PREFIX) || !globalSigLine) {
    throw new Error(`Malformed minisign signature for ${path.basename(assetPath)}`)
  }
  const sigRaw = Buffer.from(sigLine, "base64")
  if (sigRaw.length !== 74) {
    throw new Error(`Unexpected minisign signature length: ${sigRaw.length}`)
  }
  const alg = sigRaw.subarray(0, 2).toString("ascii")
  const sigKeyId = sigRaw.subarray(2, 10)
  const signature = sigRaw.subarray(10, 74)
  if (!sigKeyId.equals(keyId)) {
    throw new Error(`Minisign key ID mismatch for ${path.basename(assetPath)}`)
  }

  const fileBytes = fs.readFileSync(assetPath)
  let payloadToVerify
  if (alg === "ED") {
    // Prehashed minisign (BLAKE2b-512)
    payloadToVerify = crypto.createHash("blake2b512").update(fileBytes).digest()
  } else if (alg === "Ed") {
    // Legacy non-prehashed Ed25519
    payloadToVerify = fileBytes
  } else {
    throw new Error(`Unsupported minisign algorithm: ${alg}`)
  }

  const okFile = crypto.verify(null, payloadToVerify, keyObject, signature)
  if (!okFile) {
    throw new Error(`Signature verification FAILED for ${path.basename(assetPath)}`)
  }

  // Verify global signature over (signature || trusted_comment)
  const trustedComment = Buffer.from(trustedCommentLine.slice(TRUSTED_PREFIX.length), "utf8")
  const globalSig = Buffer.from(globalSigLine, "base64")
  const okGlobal = crypto.verify(
    null,
    Buffer.concat([signature, trustedComment]),
    keyObject,
    globalSig,
  )
  if (!okGlobal) {
    throw new Error(`Trusted comment global signature FAILED for ${path.basename(assetPath)}`)
  }
}

export function verifyUpdaterSignatures({ latestJsonPath, assetsDir, pubkey }) {
  const parsedPubkey = decodeMinisignPubkey(pubkey)
  const latest = JSON.parse(fs.readFileSync(latestJsonPath, "utf8"))
  const entries = Object.entries(latest.platforms || {})
  if (entries.length === 0) {
    throw new Error("latest.json contains no platforms")
  }

  const verified = []
  for (const [platform, info] of entries) {
    const filename = decodeURIComponent(info.url.split("/").pop() || "")
    const assetPath = path.join(assetsDir, filename)
    if (!fs.existsSync(assetPath)) {
      throw new Error(`Asset for ${platform} not found: ${assetPath}`)
    }
    verifyMinisignFile(assetPath, info.signature, parsedPubkey)
    verified.push({ platform, filename })
  }
  return { version: latest.version, verified }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = parseArgs(process.argv.slice(2))
  const latestJsonPath = args["latest-json"]
  const assetsDir = args["assets-dir"]
  const pubkey = args["pubkey"]
  if (!latestJsonPath || !assetsDir || !pubkey) {
    console.error(
      "Usage: node scripts/release/verify-updater-signatures.mjs --latest-json <path> --assets-dir <dir> --pubkey <b64>",
    )
    process.exit(1)
  }

  const { version, verified } = verifyUpdaterSignatures({ latestJsonPath, assetsDir, pubkey })
  for (const item of verified) {
    console.log(`verified updater signature for ${item.platform}: ${item.filename}`)
  }
  console.log(`verified updater manifest for version ${version}`)
}

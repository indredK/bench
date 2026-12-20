import crypto from "node:crypto"
import fs from "node:fs"
import os from "node:os"
import path from "node:path"
import { afterEach, describe, expect, it } from "vitest"
import { verifyUpdaterSignatures } from "../verify-updater-signatures.mjs"

const tempDirs: string[] = []

function makeMinisignFixture(alg: "ED" | "Ed" = "ED") {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "bench-minisign-"))
  tempDirs.push(dir)

  const { publicKey, privateKey } = crypto.generateKeyPairSync("ed25519")
  const spki = publicKey.export({ type: "spki", format: "der" })
  const rawPub = spki.subarray(spki.length - 32)
  const keyId = crypto.randomBytes(8)

  const pubBinary = Buffer.concat([Buffer.from("RW", "ascii"), keyId, rawPub])
  const pubText = `untrusted comment: test pubkey\n${pubBinary.toString("base64")}\n`
  const pubkeyB64 = Buffer.from(pubText, "utf8").toString("base64")

  const assetName = "darwin-aarch64-Bench.app.tar.gz"
  const assetBytes = Buffer.from("bench-updater-bundle-fixture-payload", "utf8")
  fs.writeFileSync(path.join(dir, assetName), assetBytes)

  const payload =
    alg === "ED" ? crypto.createHash("blake2b512").update(assetBytes).digest() : assetBytes
  const sigBytes = crypto.sign(null, payload, privateKey)
  const sigBinary = Buffer.concat([Buffer.from(alg, "ascii"), keyId, sigBytes])
  const trustedComment = "timestamp:1700000000\tfile:darwin-aarch64-Bench.app.tar.gz"
  const globalSig = crypto.sign(
    null,
    Buffer.concat([sigBytes, Buffer.from(trustedComment, "utf8")]),
    privateKey,
  )
  const sigText = [
    "untrusted comment: signature from tauri secret key",
    sigBinary.toString("base64"),
    `trusted comment: ${trustedComment}`,
    globalSig.toString("base64"),
  ].join("\n")
  const sigB64 = Buffer.from(sigText, "utf8").toString("base64")

  const latestJsonPath = path.join(dir, "latest.json")
  fs.writeFileSync(
    latestJsonPath,
    JSON.stringify({
      version: "1.44.1",
      platforms: {
        "darwin-aarch64": {
          signature: sigB64,
          url: `https://github.com/indredK/bench/releases/download/v1.44.1/${assetName}`,
        },
      },
    }),
  )

  return { dir, latestJsonPath, pubkeyB64, assetName }
}

afterEach(() => {
  for (const dir of tempDirs.splice(0)) fs.rmSync(dir, { recursive: true, force: true })
})

describe("verifyUpdaterSignatures", () => {
  it("verifies prehashed (ED) minisign signatures", () => {
    const { dir, latestJsonPath, pubkeyB64 } = makeMinisignFixture("ED")
    const result = verifyUpdaterSignatures({ latestJsonPath, assetsDir: dir, pubkey: pubkeyB64 })
    expect(result.version).toBe("1.44.1")
    expect(result.verified).toHaveLength(1)
  })

  it("verifies legacy (Ed) minisign signatures", () => {
    const { dir, latestJsonPath, pubkeyB64 } = makeMinisignFixture("Ed")
    const result = verifyUpdaterSignatures({ latestJsonPath, assetsDir: dir, pubkey: pubkeyB64 })
    expect(result.verified[0]?.platform).toBe("darwin-aarch64")
  })

  it("fails closed when the asset payload is tampered", () => {
    const { dir, latestJsonPath, pubkeyB64, assetName } = makeMinisignFixture("ED")
    fs.writeFileSync(path.join(dir, assetName), "tampered-payload")
    expect(() =>
      verifyUpdaterSignatures({ latestJsonPath, assetsDir: dir, pubkey: pubkeyB64 }),
    ).toThrow(/Signature verification FAILED/)
  })
})

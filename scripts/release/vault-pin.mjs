// Only export a salted verifier. Never pass the PIN to the build or its subprocesses.
import { createHash, randomBytes } from "node:crypto"
import { appendFileSync } from "node:fs"

const pin = process.env.BENCH_VAULT_PIN
if (!pin || !/^[0-9]{4,32}$/.test(pin)) {
  throw new Error("Set BENCH_VAULT_PIN to 4–32 digits in Actions secrets")
}
const salt = randomBytes(16)
const digest = createHash("sha256")
  .update(salt)
  .update(":bench-ext-vault-v1:")
  .update(pin)
  .digest("hex")
appendFileSync(process.env.GITHUB_ENV, `BENCH_PIN_VERIFIER=${salt.toString("base64")}:${digest}\n`)

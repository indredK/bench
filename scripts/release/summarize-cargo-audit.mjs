/**
 * 把 cargo audit --json 的输出整理成人可读的 summary（SEC01）。
 *
 * 背景：cargo audit 将 unsound/unmaintained 归入 warning，退出码仍为 0 ——
 * "绿色"会被误读成"零告警"。安全 workflow 调用本脚本把 informational
 * warnings 显式写进 GITHUB_STEP_SUMMARY；已知且已书面接受的风险
 * （docs/security/rust-advisories.md）标注为已登记，未记录的新告警
 * 提示需要立项评估。
 *
 * 用法: node summarize-cargo-audit.mjs <audit.json>
 * 输出: Markdown（追加到 $GITHUB_STEP_SUMMARY）
 */
import { readFileSync } from "node:fs"

// Keep new advisories and version changes visible for review. Recording an
// unmaintained dependency never suppresses a vulnerability or an unsound warning.
const TRACKED = new Set([
  "RUSTSEC-2026-0543 chrono 0.4.46",
  "RUSTSEC-2024-0436 paste 1.0.15",
  "RUSTSEC-2026-0371 zbus_names 4.3.5",
  "RUSTSEC-2026-0370 zvariant 5.15.1",
  "RUSTSEC-2026-0372 zvariant_derive 5.15.1",
])

const file = process.argv[2]
if (!file) {
  console.error("usage: summarize-cargo-audit.mjs <audit.json>")
  process.exit(1)
}

let audit
try {
  audit = JSON.parse(readFileSync(file, "utf8"))
} catch (error) {
  console.log("### cargo audit summary")
  console.log()
  console.log(`⚠️ 无法解析 audit 输出：${error.message}`)
  process.exit(0)
}

const lines = ["### cargo audit summary", ""]
const vulns = audit?.vulnerabilities?.list ?? []
lines.push(`- vulnerabilities: **${vulns.length}**`)
for (const v of vulns) {
  lines.push(
    `  - ${v.package?.name} ${v.package?.version} — ${v.advisory?.id} (${v.advisory?.title ?? ""})`,
  )
}

const warnings = audit?.warnings ?? {}
const byKind = (kind) => warnings[kind] ?? []
const informational = [...byKind("informational"), ...byKind("unsound"), ...byKind("unmaintained")]
lines.push(
  `- informational warnings: **${informational.length}**（unsound / unmaintained 不影响退出码，但必须显式可见）`,
)

const recorded = []
const unrecorded = []
for (const w of informational) {
  const id = w?.advisory?.id ?? "unknown"
  const pkg = `${w?.package?.name ?? "?"} ${w?.package?.version ?? "?"}`
  const entry = `| ${id} | ${pkg} | ${w?.advisory?.title ?? ""} |`
  const kind = w?.kind ?? ""
  if (kind === "unmaintained" && TRACKED.has(`${id} ${pkg}`)) recorded.push(entry)
  else unrecorded.push(entry)
}

if (informational.length > 0) {
  lines.push("")
  lines.push("| advisory | package | title |")
  lines.push("| --- | --- | --- |")
  for (const entry of recorded) lines.push(`| ${entry.slice(2, -2)} 已登记 |`)
  for (const entry of unrecorded) lines.push(`| ${entry.slice(2, -2)} ⚠️ 未登记 |`)
  lines.push("")
  lines.push(
    "已登记条目的期限与条件见 `docs/security/rust-advisories.md`；未登记告警需要新开风险评估。",
  )
}

console.log(lines.join("\n"))

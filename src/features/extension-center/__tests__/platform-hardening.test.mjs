import { describe, expect, it } from "vitest"
import { buildCmdShellArgs, formatCmdShellArg } from "../../../../scripts/lib/platform.mjs"

describe("scripts/lib/platform.mjs cmd.exe argument hardening", () => {
  it("quotes whitespace in both cmd and args", () => {
    expect(buildCmdShellArgs("my dir/pnpm.cmd", ["build", "my plugin/vite.config.ts"])).toEqual([
      "/d",
      "/s",
      "/c",
      '"my dir/pnpm.cmd" build "my plugin/vite.config.ts"',
    ])
  })

  it.each([
    "foo&calc.exe",
    "foo|bar",
    "foo>out.txt",
    "foo<in.txt",
    "foo^bar",
    "%PATH%",
    "!VAR!",
    'arg"break',
    "line1\nline2",
    "line1\rline2",
    "null\0byte",
  ])("rejects shell injection metacharacters and control chars: %j", (unsafeArg) => {
    expect(() => formatCmdShellArg(unsafeArg)).toThrow(RangeError)
    expect(() => buildCmdShellArgs("pnpm.cmd", [unsafeArg])).toThrow(RangeError)
    expect(() => buildCmdShellArgs(unsafeArg, ["--version"])).toThrow(RangeError)
  })
})

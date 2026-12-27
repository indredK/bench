import { describe, expect, it } from "vitest"
import { classifyAclCommand, formatBytes, groupAclCommands } from "../acl-groups"

describe("acl-groups", () => {
  it("classifies commands into capability groups deterministically", () => {
    expect(classifyAclCommand("ext_data_dir")).toBe("hostData")
    expect(classifyAclCommand("ext_service_start")).toBe("sidecarPipe")
    expect(classifyAclCommand("photo_triage_scan")).toBe("photoTriage")
    expect(classifyAclCommand("scan_storage_overview")).toBe("cleanSpace")
    expect(classifyAclCommand("douyin_assets_list_items")).toBe("douyinAssets")
    expect(classifyAclCommand("list_terminology_data")).toBe("terminology")
    expect(classifyAclCommand("list_pricing_standards")).toBe("pricing")
    expect(classifyAclCommand("custom_unknown_cmd")).toBe("other")
  })

  it("groups commands and tracks added commands per group", () => {
    const groups = groupAclCommands(
      ["photo_triage_scan", "ext_data_dir", "photo_triage_trash", "ext_pipe_send"],
      ["ext_pipe_send"],
    )
    expect(groups.map((g) => g.key)).toEqual(["hostData", "sidecarPipe", "photoTriage"])
    expect(groups[1].addedCommands).toEqual(["ext_pipe_send"])
    expect(groups[2].commands).toEqual(["photo_triage_scan", "photo_triage_trash"])
  })

  it("formats bytes cleanly across units", () => {
    expect(formatBytes(512, "en")).toBe("512 B")
    expect(formatBytes(2048, "en")).toBe("2 KiB")
    expect(formatBytes(1048576 * 2.5, "en")).toBe("2.5 MiB")
  })
})

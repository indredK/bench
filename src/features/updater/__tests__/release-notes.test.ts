import { describe, expect, it } from "vitest"
import { selectReleaseNotes } from "@/features/updater/services/release-notes"

describe("localized release notes", () => {
  it("keeps common content and selects only the requested region's language", () => {
    const body =
      "# v2\r\n## 中文\r\n### 新功能\r\n- 甲\r\n## English\r\n- A\r\n## Links\r\n[Docs](https://example.org)"
    expect(selectReleaseNotes(body, "zh-TW")).toEqual({
      text: "# v2\n### 新功能\n- 甲\n## Links\n[Docs](https://example.org)",
      fallback: null,
      truncated: false,
    })
    expect(selectReleaseNotes(body, "en-US").text).toBe(
      "# v2\n- A\n## Links\n[Docs](https://example.org)",
    )
  })
  it("falls back only when a marked translation is missing or empty", () => {
    expect(selectReleaseNotes("## zh-CN\n\n## English\n- Hello", "zh").fallback).toBe("en")
    expect(selectReleaseNotes("## 中文\n- 甲", "en").fallback).toBe("zh")
    expect(selectReleaseNotes("## Features\n* Keep this", "zh").text).toBe(
      "## Features\n* Keep this",
    )
    expect(selectReleaseNotes(null, "zh").text).toBe("")
  })
  it("ignores fenced headings and caps the selected language, not just the first one", () => {
    const body = "## zh\n" + "甲".repeat(21000) + "\n## en\n~~~\n## 中文\n~~~\n- Hello"
    expect(selectReleaseNotes(body, "en").text).toBe("~~~\n## 中文\n~~~\n- Hello")
    expect(selectReleaseNotes(body, "zh").text.length).toBe(20000)
    expect(selectReleaseNotes(body, "zh").truncated).toBe(true)
  })
})

import { fireEvent, render, screen, waitFor } from "@testing-library/react"
import { beforeEach, describe, expect, it, vi } from "vitest"

import {
  getExtensionDiagnostics,
  listRunningExtensionServices,
  stopHostExtensionService,
} from "@/lib/tauri/commands/extension-center"
import { parseDiagnosticLine } from "../../hooks/useDiagnosticsController"
import { DiagnosticsPanel } from "../DiagnosticsPanel"

vi.mock("@/lib/tauri/commands/extension-center", () => ({
  getExtensionDiagnostics: vi.fn(),
  listRunningExtensionServices: vi.fn(),
  stopHostExtensionService: vi.fn(),
}))
vi.mock("sonner", () => ({ toast: { success: vi.fn(), error: vi.fn() } }))
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}))

describe("parseDiagnosticLine", () => {
  it("classifies security events and falls back gracefully on plain text", () => {
    const sec = parseDiagnosticLine(
      JSON.stringify({
        ts: "2026-12-26T01:00:00Z",
        event: "verify_fail",
        id: "demo",
        version: "1.0.0",
        reason: "bad signature",
      }),
    )
    expect(sec.severity).toBe("security")
    expect(sec.pluginId).toBe("demo")
    expect(sec.event).toBe("verify_fail")

    const plain = parseDiagnosticLine("not valid json")
    expect(plain.event).toBeNull()
    expect(plain.severity).toBe("info")
  })
})

describe("DiagnosticsPanel", () => {
  beforeEach(() => {
    vi.clearAllMocks()
  })

  it("filters structured JSONL logs and confirms before stopping a sidecar", async () => {
    vi.mocked(getExtensionDiagnostics).mockResolvedValue({
      audit: [
        JSON.stringify({
          ts: "2026-12-26T01:00:00Z",
          event: "install",
          id: "alpha",
          version: "1.0.0",
        }),
        JSON.stringify({
          ts: "2026-12-26T01:01:00Z",
          event: "acl_deny",
          id: "beta",
          reason: "command blocked",
        }),
      ],
      runtime: [],
    })
    vi.mocked(listRunningExtensionServices).mockResolvedValue([
      {
        extensionId: "alpha",
        pid: 4242,
        port: 18080,
        memoryKb: 20480,
        cpuPercent: 1.5,
        uptimeSecs: 120,
        baseUrl: "http://127.0.0.1:18080",
      },
    ])
    vi.mocked(stopHostExtensionService).mockResolvedValue(undefined)

    render(<DiagnosticsPanel />)

    expect(await screen.findByText("acl_deny")).toBeTruthy()
    expect(screen.getByText("install")).toBeTruthy()

    // Filter to security events only.
    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.diagnostics.filterAll" }))
    expect(screen.queryByText("install")).toBeNull()
    expect(screen.getByText("acl_deny")).toBeTruthy()

    // Stopping a sidecar requires destructive confirmation.
    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.diagnostics.sidecarStop" }))
    expect(stopHostExtensionService).not.toHaveBeenCalled()
    expect(screen.getByText("extensionCenter.diagnostics.sidecarStopConfirmTitle")).toBeTruthy()

    const stopButtons = screen.getAllByRole("button", {
      name: "extensionCenter.diagnostics.sidecarStop",
    })
    fireEvent.click(stopButtons[stopButtons.length - 1])
    await waitFor(() => expect(stopHostExtensionService).toHaveBeenCalledWith("alpha"))
  })
})

import { deferred } from "@/test-support/deferred"
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react"
import { beforeEach, describe, expect, it, vi } from "vitest"
import { AdvancedSection } from "@/features/system-settings/components/sections/AdvancedSection"
import { systemSettingsUseCases as api } from "@/features/system-settings/services/system-settings.use-cases"
import type { LaunchService } from "@/lib/tauri/types/system-settings"

vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }))
vi.mock("@/features/system-settings/components/sections/AppAuthorizeSection", () => ({
  AppAuthorizeSection: () => null,
}))
vi.mock("@/features/system-settings/services/system-settings.use-cases", () => ({
  systemSettingsUseCases: {
    isAvailable: () => true,
    getLaunchAgents: vi.fn(),
    getLaunchDaemons: vi.fn(),
  },
}))
const services = Array.from({ length: 22 }, (_, index) => ({
  name: "agent-" + index,
  path: "/Library/item-" + index + ".plist",
  enabled: null,
}))
describe("Advanced settings", () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(api.getLaunchAgents).mockResolvedValue(services)
    vi.mocked(api.getLaunchDaemons).mockResolvedValue([
      { name: "daemon", path: "/daemon.plist", enabled: null },
    ])
  })
  it("paginates, filters paths across pages and isolates the two directories", async () => {
    render(<AdvancedSection initialGroup="agents" />)
    expect(await screen.findByText("agent-0")).toBeInTheDocument()
    expect(api.getLaunchDaemons).not.toHaveBeenCalled()
    expect(screen.getAllByRole("listitem")).toHaveLength(8)
    fireEvent.click(screen.getByRole("button", { name: "systemSettings.advanced.next" }))
    expect(screen.getByText("agent-8")).toBeInTheDocument()
    fireEvent.change(screen.getByRole("searchbox"), { target: { value: "ITEM-21.plist" } })
    expect(screen.getByText("agent-21")).toBeInTheDocument()
    fireEvent.mouseDown(screen.getByRole("tab", { name: "systemSettings.login.launchDaemons" }), {
      button: 0,
    })
    expect(await screen.findByText("daemon")).toBeInTheDocument()
    expect(screen.getByRole("searchbox")).toHaveValue("")
  })
  it("ignores a late response for the other view and retries only the failed group", async () => {
    const pending = deferred<LaunchService[]>()
    vi.mocked(api.getLaunchAgents).mockReturnValue(pending.promise)
    vi.mocked(api.getLaunchDaemons).mockRejectedValueOnce({ code: "IO_ERROR", message: "Offline" })
    render(<AdvancedSection initialGroup="agents" />)
    fireEvent.mouseDown(screen.getByRole("tab", { name: "systemSettings.login.launchDaemons" }), {
      button: 0,
    })
    fireEvent.click(await screen.findByRole("button", { name: "common.retry" }))
    await waitFor(() => expect(screen.getByText("daemon")).toBeInTheDocument())
    await act(async () => pending.resolve(services))
    expect(screen.queryByText("agent-0")).not.toBeInTheDocument()
    expect(api.getLaunchAgents).toHaveBeenCalledTimes(1)
    expect(api.getLaunchDaemons).toHaveBeenCalledTimes(2)
  })
})

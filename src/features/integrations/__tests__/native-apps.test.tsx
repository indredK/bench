import { deferred } from "@/test-support/deferred"
import { act, renderHook, waitFor } from "@testing-library/react"
import { beforeEach, describe, expect, it, vi } from "vitest"
import { useNativeAppsController } from "@/features/integrations/hooks/useNativeAppsController"
import {
  checkNativeAppVersions,
  listNativeMarketApps,
  openNativeMarketApp,
} from "@/lib/tauri/commands/extension-center"
import type { NativeAppMarketItem } from "@/lib/tauri/types/extension-center"

vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }))
vi.mock("@/lib/tauri/commands/extension-center", () => ({
  listNativeMarketApps: vi.fn(),
  checkNativeAppVersions: vi.fn(),
  installNativeMarketApp: vi.fn(),
  openNativeMarketApp: vi.fn(),
  uninstallNativeMarketApp: vi.fn(),
}))

const local: NativeAppMarketItem = {
  id: "local-toolbox",
  supported: true,
  installed: true,
  conflict: false,
  installedVersion: "1.9.0",
  availableVersion: null,
  updateAvailable: null,
}

describe("native app catalog", () => {
  beforeEach(() => {
    vi.resetAllMocks()
    vi.mocked(listNativeMarketApps).mockResolvedValue([local])
  })
  it("only checks CI explicitly, blocks a double request and serializes actions", async () => {
    const { result } = renderHook(useNativeAppsController)
    await waitFor(() => expect(result.current.apps).toEqual([local]))
    expect(checkNativeAppVersions).not.toHaveBeenCalled()
    const pending = deferred<NativeAppMarketItem[]>()
    vi.mocked(checkNativeAppVersions).mockReturnValue(pending.promise)
    await act(async () => {
      const check = result.current.checkVersions()
      await result.current.checkVersions()
      await result.current.refresh()
      await result.current.runAction(local.id, "open")
      pending.resolve([{ ...local, availableVersion: "1.10.0", updateAvailable: true }])
      await check
    })
    expect(listNativeMarketApps).toHaveBeenCalledTimes(1)
    expect(checkNativeAppVersions).toHaveBeenCalledTimes(1)
    expect(openNativeMarketApp).not.toHaveBeenCalled()
    expect(result.current.apps[0].updateAvailable).toBe(true)
    expect(result.current.checked).toBe(true)
  })

  it("keeps local apps on a failed check without implying they are up to date", async () => {
    const { result } = renderHook(useNativeAppsController)
    await waitFor(() => expect(result.current.loading).toBe(false))
    vi.mocked(checkNativeAppVersions).mockRejectedValue({ code: "IO_ERROR", message: "Offline" })
    await act(async () => result.current.checkVersions())
    expect(result.current.apps).toEqual([local])
    expect(result.current.checked).toBe(false)
    expect(result.current.error).toMatchObject({ code: "IO_ERROR", remote: true })
  })
})

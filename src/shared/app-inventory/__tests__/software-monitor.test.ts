import { renderHook, act } from "@testing-library/react"
import { beforeEach, afterEach, expect, it, vi } from "vitest"
import { useSoftwareMonitor, useSoftwareMonitorSettings } from "../useSoftwareMonitor"
const mocks = vi.hoisted(() => ({
  check: vi.fn(),
  send: vi.fn(),
  refresh: vi.fn(),
  t: (key: string) => key,
}))
vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: mocks.t }) }))
vi.mock("@/platform/capabilities", () => ({ canUseDesktopFeatures: () => true }))
vi.mock("@/platform/config", () => ({ platformName: "macos" }))
vi.mock("../inventory.use-cases", () => ({ appInventoryUseCases: { refresh: mocks.refresh } }))
vi.mock("@/lib/tauri/commands/app-manager", () => ({ checkAllAppUpdates: mocks.check }))
vi.mock("@tauri-apps/plugin-notification", () => ({
  isPermissionGranted: async () => true,
  sendNotification: mocks.send,
}))
const report = {
  complete: true,
  inventoryRevision: 3,
  updates: [{ appId: "demo", appName: "Demo", currentVersion: "1", latestVersion: "2" }],
}
beforeEach(() => {
  vi.useFakeTimers()
  useSoftwareMonitorSettings.setState({ enabled: true, next: 0, seen: {} })
  mocks.refresh.mockResolvedValue({ revision: 3, apps: [{}] })
  mocks.check.mockResolvedValue(report)
})
afterEach(() => {
  vi.useRealTimers()
  vi.clearAllMocks()
})
const tick = async (ms: number) =>
  act(async () => {
    await vi.advanceTimersByTimeAsync(ms)
  })
it("notifies once per version across remounts and stops when disabled", async () => {
  const first = renderHook(useSoftwareMonitor)
  await tick(30000)
  expect(mocks.send).toHaveBeenCalledOnce()
  first.unmount()
  const next = renderHook(useSoftwareMonitor)
  await tick(21600000)
  expect(mocks.check).toHaveBeenCalledTimes(2)
  expect(mocks.send).toHaveBeenCalledOnce()
  mocks.check.mockResolvedValue({
    ...report,
    updates: [{ ...report.updates[0], latestVersion: "3" }],
  })
  await tick(21600000)
  expect(mocks.send).toHaveBeenCalledTimes(2)
  act(() => useSoftwareMonitorSettings.getState().toggle(false))
  await tick(21600000)
  expect(mocks.check).toHaveBeenCalledTimes(3)
  next.unmount()
})
it("rejects stale revisions and retries after a failed scan", async () => {
  mocks.check
    .mockResolvedValueOnce({ ...report, inventoryRevision: 2 })
    .mockRejectedValueOnce(new Error("offline"))
  const hook = renderHook(useSoftwareMonitor)
  await tick(30000 + 1800000)
  expect(mocks.send).not.toHaveBeenCalled()
  await tick(1800000)
  expect(mocks.send).toHaveBeenCalledOnce()
  hook.unmount()
})

import { act, renderHook } from "@testing-library/react"
import { expect, it, vi } from "vitest"
import {
  configurePrivateVault,
  getPrivateVaultStatus,
  lockPrivateVault,
  type PrivateVaultStatus,
} from "@/lib/tauri/commands/extension-center"
import { usePrivateVaultController } from "./usePrivateVaultController"

vi.mock("@/lib/tauri/commands/extension-center", () => ({
  configurePrivateVault: vi.fn(),
  getPrivateVaultStatus: vi.fn(),
  lockPrivateVault: vi.fn(),
}))
vi.mock("sonner", () => ({ toast: { success: vi.fn(), error: vi.fn() } }))
vi.mock("@/lib/tauri/errors", () => ({ translateError: () => "failed" }))
vi.mock("react-i18next", () => {
  const t = (key: string) => key
  return { useTranslation: () => ({ t }) }
})
const unlocked: PrivateVaultStatus = {
  unlocked: true,
  hasToken: false,
  hasUpdateToken: false,
  registryUrl: null,
  hasCustomPin: false,
  marketScope: "old",
}

it("ignores late status after lock and serializes actions in the same render", async () => {
  let complete!: (value: PrivateVaultStatus) => void
  vi.mocked(getPrivateVaultStatus).mockReturnValueOnce(
    new Promise((resolve) => {
      complete = resolve
    }),
  )
  vi.mocked(lockPrivateVault).mockResolvedValueOnce({
    ...unlocked,
    unlocked: false,
    marketScope: null,
  })
  const hook = renderHook(usePrivateVaultController)
  try {
    await act(async () => {
      await Promise.all([hook.result.current.lock(), hook.result.current.lock()])
    })
    await act(async () => complete(unlocked))
    expect(lockPrivateVault).toHaveBeenCalledTimes(1)
    expect(hook.result.current.status?.unlocked).toBe(false)
    expect(hook.result.current.loading).toBe(false)
  } finally {
    hook.unmount()
  }
})

it("reads authoritative status after a partially failed save and locks on a failed reread", async () => {
  vi.mocked(getPrivateVaultStatus)
    .mockResolvedValueOnce(unlocked)
    .mockResolvedValueOnce({ ...unlocked, marketScope: "new" })
    .mockRejectedValueOnce(new Error("offline"))
  vi.mocked(configurePrivateVault).mockRejectedValue(new Error("failed"))
  const hook = renderHook(usePrivateVaultController)
  try {
    await act(async () => {})
    await act(async () => {
      expect(await hook.result.current.configure({ registrySource: "private" })).toBe(false)
    })
    expect(hook.result.current.status?.marketScope).toBe("new")
    await act(async () => {
      await hook.result.current.configure({ registrySource: "private" })
    })
    expect(hook.result.current.status?.unlocked).toBe(false)
    expect(hook.result.current.busy).toBe(false)
  } finally {
    hook.unmount()
  }
})

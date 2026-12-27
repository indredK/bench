import { act, renderHook } from "@testing-library/react"
import { expect, it, vi } from "vitest"
import {
  cancelMarketInstall,
  listMarketExtensions,
  markMarketPluginsSeen,
} from "@/lib/tauri/commands/extension-center"
import type { MarketListing } from "@/lib/tauri/types/extension-center"
import { useExtensionCenterStore } from "../store"
import { clearMarketScope, useMarketController } from "./useMarketController"

vi.mock("@/lib/tauri/commands/extension-center", () => ({
  cancelMarketInstall: vi.fn().mockResolvedValue(undefined),
  listMarketExtensions: vi.fn(),
  markMarketPluginsSeen: vi.fn().mockResolvedValue(undefined),
}))
vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }))

it("drops the previous catalog even if switching fails and a previous page responds late", async () => {
  const old: MarketListing = { updatedAt: "old", extensions: [], revokedHits: [] }
  const store = useExtensionCenterStore
  store.getState().setMarketListing(old)
  let complete!: (listing: MarketListing) => void
  vi.mocked(listMarketExtensions)
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          complete = resolve
        }),
    )
    .mockRejectedValueOnce(new Error("Unavailable"))
  const first = renderHook(useMarketController)
  let pending!: Promise<void>
  act(() => {
    pending = first.result.current.refreshMarket()
  })
  first.unmount()
  const next = renderHook(useMarketController)
  await act(async () => {
    await next.result.current.refreshMarket(true)
  })
  expect(store.getState().marketListing).toBeNull()
  expect(store.getState().marketError).toBeTruthy()
  await act(async () => {
    complete(old)
    await pending
  })
  expect(store.getState().marketListing).toBeNull()
  expect(store.getState().marketLoading).toBe(false)
  next.unmount()
  store.setState(store.getInitialState())
})

it("shares simultaneous refreshes and discards a response after locking", async () => {
  vi.mocked(listMarketExtensions).mockClear()
  let finish!: (value: MarketListing) => void
  vi.mocked(listMarketExtensions).mockImplementationOnce(
    () =>
      new Promise((resolve) => {
        finish = resolve
      }),
  )
  const hook = renderHook(useMarketController)
  await act(async () => {
    const first = hook.result.current.refreshMarket()
    const second = hook.result.current.refreshMarket()
    expect(listMarketExtensions).toHaveBeenCalledTimes(1)
    clearMarketScope()
    finish({ updatedAt: "late", extensions: [], revokedHits: [] })
    await Promise.all([first, second])
  })
  expect(hook.result.current.marketListing).toBeNull()
  expect(hook.result.current.marketLoading).toBe(false)
  hook.unmount()
})

it("reuses a recent session snapshot, backs off after failures, and clears it on access loss", async () => {
  vi.useFakeTimers()
  clearMarketScope()
  const list = vi.mocked(listMarketExtensions)
  list.mockReset()
  const listing: MarketListing = { updatedAt: "current", extensions: [], revokedHits: [] }
  list
    .mockResolvedValueOnce(listing)
    .mockRejectedValueOnce(new Error("offline"))
    .mockRejectedValueOnce(new Error("offline"))
    .mockRejectedValueOnce({ code: "MARKET_AUTH_DENIED", message: "forbidden" })
  const first = renderHook(() => useMarketController("a:1"))
  try {
    await act(async () => vi.advanceTimersByTimeAsync(0))
    expect(first.result.current.marketListing).toEqual(listing)
    first.unmount()
    const second = renderHook(() => useMarketController("a:1"))
    try {
      expect(second.result.current.marketListing).toEqual(listing)
      expect(list).toHaveBeenCalledTimes(1)
      await act(async () => vi.advanceTimersByTimeAsync(300_000))
      expect(list).toHaveBeenCalledTimes(2)
      expect(second.result.current.readOnly).toBe(true)
      expect(second.result.current.marketListing).toEqual(listing)
      await act(async () => vi.advanceTimersByTimeAsync(9999))
      expect(list).toHaveBeenCalledTimes(2)
      await act(async () => vi.advanceTimersByTimeAsync(1))
      expect(list).toHaveBeenCalledTimes(3)
      await act(async () => vi.advanceTimersByTimeAsync(19999))
      expect(list).toHaveBeenCalledTimes(3)
      await act(async () => vi.advanceTimersByTimeAsync(1))
      expect(second.result.current.marketListing).toBeNull()
      expect(second.result.current.checkedAt).toBeNull()
    } finally {
      second.unmount()
    }
  } finally {
    first.unmount()
    clearMarketScope()
    vi.useRealTimers()
  }
})

it("drops late source responses on switch and stops polling when locked", async () => {
  vi.useFakeTimers()
  clearMarketScope()
  let finish!: (listing: MarketListing) => void
  const list = vi.mocked(listMarketExtensions)
  list
    .mockReset()
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = resolve
        }),
    )
    .mockResolvedValue({ updatedAt: "B", extensions: [], revokedHits: [] })
  const view = renderHook((source: string | null) => useMarketController(source), {
    initialProps: "A" as string | null,
  })
  try {
    view.rerender("B")
    await act(async () => vi.advanceTimersByTimeAsync(0))
    await act(async () => finish({ updatedAt: "A", extensions: [], revokedHits: [] }))
    expect(view.result.current.marketListing?.updatedAt).toBe("B")
    await act(async () => vi.advanceTimersByTimeAsync(30_001))
    await act(async () => {
      window.dispatchEvent(new Event("focus"))
      window.dispatchEvent(new Event("online"))
    })
    expect(list).toHaveBeenCalledTimes(3)
    view.rerender(null)
    await act(async () => vi.advanceTimersByTimeAsync(1_200_000))
    expect(view.result.current.marketListing).toBeNull()
    expect(list).toHaveBeenCalledTimes(3)
  } finally {
    view.unmount()
    clearMarketScope()
    vi.useRealTimers()
  }
})

it("allows browsing but blocks installation while the verification key is missing", async () => {
  clearMarketScope()
  const listing: MarketListing = {
    updatedAt: null,
    extensions: [],
    revokedHits: [],
    missingVerificationKey: true,
  }
  vi.mocked(listMarketExtensions).mockResolvedValueOnce(listing)
  const hook = renderHook(() => useMarketController("custom:1"))
  try {
    await act(async () => hook.result.current.refreshMarket())
    expect(hook.result.current.marketListing).toEqual(listing)
    expect(hook.result.current.readOnly).toBe(true)
    await act(async () => hook.result.current.prepareInstall("example", "1.0.0"))
    expect(hook.result.current.pendingPreview).toBeNull()
    vi.mocked(listMarketExtensions).mockResolvedValueOnce({
      ...listing,
      missingVerificationKey: false,
    })
    await act(async () => hook.result.current.refreshMarket())
    expect(hook.result.current.readOnly).toBe(false)
  } finally {
    hook.unmount()
    clearMarketScope()
  }
})

it("restores only same-epoch snapshots read-only until revalidated", async () => {
  clearMarketScope()
  const a = "00000000-0000-4000-8000-000000000001"
  const b = "00000000-0000-4000-8000-000000000002"
  const listing: MarketListing = { updatedAt: "A", extensions: [], revokedHits: [] }
  const list = vi.mocked(listMarketExtensions).mockReset()
  list
    .mockResolvedValueOnce(listing)
    .mockResolvedValueOnce({ ...listing, updatedAt: "B" })
    .mockRejectedValueOnce(new Error("offline"))
    .mockRejectedValueOnce(new Error("offline"))
  const page = renderHook((session: string) => useMarketController(session), {
    initialProps: `0:${a}:1`,
  })
  try {
    await act(async () => {})
    expect(page.result.current.marketListing?.updatedAt).toBe("A")
    act(() => useExtensionCenterStore.setState({ unreadMarketIds: new Set(["demo"]) }))
    page.rerender(`0:${b}:2`)
    await act(async () => {})
    expect(page.result.current.marketListing?.updatedAt).toBe("B")
    expect(page.result.current.unreadMarketIds.size).toBe(0)
    page.rerender(`0:${a}:3`)
    expect(page.result.current.readOnly).toBe(true)
    await act(async () => {})
    expect(page.result.current.marketListing?.updatedAt).toBe("A")
    expect(page.result.current.unreadMarketIds.has("demo")).toBe(true)
    expect(page.result.current.readOnly).toBe(true)
    page.rerender(`1:${b}:4`)
    await act(async () => {})
    expect(page.result.current.marketListing).toBeNull()
    expect(list).toHaveBeenCalledTimes(4)
  } finally {
    page.unmount()
    clearMarketScope()
  }
})

it("cancels only the visible review once and never during commit", () => {
  const store = useExtensionCenterStore
  const hook = renderHook(useMarketController)
  const review = (reviewId: string) =>
    ({ reviewId }) as NonNullable<ReturnType<typeof store.getState>["pendingPreview"]>
  try {
    vi.mocked(cancelMarketInstall).mockClear()
    act(() => store.getState().setPendingPreview(review("old")))
    const stale = hook.result.current.cancelInstall
    act(() => store.getState().setPendingPreview(review("current")))
    act(stale)
    act(() => store.getState().setCommitting(true))
    act(hook.result.current.cancelInstall)
    expect(cancelMarketInstall).not.toHaveBeenCalled()
    expect(store.getState().pendingPreview?.reviewId).toBe("current")
    act(() => store.getState().setCommitting(false))
    const cancel = hook.result.current.cancelInstall
    act(cancel)
    act(cancel)
    expect(cancelMarketInstall).toHaveBeenCalledExactlyOnceWith("current")
    expect(store.getState().pendingPreview).toBeNull()
    act(() => store.getState().setPendingPreview(review("locked")))
    act(clearMarketScope)
    expect(cancelMarketInstall).toHaveBeenLastCalledWith("locked")
  } finally {
    hook.unmount()
    store.setState(store.getInitialState())
  }
})

it("retains live revocations against late installed lists without touching a different version", async () => {
  clearMarketScope()
  const store = useExtensionCenterStore
  const old = {
    id: "example",
    version: "1.0.0",
    enabled: true,
    compatible: true,
    displayZh: "示例",
    displayEn: "Example",
    distribution: "market" as const,
  }
  const replacement = { ...old, version: "1.1.0" }
  const hook = renderHook(useMarketController)
  try {
    act(() => store.getState().setItems([old]))
    vi.mocked(listMarketExtensions).mockResolvedValueOnce({
      updatedAt: null,
      extensions: [],
      revokedHits: [{ id: old.id, version: old.version, reason: "removed" }],
    })
    await act(async () => hook.result.current.refreshMarket())
    expect(store.getState().items[0]).toMatchObject({ enabled: false, revoked: true })
    act(() => store.getState().setItems([old]))
    expect(store.getState().items[0]).toMatchObject({ enabled: false, revoked: true })
    act(() => store.getState().setItems([replacement]))
    expect(store.getState().items).toEqual([replacement])
  } finally {
    hook.unmount()
    clearMarketScope()
    store.setState(store.getInitialState())
  }
})

it("treats offline cached listings as read-only and persists markViewed for unreadPluginIds", async () => {
  clearMarketScope()
  const store = useExtensionCenterStore
  vi.mocked(markMarketPluginsSeen).mockClear()
  vi.mocked(listMarketExtensions).mockResolvedValueOnce({
    updatedAt: "2026-12-26T00:00:00Z",
    fromCache: true,
    cachedAtUnix: 1700000000,
    cacheStale: true,
    offlineErrorCode: "EXTENSION_MARKET_TIMEOUT",
    unreadPluginIds: ["brand-new"],
    extensions: [
      {
        id: "brand-new",
        displayEn: "Brand New",
        displayZh: "全新插件",
        descriptionEn: null,
        descriptionZh: null,
        publisherName: "Bench",
        versions: [
          {
            version: "1.0.0",
            enginesBench: "*",
            size: 1024,
            publishedAt: null,
            yanked: false,
            compatible: true,
            installed: false,
            updateAvailable: false,
          },
        ],
      },
    ],
    revokedHits: [],
  })
  const hook = renderHook(() => useMarketController("cache:1"))
  try {
    await act(async () => {})
    expect(hook.result.current.fromCache).toBe(true)
    expect(hook.result.current.readOnly).toBe(true)
    expect(hook.result.current.unreadMarketIds.has("brand-new")).toBe(true)
    act(() => hook.result.current.markViewed("brand-new"))
    expect(hook.result.current.unreadMarketIds.has("brand-new")).toBe(false)
    expect(markMarketPluginsSeen).toHaveBeenCalledWith(["brand-new"])
  } finally {
    hook.unmount()
    clearMarketScope()
    store.setState(store.getInitialState())
  }
})

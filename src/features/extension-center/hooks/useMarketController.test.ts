import { act, renderHook } from "@testing-library/react"
import { expect, it, vi } from "vitest"
import { listMarketExtensions } from "@/lib/tauri/commands/extension-center"
import type { MarketListing } from "@/lib/tauri/types/extension-center"
import { useExtensionCenterStore } from "../store"
import { useMarketController } from "./useMarketController"

vi.mock("@/lib/tauri/commands/extension-center", () => ({ listMarketExtensions: vi.fn() }))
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

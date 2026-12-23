import { expect, it } from "vitest"
import { MarketHistory } from "./market-history"
import { emptyCollection } from "./collection"

it("evicts large snapshots independently from favorites and drops both on epoch change", () => {
  const history = new MarketHistory()
  const key = (n: number) => `1:00000000-0000-4000-8000-00000000000${n}:${n}`
  const state = {
    marketListing: { extensions: [], revokedHits: [], updatedAt: null },
    marketCheckedAt: 10,
    unreadMarketIds: new Set<string>(),
    collection: emptyCollection(),
  }
  for (let i = 0; i < 5; i++) {
    const result = history.switch(key(i), key(i + 1), {
      ...state,
      collection: { favorites: new Set(["item" + i]), recent: [] },
    })
    expect(result.collection.favorites.size).toBe(0)
  }
  const back = history.switch(key(5), key(0), state)
  expect(back.marketListing).toBeNull()
  expect(back.collection.favorites.has("item0")).toBe(true)
  const changed = history.switch(key(0), "2" + key(4).slice(1), back)
  expect(changed.collection.favorites.size).toBe(0)
  expect(changed.marketListing).toBeNull()
})

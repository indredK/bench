import type { ExtensionCenterState } from "../store"
import { emptyCollection, type Collection } from "./collection"

type Snapshot = Pick<ExtensionCenterState, "marketListing" | "marketCheckedAt" | "unreadMarketIds">
const parse = (value: string | null) => /^(\d+):([a-f0-9-]{36}):\d+$/.exec(value ?? "")

// Retain small ID sets separately: evicting a catalog must not drop a favorite.
export class MarketHistory {
  private snapshots = new Map<string, Snapshot>()
  private collections = new Map<string, Collection>()

  clear() {
    this.snapshots.clear()
    this.collections.clear()
  }

  switch(
    previous: string | null,
    next: string | null,
    state: Snapshot & { collection: Collection },
  ) {
    const from = parse(previous)
    const to = parse(next)
    let snapshot: Snapshot | undefined
    let restored = emptyCollection()
    if (!from || !to || from[1] !== to[1]) {
      this.clear()
    } else {
      const { marketListing, marketCheckedAt, unreadMarketIds, collection } = state
      if (marketListing && marketCheckedAt !== null) {
        this.snapshots.set(from[2], { marketListing, marketCheckedAt, unreadMarketIds })
      }
      // The vault has two built-ins and at most 20 configured sources per epoch.
      this.collections.set(from[2], collection)
      restored = this.collections.get(to[2]) ?? restored
      this.collections.delete(to[2])
      snapshot = this.snapshots.get(to[2])
      this.snapshots.delete(to[2])
      if (this.snapshots.size > 3) this.snapshots.delete(this.snapshots.keys().next().value!)
    }
    return {
      collection: restored,
      marketListing: null,
      marketCheckedAt: null,
      unreadMarketIds: new Set<string>(),
      snapshotOnly: !!snapshot,
      ...snapshot,
    }
  }
}

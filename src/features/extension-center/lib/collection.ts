import type { MarketListing } from "@/lib/tauri/types/extension-center"

export type CollectionView = "all" | "favorites" | "recent"
export type Collection = { favorites: ReadonlySet<string>; recent: readonly string[] }
export const emptyCollection = (): Collection => ({ favorites: new Set(), recent: [] })

export function changeCollection(
  current: Collection,
  listing: MarketListing | null,
  id: string,
  action: "favorite" | "opened",
): Collection {
  const entry = listing?.extensions.find((item) => item.id === id)
  if (!entry) return current
  if (action === "favorite") {
    const favorites = new Set(current.favorites)
    if (!favorites.delete(id)) favorites.add(id)
    return { ...current, favorites }
  }
  if (
    entry.claimRequired ||
    !entry.versions.some((v) => v.installed && !v.yanked) ||
    listing?.revokedHits.some((hit) => hit.id === id) ||
    current.recent[0] === id
  )
    return current
  return {
    ...current,
    recent: [id, ...current.recent.filter((value) => value !== id)].slice(0, 20),
  }
}

export function selectCollection<T extends { id: string }>(
  items: T[],
  collection: Collection,
  mode: CollectionView,
) {
  if (mode === "all") return items
  if (mode === "favorites") return items.filter((item) => collection.favorites.has(item.id))
  const byId = new Map(items.map((item) => [item.id, item]))
  return collection.recent.flatMap((id) => byId.get(id) ?? [])
}

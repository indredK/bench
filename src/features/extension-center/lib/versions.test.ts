import { discoveryFields, platformNames } from "./discovery"
import { changeCollection, emptyCollection, selectCollection } from "./collection"
import { describe, expect, it } from "vitest"

import type {
  MarketExtensionSummary,
  MarketListing,
  MarketVersionSummary,
} from "@/lib/tauri/types/extension-center"

import {
  nextUnread,
  marketAction,
  compareVersions,
  findAvailableUpdates,
  latestInstallable,
} from "./versions"

const version = (
  value: string,
  overrides: Partial<MarketVersionSummary> = {},
): MarketVersionSummary => ({
  version: value,
  enginesBench: "*",
  size: 1,
  publishedAt: null,
  yanked: false,
  compatible: true,
  installed: false,
  updateAvailable: false,
  ...overrides,
})

const entry = (id: string, versions: MarketVersionSummary[]): MarketExtensionSummary => ({
  id,
  displayEn: id,
  displayZh: null,
  descriptionEn: null,
  descriptionZh: null,
  publisherName: null,
  versions,
})

const listing = (extensions: MarketExtensionSummary[], revoked: string[] = []): MarketListing => ({
  updatedAt: null,
  extensions,
  revokedHits: revoked.map((id) => ({ id, version: "1.0.0", reason: "bad" })),
})

describe("compareVersions", () => {
  it("按数字段而非字典序比较", () => {
    expect(compareVersions("0.10.0", "0.9.0")).toBeGreaterThan(0)
    expect(compareVersions("1.2.0", "1.10.0")).toBeLessThan(0)
    expect(compareVersions("1.0.0", "1.0.0")).toBe(0)
  })
})

describe("latestInstallable", () => {
  it("跳过已撤回版本并取数字最大者", () => {
    const latest = latestInstallable(
      entry("a", [version("0.9.0"), version("0.10.0"), version("1.0.0", { yanked: true })]),
    )
    expect(latest?.version).toBe("0.10.0")
  })
})

describe("findAvailableUpdates", () => {
  it("只收最新可装版本可升级且兼容的插件", () => {
    const updates = findAvailableUpdates(
      listing(
        [
          entry("up", [
            version("1.1.0", { updateAvailable: true }),
            version("1.0.0", { installed: true }),
          ]),
          entry("current", [version("1.0.0", { installed: true })]),
          entry("incompatible", [version("2.0.0", { updateAvailable: true, compatible: false })]),
          entry("revoked", [version("1.1.0", { updateAvailable: true })]),
          entry("yanked-latest", [
            version("1.2.0", { yanked: true, updateAvailable: true }),
            version("1.0.0", { installed: true }),
          ]),
        ],
        ["revoked"],
      ),
    )
    expect(updates).toEqual({ up: "1.1.0" })
  })

  it("没有目录时返回空", () => {
    expect(findAvailableUpdates(null)).toEqual({})
  })
})

it("uses local state for uninstall, repair and downgrade prevention", () => {
  const item = entry("demo", [
    version("3.0.0", { compatible: false }),
    version("2.0.0", { installed: true }),
  ])
  expect(marketAction(item)).toBe("install")
  expect(marketAction(item, "2.0.0")).toBe("reinstall")
  expect(marketAction(item, "1.0.0")).toBe("update")
  expect(marketAction(item, "4.0.0")).toBeNull()
  expect(findAvailableUpdates(listing([item]), { demo: "1.0.0" })).toEqual({ demo: "2.0.0" })
  expect(findAvailableUpdates(listing([item]), {})).toEqual({})
})

describe("market unread IDs", () => {
  it("ignores updates, incompatible releases and withdrawals, preserving unread IDs until reviewed", () => {
    const first = listing([entry("a", [version("1.0.0")])])
    const second = listing(
      [
        entry("a", [version("1.1.0")]),
        entry("b", [version("1.0.0")]),
        entry("c", [version("1.0.0", { compatible: false })]),
        entry("d", [version("1.0.0", { yanked: true })]),
        entry("e", [version("1.0.0")]),
      ],
      ["e"],
    )
    expect(nextUnread(null, first, new Set())).toEqual(new Set())
    const unread = nextUnread(first, second, new Set())
    expect([...unread]).toEqual(["b"])
    expect(nextUnread(second, second, unread)).toEqual(unread)
    expect(nextUnread(second, second, new Set())).toEqual(new Set())
    expect(nextUnread(second, first, unread)).toEqual(new Set())
  })
})

it("does not advertise an unclaimed local installation as an update or new discovery", () => {
  const legacy = {
    ...entry("legacy", [version("2.0.0", { updateAvailable: true })]),
    claimRequired: true,
  }
  expect(findAvailableUpdates(listing([legacy]), { legacy: "1.0.0" })).toEqual({})
  expect(findAvailableUpdates(listing([legacy]))).toEqual({})
  expect(nextUnread(listing([]), listing([legacy]), new Set()).size).toBe(0)
})

it("orders the last 20 distinct opens and excludes unbound, revoked, withdrawn and foreign ids", () => {
  const installed = version("1.0.0", { installed: true })
  const items = Array.from({ length: 21 }, (_, i) => entry("item" + i, [installed]))
  const doc = listing(
    [
      ...items,
      { ...entry("old", [installed]), claimRequired: true },
      entry("revoked", [installed]),
      entry("withdrawn", [{ ...installed, yanked: true }]),
      entry("remote", [version("1.0.0")]),
    ],
    ["revoked"],
  )
  let collection = emptyCollection()
  for (const item of items) collection = changeCollection(collection, doc, item.id, "opened")
  for (const id of ["old", "revoked", "remote", "withdrawn", "absent", "item5", "item5"])
    collection = changeCollection(collection, doc, id, "opened")
  expect(collection.recent).toHaveLength(20)
  expect(collection.recent.slice(0, 2)).toEqual(["item5", "item20"])
  expect(collection.recent.at(-1)).toBe("item1")
  expect(selectCollection(items, collection, "recent").map((item) => item.id)).toEqual(
    collection.recent,
  )
  const starred = changeCollection(collection, doc, "item1", "favorite")
  expect(selectCollection(items, starred, "favorites")).toEqual([items[1]])
  expect(changeCollection(starred, doc, "item1", "favorite").favorites.size).toBe(0)
  expect(collection.favorites.size).toBe(0)
})

it("does not offer a release without verified runtime metadata", () => {
  const blocked = entry("blocked", [
    version("2.0.0", { runtimeUnavailable: true, updateAvailable: true }),
  ])
  const snapshot = listing([blocked, entry("ok", [version("1.0.0")])])
  expect(marketAction(blocked)).toBeNull()
  expect(marketAction(blocked, "2.0.0")).toBeNull()
  expect(findAvailableUpdates(snapshot, { blocked: "1.0.0" })).toEqual({})
  expect([...nextUnread(listing([]), snapshot, new Set())]).toEqual(["ok"])
})

it("keeps platform and search metadata on the matching claimed install only", () => {
  const plugin = {
    ...entry("example", [version("2.0.0", { platformUnsupported: true, updateAvailable: true })]),
    discovery: {
      version: "2.0.0",
      aliases: ["Alternate"],
      categories: ["Tools"],
      tags: ["local"],
      platforms: ["windows"],
    },
  }
  expect(marketAction(plugin)).toBeNull()
  expect(findAvailableUpdates(listing([plugin]), { example: "1.0.0" })).toEqual({})
  expect([...nextUnread(listing([]), listing([plugin]), new Set())]).toEqual([])
  expect(platformNames(plugin.discovery.platforms)).toBe("Windows")
  expect(discoveryFields(plugin, "1.0.0")).toEqual([])
  expect(discoveryFields({ ...plugin, claimRequired: true }, "2.0.0")).toEqual([])
  expect(discoveryFields(plugin, "2.0.0")).toEqual(["Alternate", "local", "Tools"])
})

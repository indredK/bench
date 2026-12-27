/**
 * Controller hook / 控制器: orchestrate market list/prepare/commit; 只做编排.
 *
 * 信任披露（A4-1）：install 分两段 —— `prepare` 下载并完成全部安全校验，
 * 弹窗展示 ACL 权限；用户确认后 `commit` 原子落位。
 */
import { useCallback, useEffect, useState } from "react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import {
  cancelMarketInstall,
  commitMarketInstall,
  listInstalledExtensions,
  listMarketExtensions,
  markMarketPluginsSeen,
  prepareMarketInstall,
} from "@/lib/tauri/commands/extension-center"
import { parseCommandError, translateError } from "@/lib/tauri/errors"

import { emptyCollection, changeCollection, type CollectionView } from "../lib/collection"
import { nextUnread } from "../lib/versions"
import { MarketHistory } from "../lib/market-history"
import { useExtensionCenterStore, withRevocations } from "../store"

// The store outlives the page. A response from a previous mount must never replace a newer catalog.
const POLL_MS = 5 * 60_000
const EXPIRY_MS = 15 * 60_000
const FOREGROUND_MS = 30_000
let activeScope: string | null = null
let failures = 0
let retryAt = 0
let latestRequest = 0
let scope = 0
let inFlight: Promise<void> | null = null

const history = new MarketHistory()

function discardPending() {
  const { pendingPreview, committing } = useExtensionCenterStore.getState()
  if (pendingPreview && !committing)
    void cancelMarketInstall(pendingPreview.reviewId).catch(() => {
      // Scope invalidation also discards the host review. Never leak errors into the next scope.
    })
}

function selectScope(next: string | null) {
  discardPending()
  const restored = history.switch(activeScope, next, useExtensionCenterStore.getState())
  activeScope = next
  failures = 0
  retryAt = 0
  scope++
  latestRequest++
  inFlight = null
  useExtensionCenterStore.setState({
    ...restored,
    pendingPreview: null,
    marketError: null,
    marketLoading: false,
    collectionView: "all",
  })
}

export function clearMarketScope() {
  selectScope(null)
}

function expired(checked: number | null) {
  const now = Date.now()
  return checked == null || now < checked || now - checked >= EXPIRY_MS
}

function batchBlocked() {
  const state = useExtensionCenterStore.getState()
  return Boolean(
    !state.marketListing ||
    state.marketListing.fromCache ||
    state.snapshotOnly ||
    state.marketListing.missingVerificationKey ||
    state.marketError ||
    state.error ||
    state.loading ||
    state.marketLoading ||
    state.busyIds.length ||
    state.committing ||
    state.pendingPreview ||
    expired(state.marketCheckedAt),
  )
}

export function useMarketController(session?: string | null) {
  const collection = useExtensionCenterStore((s) => s.collection)
  const collectionView = useExtensionCenterStore((s) => s.collectionView)
  const setCollectionView = useCallback(
    (view: CollectionView) => {
      if (session && session === activeScope)
        useExtensionCenterStore.setState({ collectionView: view })
    },
    [session],
  )
  const updateCollection = useCallback(
    (id: string, action: "favorite" | "opened") => {
      if (!session || session !== activeScope) return
      useExtensionCenterStore.setState((state) => {
        const next = changeCollection(state.collection, state.marketListing, id, action)
        return next === state.collection ? state : { collection: next }
      })
    },
    [session],
  )
  const toggleFavorite = useCallback(
    (id: string) => updateCollection(id, "favorite"),
    [updateCollection],
  )
  const recordOpened = useCallback(
    (id: string) => updateCollection(id, "opened"),
    [updateCollection],
  )
  const unreadMarketIds = useExtensionCenterStore((s) => s.unreadMarketIds)
  const markViewed = useCallback(
    (id: string) => {
      if (!session || session !== activeScope) return
      let changed = false
      useExtensionCenterStore.setState((state) => {
        if (!state.unreadMarketIds.has(id)) return state
        changed = true
        const unread = new Set(state.unreadMarketIds)
        unread.delete(id)
        return { unreadMarketIds: unread }
      })
      if (changed) {
        void Promise.resolve(markMarketPluginsSeen?.([id])).catch(() => {
          // Best-effort persistence for cross-restart unread tracking.
        })
      }
    },
    [session],
  )
  const snapshotOnly = useExtensionCenterStore((s) => s.snapshotOnly)
  const checkedAt = useExtensionCenterStore((s) => s.marketCheckedAt)
  const [, tick] = useState(0)
  useEffect(() => {
    if (!checkedAt || expired(checkedAt)) return
    const timer = window.setTimeout(() => tick((v) => v + 1), checkedAt + EXPIRY_MS - Date.now())
    return () => window.clearTimeout(timer)
  }, [checkedAt])
  const { t } = useTranslation()
  const marketListing = useExtensionCenterStore((s) => s.marketListing)
  const marketLoading = useExtensionCenterStore((s) => s.marketLoading)
  const marketError = useExtensionCenterStore((s) => s.marketError)
  const pendingPreview = useExtensionCenterStore((s) => s.pendingPreview)
  const committing = useExtensionCenterStore((s) => s.committing)
  const busyIds = useExtensionCenterStore((s) => s.busyIds)
  const setMarketLoading = useExtensionCenterStore((s) => s.setMarketLoading)
  const setMarketError = useExtensionCenterStore((s) => s.setMarketError)
  const setPendingPreview = useExtensionCenterStore((s) => s.setPendingPreview)
  const setCommitting = useExtensionCenterStore((s) => s.setCommitting)
  const setBusy = useExtensionCenterStore((s) => s.setBusy)
  const setItems = useExtensionCenterStore((s) => s.setItems)

  const refreshMarket = useCallback(
    async (reset = false) => {
      if (reset) clearMarketScope()
      if (inFlight) return inFlight
      // Saving credentials can supersede an outstanding anonymous request.
      const id = ++latestRequest
      const load = async () => {
        setMarketLoading(true)
        try {
          const listing = await listMarketExtensions()
          if (latestRequest !== id) return
          failures = 0
          retryAt = 0
          useExtensionCenterStore.setState((state) => {
            const diffUnread = nextUnread(state.marketListing, listing, state.unreadMarketIds)
            const revoked = new Set(listing.revokedHits.map((hit) => hit.id))
            const byId = new Map(listing.extensions.map((entry) => [entry.id, entry]))
            const persistedUnread = (listing.unreadPluginIds ?? []).filter((pluginId) => {
              if (revoked.has(pluginId)) return false
              const entry = byId.get(pluginId)
              return Boolean(
                entry &&
                !entry.claimRequired &&
                !entry.versions.some((v) => v.installed) &&
                entry.versions.some(
                  (v) =>
                    !v.yanked && v.compatible && !v.runtimeUnavailable && !v.platformUnsupported,
                ),
              )
            })
            const mergedUnread = new Set([...diffUnread, ...persistedUnread])
            return {
              items: listing.fromCache ? state.items : withRevocations(state.items, listing),
              unreadMarketIds: mergedUnread,
              marketError: null,
              marketListing: listing,
              marketCheckedAt: Date.now(),
              snapshotOnly: Boolean(listing.fromCache),
            }
          })
        } catch (rawError) {
          if (latestRequest !== id) return
          const error = parseCommandError(rawError)
          failures = Math.min(6, failures + 1)
          retryAt = Date.now() + Math.min(POLL_MS, 10_000 * 2 ** (failures - 1))
          if (
            error.code.startsWith("MARKET_AUTH_") ||
            [
              "VAULT_LOCKED",
              "MARKET_SOURCE_CHANGED",
              "VAULT_CONFIG_INVALID",
              "MARKET_INDEX_PRIVATE",
            ].includes(error.code)
          ) {
            discardPending()
            history.clear()
            useExtensionCenterStore.setState({
              collection: emptyCollection(),
              collectionView: "all",
              snapshotOnly: false,
              marketListing: null,
              unreadMarketIds: new Set(),
              marketCheckedAt: null,
              pendingPreview: null,
            })
          }
          setMarketError(error)
        } finally {
          if (latestRequest === id) setMarketLoading(false)
        }
      }
      inFlight = load().finally(() => {
        if (latestRequest === id) inFlight = null
      })
      return inFlight
    },
    [setMarketError, setMarketLoading],
  )

  useEffect(() => {
    // undefined means the vault status is still being resolved.
    if (session === undefined) return
    if (!session) {
      clearMarketScope()
      return
    }
    if (activeScope !== session) {
      selectScope(session)
    }
    let stopped = false
    let timer: number | undefined
    const schedule = (delay: number) => {
      window.clearTimeout(timer)
      timer = window.setTimeout(() => void check(false), delay)
    }
    const check = async (foreground: boolean) => {
      if (stopped || activeScope !== session || document.hidden) return
      const state = useExtensionCenterStore.getState()
      if (state.pendingPreview || state.committing || state.busyIds.length) {
        schedule(10_000)
        return
      }
      const age = Date.now() - (state.marketCheckedAt ?? 0)
      const wait = failures
        ? retryAt - Date.now()
        : state.snapshotOnly || expired(state.marketCheckedAt)
          ? 0
          : (foreground ? FOREGROUND_MS : POLL_MS) - age
      if (wait > 0) {
        schedule(foreground && !failures ? POLL_MS - age : wait)
        return
      }
      await refreshMarket()
      if (!stopped && activeScope === session)
        schedule(failures ? Math.max(0, retryAt - Date.now()) : POLL_MS)
    }
    const wake = () => void check(true)
    const online = () => {
      retryAt = 0
      wake()
    }
    window.addEventListener("focus", wake)
    window.addEventListener("online", online)
    document.addEventListener("visibilitychange", wake)
    wake()
    return () => {
      stopped = true
      window.clearTimeout(timer)
      window.removeEventListener("focus", wake)
      window.removeEventListener("online", online)
      document.removeEventListener("visibilitychange", wake)
    }
  }, [session, refreshMarket])

  /** prepare：下载 + 全量校验，成功后弹信任披露。 */
  const prepareInstall = useCallback(
    async (extensionId: string, version: string) => {
      const state = useExtensionCenterStore.getState()
      if (
        state.busyIds.length ||
        state.pendingPreview ||
        state.loading ||
        state.marketLoading ||
        state.snapshotOnly ||
        state.marketListing?.fromCache ||
        state.marketError ||
        state.marketListing?.missingVerificationKey ||
        expired(state.marketCheckedAt) ||
        state.error
      )
        return
      const started = scope
      const key = `${extensionId}@${version}`
      setBusy(key, true)
      try {
        const preview = await prepareMarketInstall(extensionId, version)
        if (scope === started) setPendingPreview(preview)
        else await cancelMarketInstall(preview.reviewId)
      } catch (rawError) {
        if (scope === started)
          toast.error(translateError(t, rawError, t("extensionCenter.market.prepareFailed")))
      } finally {
        setBusy(key, false)
      }
    },
    [setBusy, setPendingPreview, t],
  )

  /** commit：信任确认后落位。 */
  const confirmInstall = useCallback(
    async (reviewed: typeof pendingPreview, claimAccepted = false) => {
      const {
        pendingPreview: preview,
        marketCheckedAt,
        marketError,
        marketLoading,
      } = useExtensionCenterStore.getState()
      if (
        marketLoading ||
        useExtensionCenterStore.getState().snapshotOnly ||
        useExtensionCenterStore.getState().marketListing?.fromCache ||
        marketError ||
        expired(marketCheckedAt) ||
        useExtensionCenterStore.getState().marketListing?.missingVerificationKey ||
        !preview?.requirements ||
        reviewed !== preview ||
        (preview.claimRequired && !claimAccepted) ||
        preview.requirements.version !== preview.version ||
        useExtensionCenterStore.getState().committing
      )
        return
      const current = useExtensionCenterStore
        .getState()
        .items.find((item) => item.id === preview.id)
      const started = scope
      setCommitting(true)
      setBusy(preview.id, true)
      try {
        await commitMarketInstall(
          preview.id,
          preview.version,
          reviewed === preview,
          preview.reviewId,
          claimAccepted,
        )
        if (scope !== started) return
        toast.success(
          !current
            ? t("extensionCenter.market.toastInstalled")
            : current.version === preview.version
              ? t("extensionCenter.market.reinstalled")
              : t("extensionCenter.market.updated"),
        )
        setPendingPreview(null)
        try {
          const items = await listInstalledExtensions()
          if (scope !== started) return
          setItems(items)
          useExtensionCenterStore.getState().setError(null)
        } catch (error) {
          if (scope !== started) return
          useExtensionCenterStore.getState().setError(parseCommandError(error))
          toast.error(t("extensionCenter.loadFailed"))
        }
        if (scope === started) void refreshMarket()
      } catch (rawError) {
        if (scope !== started) return
        setPendingPreview(null)
        toast.error(translateError(t, rawError, t("extensionCenter.market.commitFailed")))
      } finally {
        setBusy(preview.id, false)
        setCommitting(false)
      }
    },
    [setBusy, refreshMarket, setCommitting, setItems, setPendingPreview, t],
  )

  const cancelInstall = useCallback(() => {
    const state = useExtensionCenterStore.getState()
    if (!pendingPreview || state.pendingPreview !== pendingPreview || state.committing) return
    const started = scope
    setPendingPreview(null)
    void cancelMarketInstall(pendingPreview.reviewId).catch(() => {
      if (scope === started) toast.error(t("extensionCenter.market.cancelPreviewFailed"))
    })
  }, [pendingPreview, setPendingPreview, t])

  const prepareBatchItem = useCallback(
    async (extensionId: string, version: string) => {
      if (batchBlocked()) return null
      const started = scope
      const key = `${extensionId}@${version}`
      setBusy(key, true)
      try {
        const preview = await prepareMarketInstall(extensionId, version)
        if (scope !== started || preview.id !== extensionId || preview.version !== version) {
          void Promise.resolve(cancelMarketInstall(preview.reviewId)).catch(() => {})
          return null
        }
        return preview
      } finally {
        setBusy(key, false)
      }
    },
    [setBusy],
  )

  const commitBatchItem = useCallback(
    async (preview: NonNullable<typeof pendingPreview>, claimAccepted: boolean) => {
      if (
        batchBlocked() ||
        preview.requirements?.version !== preview.version ||
        !preview.requirements.zh.trim() ||
        !preview.requirements.en.trim() ||
        (preview.claimRequired && !claimAccepted)
      ) {
        await cancelMarketInstall(preview.reviewId).catch(() => {})
        return false
      }
      const started = scope
      setCommitting(true)
      setBusy(preview.id, true)
      try {
        await commitMarketInstall(
          preview.id,
          preview.version,
          true,
          preview.reviewId,
          claimAccepted,
        )
        if (scope !== started) return false
        try {
          const items = await listInstalledExtensions()
          if (scope === started) {
            setItems(items)
            useExtensionCenterStore.getState().setError(null)
          }
        } catch (error) {
          if (scope === started) {
            useExtensionCenterStore.getState().setError(parseCommandError(error))
          }
        }
        return true
      } finally {
        setBusy(preview.id, false)
        setCommitting(false)
      }
    },
    [setBusy, setCommitting, setItems],
  )

  const cancelBatchPreview = useCallback((reviewId: string) => {
    void Promise.resolve(cancelMarketInstall(reviewId)).catch(() => {
      // Best-effort preview cleanup when skipping/cancelling batch item.
    })
  }, [])

  const sameScope = session === undefined || (session && session === activeScope)
  return {
    collection: sameScope ? collection : emptyCollection(),
    collectionView: sameScope ? collectionView : ("all" as const),
    toggleFavorite,
    recordOpened,
    setCollectionView,
    markViewed,
    unreadMarketIds: sameScope ? unreadMarketIds : new Set<string>(),
    checkedAt: sameScope ? checkedAt : null,
    fromCache: sameScope ? Boolean(marketListing?.fromCache) : false,
    cachedAtUnix: sameScope ? (marketListing?.cachedAtUnix ?? null) : null,
    cacheStale: sameScope ? Boolean(marketListing?.cacheStale) : false,
    offlineErrorCode: sameScope ? (marketListing?.offlineErrorCode ?? null) : null,
    readOnly:
      !sameScope ||
      snapshotOnly ||
      Boolean(marketListing?.fromCache) ||
      !!marketError ||
      !!marketListing?.missingVerificationKey ||
      expired(checkedAt),
    marketListing: sameScope ? marketListing : null,
    marketLoading,
    marketError,
    pendingPreview: sameScope ? pendingPreview : null,
    committing,
    busyIds,
    refreshMarket,
    prepareInstall,
    confirmInstall,
    cancelInstall,
    prepareBatchItem,
    commitBatchItem,
    cancelBatchPreview,
  }
}

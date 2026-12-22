/**
 * Controller hook / 控制器: orchestrate market list/prepare/commit; 只做编排.
 *
 * 信任披露（A4-1）：install 分两段 —— `prepare` 下载并完成全部安全校验，
 * 弹窗展示 ACL 权限；用户确认后 `commit` 原子落位。
 */
import { useCallback } from "react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import {
  commitMarketInstall,
  listInstalledExtensions,
  listMarketExtensions,
  prepareMarketInstall,
} from "@/lib/tauri/commands/extension-center"
import { parseCommandError, translateError } from "@/lib/tauri/errors"

import { useExtensionCenterStore } from "../store"

// The store outlives the page. A response from a previous mount must never replace a newer catalog.
let latestRequest = 0

export function useMarketController() {
  const { t } = useTranslation()
  const marketListing = useExtensionCenterStore((s) => s.marketListing)
  const marketLoading = useExtensionCenterStore((s) => s.marketLoading)
  const marketError = useExtensionCenterStore((s) => s.marketError)
  const pendingPreview = useExtensionCenterStore((s) => s.pendingPreview)
  const committing = useExtensionCenterStore((s) => s.committing)
  const busyIds = useExtensionCenterStore((s) => s.busyIds)
  const setMarketListing = useExtensionCenterStore((s) => s.setMarketListing)
  const setMarketLoading = useExtensionCenterStore((s) => s.setMarketLoading)
  const setMarketError = useExtensionCenterStore((s) => s.setMarketError)
  const setPendingPreview = useExtensionCenterStore((s) => s.setPendingPreview)
  const setCommitting = useExtensionCenterStore((s) => s.setCommitting)
  const setBusy = useExtensionCenterStore((s) => s.setBusy)
  const setItems = useExtensionCenterStore((s) => s.setItems)

  const refreshMarket = useCallback(
    async (reset = false) => {
      if (reset) setMarketListing(null)
      // Saving credentials can supersede an outstanding anonymous request.
      const id = ++latestRequest
      setMarketLoading(true)
      setMarketError(null)
      try {
        const listing = await listMarketExtensions()
        if (latestRequest === id) setMarketListing(listing)
      } catch (rawError) {
        if (latestRequest === id) setMarketError(parseCommandError(rawError))
      } finally {
        if (latestRequest === id) setMarketLoading(false)
      }
    },
    [setMarketError, setMarketListing, setMarketLoading],
  )

  /** prepare：下载 + 全量校验，成功后弹信任披露。 */
  const prepareInstall = useCallback(
    async (extensionId: string, version: string) => {
      const state = useExtensionCenterStore.getState()
      if (
        state.busyIds.length ||
        state.pendingPreview ||
        state.loading ||
        state.marketLoading ||
        state.error
      )
        return
      const key = `${extensionId}@${version}`
      setBusy(key, true)
      try {
        const preview = await prepareMarketInstall(extensionId, version)
        setPendingPreview(preview)
      } catch (rawError) {
        toast.error(translateError(t, rawError, t("extensionCenter.market.prepareFailed")))
      } finally {
        setBusy(key, false)
      }
    },
    [setBusy, setPendingPreview, t],
  )

  /** commit：信任确认后落位。 */
  const confirmInstall = useCallback(
    async (reviewed: typeof pendingPreview) => {
      const preview = useExtensionCenterStore.getState().pendingPreview
      if (
        !preview?.requirements ||
        reviewed !== preview ||
        preview.requirements.version !== preview.version ||
        useExtensionCenterStore.getState().committing
      )
        return
      const current = useExtensionCenterStore
        .getState()
        .items.find((item) => item.id === preview.id)
      setCommitting(true)
      setBusy(preview.id, true)
      try {
        await commitMarketInstall(preview.id, preview.version, reviewed === preview)
        toast.success(
          !current
            ? t("extensionCenter.market.toastInstalled")
            : current.version === preview.version
              ? t("extensionCenter.market.reinstalled")
              : t("extensionCenter.market.updated"),
        )
        setPendingPreview(null)
        try {
          setItems(await listInstalledExtensions())
          useExtensionCenterStore.getState().setError(null)
        } catch (error) {
          useExtensionCenterStore.getState().setError(parseCommandError(error))
          toast.error(t("extensionCenter.loadFailed"))
        }
        void refreshMarket()
      } catch (rawError) {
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
    if (!useExtensionCenterStore.getState().committing) setPendingPreview(null)
  }, [setPendingPreview])

  return {
    marketListing,
    marketLoading,
    marketError,
    pendingPreview,
    committing,
    busyIds,
    refreshMarket,
    prepareInstall,
    confirmInstall,
    cancelInstall,
  }
}

/**
 * Controller hook / 控制器: orchestrate list/open/toggle/storage; 只做编排，不碰 invoke 细节.
 */
import { useCallback, useEffect, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import { useGuardedAsync, useGuardedAsyncSet } from "@/hooks/useGuardedAsync"
import {
  closeEmbeddedExtension,
  getPluginDataAccounting,
  hideAllEmbeddedExtensions,
  listInstalledExtensions,
  openExtension,
  setExtensionEnabled,
  uninstallExtension,
  verifyInstalledExtension,
  type ExtensionSummary,
  type ExtensionVerifyReport,
} from "@/lib/tauri/commands/extension-center"
import { parseCommandError, translateError, type AppErrorShape } from "@/lib/tauri/errors"
import type { PluginDataAccounting } from "@/lib/tauri/types/extension-center"

import { useExtensionCenterStore } from "../store"

export function useExtensionCenterController() {
  const { t, i18n } = useTranslation()
  const items = useExtensionCenterStore((s) => s.items)
  const loading = useExtensionCenterStore((s) => s.loading)
  const error = useExtensionCenterStore((s) => s.error)
  const busyIds = useExtensionCenterStore((s) => s.busyIds)
  const setItems = useExtensionCenterStore((s) => s.setItems)
  const setLoading = useExtensionCenterStore((s) => s.setLoading)
  const setError = useExtensionCenterStore((s) => s.setError)
  const setBusy = useExtensionCenterStore((s) => s.setBusy)
  const { run: runRefresh } = useGuardedAsync()
  const { pendingKeys: storageLoadingIds, run: runStorageLoad } = useGuardedAsyncSet<string>()
  const { pendingKeys: verifyingIds, run: runVerify } = useGuardedAsyncSet<string>()
  const [storageById, setStorageById] = useState<Record<string, PluginDataAccounting>>({})
  const [storageErrorById, setStorageErrorById] = useState<Record<string, AppErrorShape | null>>({})
  const [verifyById, setVerifyById] = useState<Record<string, ExtensionVerifyReport>>({})
  const [verifyErrorById, setVerifyErrorById] = useState<Record<string, AppErrorShape | null>>({})
  const mountedRef = useRef(true)
  const locale = i18n.resolvedLanguage || i18n.language

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
    }
  }, [])

  const refresh = useCallback(async () => {
    await runRefresh(async () => {
      setLoading(true)
      setError(null)
      try {
        const list = await listInstalledExtensions()
        if (!mountedRef.current) return
        setItems(list)
      } catch (rawError) {
        if (!mountedRef.current) return
        setError(parseCommandError(rawError))
      } finally {
        if (mountedRef.current) setLoading(false)
      }
    })
  }, [runRefresh, setItems, setLoading, setError])

  const open = useCallback(
    async (id: string) => {
      if (useExtensionCenterStore.getState().busyIds.length) return
      setBusy(id, true)
      try {
        await openExtension(id, locale)
      } catch (rawError) {
        toast.error(translateError(t, rawError, t("extensionCenter.openFailed")))
      } finally {
        setBusy(id, false)
      }
    },
    [locale, setBusy, t],
  )

  const toggleEnabled = useCallback(
    async (item: ExtensionSummary) => {
      const state = useExtensionCenterStore.getState()
      if (item.revoked || state.busyIds.length || state.pendingPreview || state.loading)
        return false
      setBusy(item.id, true)
      try {
        const enabled = await setExtensionEnabled(item.id, !item.enabled)
        setItems(
          useExtensionCenterStore
            .getState()
            .items.map((entry) => (entry.id === item.id ? { ...entry, enabled } : entry)),
        )
        toast.success(
          enabled ? t("extensionCenter.toastEnabled") : t("extensionCenter.toastDisabled"),
        )
        return true
      } catch (rawError) {
        toast.error(translateError(t, rawError, t("extensionCenter.toggleFailed")))
        return false
      } finally {
        setBusy(item.id, false)
      }
    },
    [setBusy, setItems, t],
  )

  const uninstall = useCallback(
    async (item: ExtensionSummary) => {
      const state = useExtensionCenterStore.getState()
      if (state.busyIds.length || state.pendingPreview || state.loading) return false
      setBusy(item.id, true)
      try {
        await uninstallExtension(item.id)
        setItems(useExtensionCenterStore.getState().items.filter((entry) => entry.id !== item.id))
        setStorageById((prev) => {
          if (!(item.id in prev)) return prev
          const next = { ...prev }
          delete next[item.id]
          return next
        })
        toast.success(t("extensionCenter.toastUninstalled"))
        return true
      } catch (rawError) {
        toast.error(translateError(t, rawError, t("extensionCenter.uninstallFailed")))
        return false
      } finally {
        setBusy(item.id, false)
      }
    },
    [setBusy, setItems, t],
  )

  const loadStorageAccounting = useCallback(
    async (pluginId: string) => {
      await runStorageLoad(pluginId, async () => {
        if (mountedRef.current) {
          setStorageErrorById((prev) => ({ ...prev, [pluginId]: null }))
        }
        try {
          const accounting = await getPluginDataAccounting(pluginId)
          if (!mountedRef.current) return
          setStorageById((prev) => ({ ...prev, [pluginId]: accounting }))
        } catch (rawError) {
          if (!mountedRef.current) return
          setStorageErrorById((prev) => ({ ...prev, [pluginId]: parseCommandError(rawError) }))
        }
      })
    },
    [runStorageLoad],
  )

  const verifyExtension = useCallback(
    async (extensionId: string) => {
      return runVerify(extensionId, async () => {
        const current = () =>
          useExtensionCenterStore.getState().items.find((item) => item.id === extensionId)
        const item = current()
        if (!item) return
        if (mountedRef.current) {
          setVerifyById((prev) => {
            const next = { ...prev }
            delete next[extensionId]
            return next
          })
          setVerifyErrorById((prev) => ({ ...prev, [extensionId]: null }))
        }
        try {
          const report = await verifyInstalledExtension(extensionId)
          if (!mountedRef.current || current() !== item || report.extensionId !== extensionId)
            return report
          setVerifyById((prev) => ({ ...prev, [extensionId]: report }))
          if (report.ok) {
            toast.success(t("extensionCenter.detail.verifyPassed"))
          } else {
            toast.error(t("extensionCenter.detail.verifyFailed"))
          }
          return report
        } catch (rawError) {
          if (!mountedRef.current || current() !== item) return undefined
          const parsed = parseCommandError(rawError)
          setVerifyErrorById((prev) => ({ ...prev, [extensionId]: parsed }))
          toast.error(translateError(t, parsed, t("extensionCenter.detail.verifyError")))
          return undefined
        }
      })
    },
    [runVerify, t],
  )

  // A refresh can reinstall the same version or change its revocation status.
  useEffect(() => {
    setVerifyById({})
    setVerifyErrorById({})
  }, [items])

  const hideAllEmbedded = useCallback(() => {
    void hideAllEmbeddedExtensions().catch(() => {
      // Best-effort hide when leaving or locking the view.
    })
  }, [])

  const closeEmbedded = useCallback((extensionId: string) => {
    void closeEmbeddedExtension(extensionId).catch(() => {
      // Best-effort close for embedded child webview.
    })
  }, [])

  useEffect(() => {
    void refresh()
  }, [refresh])

  return {
    items,
    loading,
    error,
    busyIds,
    storageById,
    storageErrorById,
    storageLoadingIds,
    verifyById,
    verifyErrorById,
    verifyingIds,
    refresh,
    open,
    toggleEnabled,
    uninstall,
    loadStorageAccounting,
    verifyExtension,
    hideAllEmbedded,
    closeEmbedded,
  }
}

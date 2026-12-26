import { useCallback, useEffect, useRef, useState } from "react"
import { toast } from "sonner"
import { useTranslation } from "react-i18next"

import { useGuardedAsync, useGuardedAsyncSet } from "@/hooks/useGuardedAsync"
import {
  cancelBackgroundTask,
  fetchV2EncryptedCatalog,
  getV2DeviceStatus,
  installV2EncryptedPlugin,
  listBackgroundTasks,
  previewWorkflowDag,
  submitBackgroundTask,
} from "@/lib/tauri/commands/extension-center"
import { parseCommandError, translateError, type AppErrorShape } from "@/lib/tauri/errors"
import type {
  BackgroundTask,
  DeviceIdentityDto,
  EncryptedCatalogViewDto,
  WorkflowPreviewDto,
} from "@/lib/tauri/types/extension-center"

export const DEFAULT_ENCRYPTED_REGISTRY_URL =
  "https://raw.githubusercontent.com/kindred-plugin-market/bench-registry-encrypted/main"

export const DEFAULT_ENCRYPTED_ROOT_PUBKEY = "qFSkKsXCMDwXoay3MHnqLPGvAas6i8ntvvM+AQTtPW0="

/** Validate that a v2 encrypted registry base URL is clean HTTPS without userinfo/query/fragment. */
export function isValidHttpsRegistryUrl(raw: string): boolean {
  const trimmed = raw.trim()
  if (!trimmed) return false
  try {
    const url = new URL(trimmed)
    return (
      url.protocol === "https:" &&
      !url.username &&
      !url.password &&
      !url.search &&
      !url.hash &&
      Boolean(url.hostname) &&
      url.hostname.includes(".")
    )
  } catch {
    return false
  }
}

/** Validate that a publisher root public key is valid Base64 decoding to exactly 32 bytes (Ed25519). */
export function isValidEd25519PubkeyB64(raw: string): boolean {
  const trimmed = raw.trim()
  if (!trimmed || !/^[A-Za-z0-9+/]+={0,2}$/.test(trimmed)) return false
  try {
    return atob(trimmed).length === 32
  } catch {
    return false
  }
}

export function useRoadmapPanelController(onInstalled?: () => void) {
  const { t } = useTranslation()
  const [device, setDevice] = useState<DeviceIdentityDto | null>(null)
  const [deviceError, setDeviceError] = useState<AppErrorShape | null>(null)
  const [baseUrl, setBaseUrl] = useState(DEFAULT_ENCRYPTED_REGISTRY_URL)
  const [rootPubkeyB64, setRootPubkeyB64] = useState(DEFAULT_ENCRYPTED_ROOT_PUBKEY)
  const [catalog, setCatalog] = useState<EncryptedCatalogViewDto | null>(null)
  const [catalogError, setCatalogError] = useState<AppErrorShape | null>(null)
  const [installingKey, setInstallingKey] = useState<string | null>(null)

  const [tasks, setTasks] = useState<BackgroundTask[]>([])
  const [tasksError, setTasksError] = useState<AppErrorShape | null>(null)
  const [workflowPreview, setWorkflowPreview] = useState<WorkflowPreviewDto | null>(null)

  const { pending: deviceLoading, run: runDeviceRefresh } = useGuardedAsync()
  const { pending: catalogLoading, run: runFetchCatalog } = useGuardedAsync()
  const { pending: tasksLoading, run: runTasksRefresh } = useGuardedAsync()
  const { pending: installing, run: runInstall } = useGuardedAsync()
  const { pending: previewLoading, run: runWorkflowPreview } = useGuardedAsync()
  const { pendingKeys: cancellingTaskIds, run: runCancelTask } = useGuardedAsyncSet<string>()
  const mountedRef = useRef(true)

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
    }
  }, [])

  const urlValid = isValidHttpsRegistryUrl(baseUrl)
  const pubkeyValid = isValidEd25519PubkeyB64(rootPubkeyB64)
  const isCustomPubkey = rootPubkeyB64.trim() !== DEFAULT_ENCRYPTED_ROOT_PUBKEY

  const refreshDevice = useCallback(async () => {
    await runDeviceRefresh(async () => {
      if (mountedRef.current) setDeviceError(null)
      try {
        const info = await getV2DeviceStatus()
        if (!mountedRef.current) return
        setDevice(info)
      } catch (err) {
        if (!mountedRef.current) return
        setDeviceError(parseCommandError(err))
      }
    })
  }, [runDeviceRefresh])

  const refreshTasks = useCallback(async () => {
    await runTasksRefresh(async () => {
      if (mountedRef.current) setTasksError(null)
      try {
        const list = await listBackgroundTasks()
        if (!mountedRef.current) return
        setTasks(list)
      } catch (err) {
        if (!mountedRef.current) return
        setTasksError(parseCommandError(err))
      }
    })
  }, [runTasksRefresh])

  useEffect(() => {
    void refreshDevice()
    void refreshTasks()
  }, [refreshDevice, refreshTasks])

  const fetchCatalog = useCallback(async () => {
    if (!isValidHttpsRegistryUrl(baseUrl) || !isValidEd25519PubkeyB64(rootPubkeyB64)) return false
    const ok = await runFetchCatalog(async () => {
      if (mountedRef.current) setCatalogError(null)
      try {
        const res = await fetchV2EncryptedCatalog(baseUrl.trim(), rootPubkeyB64.trim())
        if (!mountedRef.current) return true
        setCatalog(res)
        toast.success(t("extensionCenter.encrypted.fetchSuccess"))
        return true
      } catch (err) {
        if (!mountedRef.current) return false
        const parsed = parseCommandError(err)
        setCatalogError(parsed)
        toast.error(translateError(t, parsed))
        return false
      }
    })
    return Boolean(ok)
  }, [baseUrl, rootPubkeyB64, runFetchCatalog, t])

  const installPlugin = useCallback(
    async (pluginId: string, version: string) => {
      if (!isValidHttpsRegistryUrl(baseUrl) || !isValidEd25519PubkeyB64(rootPubkeyB64)) return false
      const key = `${pluginId}@${version}`
      const ok = await runInstall(async () => {
        if (mountedRef.current) {
          setInstallingKey(key)
          setCatalogError(null)
        }
        try {
          await installV2EncryptedPlugin({
            baseUrl: baseUrl.trim(),
            rootPubkeyB64: rootPubkeyB64.trim(),
            pluginId,
            version,
          })
          if (!mountedRef.current) return true
          toast.success(t("extensionCenter.encrypted.installSuccess"))
          onInstalled?.()
          return true
        } catch (err) {
          if (!mountedRef.current) return false
          const parsed = parseCommandError(err)
          setCatalogError(parsed)
          toast.error(translateError(t, parsed))
          return false
        } finally {
          if (mountedRef.current) setInstallingKey(null)
        }
      })
      return Boolean(ok)
    },
    [baseUrl, onInstalled, rootPubkeyB64, runInstall, t],
  )

  const submitSampleTask = useCallback(
    async (owner: string, key: string) => {
      try {
        await submitBackgroundTask(owner, key, "network")
        if (mountedRef.current) await refreshTasks()
      } catch (err) {
        if (mountedRef.current) toast.error(translateError(t, err))
      }
    },
    [refreshTasks, t],
  )

  const cancelTask = useCallback(
    async (taskId: string) => {
      const ok = await runCancelTask(taskId, async () => {
        try {
          await cancelBackgroundTask(taskId)
          if (!mountedRef.current) return true
          toast.success(t("extensionCenter.encrypted.taskCancelled"))
          return true
        } catch (err) {
          if (!mountedRef.current) return false
          toast.error(translateError(t, err))
          return false
        }
      })
      if (ok && mountedRef.current) await refreshTasks()
      return Boolean(ok)
    },
    [refreshTasks, runCancelTask, t],
  )

  const loadWorkflowPreview = useCallback(
    async (workflowId: string) => {
      await runWorkflowPreview(async () => {
        try {
          const preview = await previewWorkflowDag(workflowId)
          if (mountedRef.current) setWorkflowPreview(preview)
        } catch (err) {
          if (mountedRef.current) toast.error(translateError(t, err))
        }
      })
    },
    [runWorkflowPreview, t],
  )

  const resetDefaults = useCallback(() => {
    setBaseUrl(DEFAULT_ENCRYPTED_REGISTRY_URL)
    setRootPubkeyB64(DEFAULT_ENCRYPTED_ROOT_PUBKEY)
    setCatalogError(null)
  }, [])

  return {
    device,
    deviceLoading,
    deviceError,
    baseUrl,
    setBaseUrl,
    rootPubkeyB64,
    setRootPubkeyB64,
    urlValid,
    pubkeyValid,
    isCustomPubkey,
    resetDefaults,
    catalog,
    catalogLoading,
    catalogError,
    installing,
    installingKey,
    tasks,
    tasksLoading,
    tasksError,
    cancellingTaskIds,
    workflowPreview,
    previewLoading,
    refreshDevice,
    refreshTasks,
    fetchCatalog,
    installPlugin,
    submitSampleTask,
    cancelTask,
    loadWorkflowPreview,
  }
}

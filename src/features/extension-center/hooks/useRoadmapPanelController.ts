import { useCallback, useEffect, useState } from "react"
import { toast } from "sonner"
import { useTranslation } from "react-i18next"

import {
  cancelBackgroundTask,
  fetchV2EncryptedCatalog,
  getV2DeviceStatus,
  installV2EncryptedPlugin,
  listBackgroundTasks,
  previewWorkflowDag,
  submitBackgroundTask,
} from "@/lib/tauri/commands/extension-center"
import { getErrorMessage } from "@/lib/tauri/errors"
import type {
  BackgroundTask,
  DeviceIdentityDto,
  EncryptedCatalogViewDto,
  WorkflowPreviewDto,
} from "@/lib/tauri/types/extension-center"

export const DEFAULT_ENCRYPTED_REGISTRY_URL =
  "https://raw.githubusercontent.com/kindred-plugin-market/bench-registry-encrypted/main"

export const DEFAULT_ENCRYPTED_ROOT_PUBKEY = "qFSkKsXCMDwXoay3MHnqLPGvAas6i8ntvvM+AQTtPW0="

export function useRoadmapPanelController(onInstalled?: () => void) {
  const { t } = useTranslation()
  const [device, setDevice] = useState<DeviceIdentityDto | null>(null)
  const [deviceLoading, setDeviceLoading] = useState(false)
  const [baseUrl, setBaseUrl] = useState(DEFAULT_ENCRYPTED_REGISTRY_URL)
  const [rootPubkeyB64, setRootPubkeyB64] = useState(DEFAULT_ENCRYPTED_ROOT_PUBKEY)
  const [catalog, setCatalog] = useState<EncryptedCatalogViewDto | null>(null)
  const [catalogLoading, setCatalogLoading] = useState(false)
  const [installingKey, setInstallingKey] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)

  const [tasks, setTasks] = useState<BackgroundTask[]>([])
  const [tasksLoading, setTasksLoading] = useState(false)
  const [workflowPreview, setWorkflowPreview] = useState<WorkflowPreviewDto | null>(null)

  const refreshDevice = useCallback(async () => {
    setDeviceLoading(true)
    try {
      const info = await getV2DeviceStatus()
      setDevice(info)
    } catch (err) {
      setError(getErrorMessage(err))
    } finally {
      setDeviceLoading(false)
    }
  }, [])

  const refreshTasks = useCallback(async () => {
    setTasksLoading(true)
    try {
      const list = await listBackgroundTasks()
      setTasks(list)
    } catch (err) {
      setError(getErrorMessage(err))
    } finally {
      setTasksLoading(false)
    }
  }, [])

  useEffect(() => {
    void refreshDevice()
    void refreshTasks()
  }, [refreshDevice, refreshTasks])

  const fetchCatalog = useCallback(async () => {
    setCatalogLoading(true)
    setError(null)
    try {
      const res = await fetchV2EncryptedCatalog(baseUrl.trim(), rootPubkeyB64.trim())
      setCatalog(res)
      toast.success(t("extensionCenter.encrypted.fetchSuccess"))
    } catch (err) {
      const msg = getErrorMessage(err)
      setError(msg)
      toast.error(msg)
    } finally {
      setCatalogLoading(false)
    }
  }, [baseUrl, rootPubkeyB64, t])

  const installPlugin = useCallback(
    async (pluginId: string, version: string) => {
      const key = `${pluginId}@${version}`
      setInstallingKey(key)
      setError(null)
      try {
        await installV2EncryptedPlugin({
          baseUrl: baseUrl.trim(),
          rootPubkeyB64: rootPubkeyB64.trim(),
          pluginId,
          version,
        })
        toast.success(t("extensionCenter.encrypted.installSuccess"))
        onInstalled?.()
      } catch (err) {
        const msg = getErrorMessage(err)
        setError(msg)
        toast.error(msg)
      } finally {
        setInstallingKey(null)
      }
    },
    [baseUrl, onInstalled, rootPubkeyB64, t],
  )

  const submitSampleTask = useCallback(
    async (owner: string, key: string) => {
      try {
        await submitBackgroundTask(owner, key, "network")
        await refreshTasks()
      } catch (err) {
        toast.error(getErrorMessage(err))
      }
    },
    [refreshTasks],
  )

  const cancelTask = useCallback(
    async (taskId: string) => {
      try {
        await cancelBackgroundTask(taskId)
        await refreshTasks()
      } catch (err) {
        toast.error(getErrorMessage(err))
      }
    },
    [refreshTasks],
  )

  const loadWorkflowPreview = useCallback(async (workflowId: string) => {
    try {
      const preview = await previewWorkflowDag(workflowId)
      setWorkflowPreview(preview)
    } catch (err) {
      toast.error(getErrorMessage(err))
    }
  }, [])

  return {
    device,
    deviceLoading,
    baseUrl,
    setBaseUrl,
    rootPubkeyB64,
    setRootPubkeyB64,
    catalog,
    catalogLoading,
    installingKey,
    error,
    tasks,
    tasksLoading,
    workflowPreview,
    refreshDevice,
    refreshTasks,
    fetchCatalog,
    installPlugin,
    submitSampleTask,
    cancelTask,
    loadWorkflowPreview,
  }
}

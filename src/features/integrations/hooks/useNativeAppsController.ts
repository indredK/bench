import { useCallback, useEffect, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import {
  checkNativeAppVersions,
  installNativeMarketApp,
  listNativeMarketApps,
  openNativeMarketApp,
  uninstallNativeMarketApp,
} from "@/lib/tauri/commands/extension-center"
import { parseCommandError, translateError } from "@/lib/tauri/errors"
import type { NativeAppMarketItem } from "@/lib/tauri/types/extension-center"

type NativeAppAction = "install" | "open" | "uninstall"

const runNativeAppAction = {
  install: installNativeMarketApp,
  open: openNativeMarketApp,
  uninstall: uninstallNativeMarketApp,
} satisfies Record<NativeAppAction, (appId: NativeAppMarketItem["id"]) => Promise<unknown>>

export function useNativeAppsController() {
  const { t } = useTranslation()
  const [apps, setApps] = useState<NativeAppMarketItem[]>([])
  const [loading, setLoading] = useState(true)
  const [checking, setChecking] = useState(false)
  const [checked, setChecked] = useState(false)
  const [error, setError] = useState<{ code: string; message: string; remote: boolean } | null>(
    null,
  )
  const [busy, setBusy] = useState<{ id: string; action: NativeAppAction } | null>(null)
  const inFlight = useRef(false)

  // A local refresh never downloads an artifact. Serialize the read after a write
  // with the write itself so an older catalog cannot replace the final result.
  const load = useCallback(async (remote: boolean) => {
    setError(null)
    setChecking(remote)
    setLoading(true)
    try {
      setApps(await (remote ? checkNativeAppVersions() : listNativeMarketApps()))
      setChecked(remote)
    } catch (rawError) {
      setError({ ...parseCommandError(rawError), remote })
      setChecked(false)
    } finally {
      setChecking(false)
      setLoading(false)
    }
  }, [])

  const read = useCallback(
    async (remote: boolean) => {
      if (inFlight.current) return
      inFlight.current = true
      try {
        await load(remote)
      } finally {
        inFlight.current = false
      }
    },
    [load],
  )
  const refresh = useCallback(() => read(false), [read])
  const checkVersions = useCallback(() => read(true), [read])

  useEffect(() => {
    void refresh()
  }, [refresh])

  const runAction = useCallback(
    async (appId: NativeAppMarketItem["id"], action: NativeAppAction) => {
      if (inFlight.current) return
      inFlight.current = true
      setBusy({ id: appId, action })
      try {
        const result = await runNativeAppAction[action](appId)
        if (!result.success) {
          toast.error(t(`integrations.nativeApps.${action}Failed`), { description: result.message })
          return
        }
        toast.success(t(`integrations.nativeApps.${action}Success`))
        if (action !== "open") await load(false)
      } catch (rawError) {
        toast.error(translateError(t, rawError, t(`integrations.nativeApps.${action}Failed`)))
      } finally {
        inFlight.current = false
        setBusy(null)
      }
    },
    [load, t],
  )

  return { apps, loading, checking, checked, error, busy, refresh, checkVersions, runAction }
}

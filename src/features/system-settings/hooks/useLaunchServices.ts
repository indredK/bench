import { useCallback, useEffect, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import { systemSettingsUseCases } from "@/features/system-settings/services/system-settings.use-cases"
import { parseCommandError, translateError, type AppErrorShape } from "@/lib/tauri/errors"
import type { LaunchService } from "@/lib/tauri/types/system-settings"

export type LaunchGroup = "agents" | "daemons"
type Snapshot = {
  items?: LaunchService[]
  loading: boolean
  error?: AppErrorShape
}

const readers = {
  agents: () => systemSettingsUseCases.getLaunchAgents(),
  daemons: () => systemSettingsUseCases.getLaunchDaemons(),
}

/** The two directories have independent results, including during a retry or a fast tab switch. */
export function useLaunchServices(group: LaunchGroup) {
  const { t } = useTranslation()
  const [snapshots, setSnapshots] = useState<Partial<Record<LaunchGroup, Snapshot>>>({})
  const pending = useRef(new Set<LaunchGroup>())
  const available = systemSettingsUseCases.isAvailable()
  const current = snapshots[group]
  const refresh = useCallback(async () => {
    if (!available || pending.current.has(group)) return
    pending.current.add(group)
    setSnapshots((old) => ({ ...old, [group]: { items: old[group]?.items, loading: true } }))
    try {
      const items = await readers[group]()
      setSnapshots((old) => ({ ...old, [group]: { items, loading: false } }))
    } catch (cause) {
      const error = parseCommandError(cause)
      setSnapshots((old) => ({
        ...old,
        [group]: { items: old[group]?.items, loading: false, error },
      }))
    } finally {
      pending.current.delete(group)
    }
  }, [available, group])

  useEffect(() => {
    if (!current) void refresh()
  }, [current, refresh])

  return {
    available,
    items: current?.items,
    loading: available && (current?.loading ?? true),
    error: current?.error
      ? translateError(t, current.error, t("systemSettings.loadFailedTitle"))
      : "",
    refresh,
  }
}

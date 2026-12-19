import { useEffect } from "react"
import { useTranslation } from "react-i18next"
import { create } from "zustand"
import { persist } from "zustand/middleware"
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification"
import { useNotificationCenterStore } from "@/components/layout/notification-center/store"
import { checkAllAppUpdates } from "@/lib/tauri/commands/app-manager"
import { canUseDesktopFeatures } from "@/platform/capabilities"
import { platformName } from "@/platform/config"
import { appInventoryUseCases } from "./inventory.use-cases"

const interval = 6 * 60 * 60 * 1000
const retry = 30 * 60 * 1000
export const useSoftwareMonitorSettings = create<{
  enabled: boolean
  seen: Record<string, string>
  next: number
  toggle: (enabled: boolean) => void
}>()(
  persist(
    (set) => ({
      enabled: true,
      seen: {},
      next: 0,
      toggle: (enabled) => set({ enabled, next: 0 }),
    }),
    { name: "bench.software-monitor.v1" },
  ),
)

export function useSoftwareMonitor() {
  const enabled = useSoftwareMonitorSettings((s) => s.enabled)
  const { t } = useTranslation()
  useEffect(() => {
    if (!enabled || !canUseDesktopFeatures() || platformName === "linux") return
    let stopped = false
    let timer: number
    const schedule = () => {
      const delay = useSoftwareMonitorSettings.getState().next - Date.now()
      timer = window.setTimeout(() => void check(), Math.min(interval, Math.max(30000, delay)))
    }
    async function check() {
      let delay = retry
      try {
        const inventory = await appInventoryUseCases.refresh()
        if (stopped || !inventory.apps.length) return
        const report = await checkAllAppUpdates(true)
        if (
          stopped ||
          (inventory.revision != null && inventory.revision !== report.inventoryRevision)
        )
          return
        if (
          report.complete ||
          report.updates.length ||
          report.providers.some((p) => p.state === "ok")
        )
          delay = interval
        const seen = { ...useSoftwareMonitorSettings.getState().seen }
        const updates = report.updates.filter(
          (u) => !u.ignored && seen[u.appId] !== (u.latestVersion || "pending:" + u.currentVersion),
        )
        if (!updates.length) return
        const title = t("updater.softwareAvailable", { count: updates.length })
        const body = updates
          .slice(0, 3)
          .map((u) => u.appName + " " + u.currentVersion + " → " + (u.latestVersion || "—"))
          .join("\n")
        useNotificationCenterStore.getState().pushNotification({
          id: "software-updates",
          level: "info",
          titleKey: "updater.softwareAvailable",
          titleParams: { count: updates.length },
          descriptionText: body,
        })
        for (const u of updates) seen[u.appId] = u.latestVersion || "pending:" + u.currentVersion
        useSoftwareMonitorSettings.setState({ seen })
        const granted =
          (await isPermissionGranted()) ||
          (!stopped &&
            Notification.permission === "default" &&
            (await requestPermission()) === "granted")
        if (granted && !stopped) sendNotification({ title, body })
      } catch {
        // Keep the last known versions on scan failure or notification denial.
      } finally {
        if (!stopped) {
          useSoftwareMonitorSettings.setState({ next: Date.now() + delay })
          schedule()
        }
      }
    }
    schedule()
    return () => {
      stopped = true
      window.clearTimeout(timer)
    }
  }, [enabled, t])
}

import { useState } from "react"
import { useTranslation } from "react-i18next"
import { ArrowRight, HardDrive, Info, Loader2 } from "lucide-react"

import { FloatingNotice } from "@/components/common/FloatingNotice"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { formatBytes } from "@/features/extension-center/lib/acl-groups"
import { translateError, type AppErrorShape } from "@/lib/tauri/errors"
import type { ExtensionSummary, PluginDataAccounting } from "@/lib/tauri/types/extension-center"
import { cn } from "@/lib/utils"

import { selectMetadata, useResolvedLocale } from "../lib/metadata"

const GRID =
  "min-w-[42rem] grid-cols-[minmax(0,1fr)_8rem_6rem_18rem] @min-[48rem]:grid-cols-[minmax(0,1fr)_8rem_5rem_6rem_18rem]"

/**
 * Installed Panel / 已安装插件: 只做渲染.
 *
 * 一行 = 一个已安装插件：名称 | 版本（有更新时显示 已装 → 最新）| 来源 | 状态 | 打开 · 更新 · 启停 · 卸载。
 */
export function InstalledPanel({
  items,
  loading,
  marketLoading,
  error,
  busyIds,
  updates,
  repairs,
  storageById = {},
  storageErrorById = {},
  storageLoadingIds,
  onLoadStorage,
  onInspect,
  onBrowse,
  updating,
  onRefresh,
  onOpen,
  onToggleEnabled,
  onUpdate,
  onUninstall,
}: {
  items: ExtensionSummary[]
  loading: boolean
  marketLoading?: boolean
  error: AppErrorShape | null
  busyIds: string[]
  /** id → 市场上可更新到的版本。 */
  repairs: Set<string>
  storageById?: Record<string, PluginDataAccounting>
  storageErrorById?: Record<string, AppErrorShape | null>
  storageLoadingIds?: ReadonlySet<string>
  onLoadStorage?: (pluginId: string) => void
  onInspect?: (pluginId: string) => void
  onBrowse: () => void
  updates: Record<string, string>
  /** 正在 prepare 的更新（`id@version`）。 */
  updating: (id: string, version: string) => boolean
  onRefresh: () => void
  onOpen: (id: string) => void
  onToggleEnabled: (item: ExtensionSummary) => void
  onUpdate: (id: string, version: string) => void
  onUninstall: (item: ExtensionSummary) => void
}) {
  const { t } = useTranslation()
  const locale = useResolvedLocale()
  const [expandedStorageId, setExpandedStorageId] = useState<string | null>(null)

  const toggleStorage = (pluginId: string) => {
    if (expandedStorageId === pluginId) {
      setExpandedStorageId(null)
      return
    }
    setExpandedStorageId(pluginId)
    if (!storageById[pluginId]) {
      onLoadStorage?.(pluginId)
    }
  }

  if (loading && items.length === 0) {
    return (
      <div className="rounded-lg border" aria-busy="true" aria-label={t("extensionCenter.loading")}>
        <div className="bg-muted/60 h-9 border-b px-3 py-2" />
        {[0, 1, 2].map((index) => (
          <div key={index} className="flex items-center gap-4 border-t px-3 py-3">
            <div className="min-w-0 flex-1 space-y-1.5">
              <div className="bg-muted h-4 w-36 animate-pulse rounded" />
              <div className="bg-muted/70 h-3 w-24 animate-pulse rounded" />
            </div>
            <div className="bg-muted h-4 w-16 animate-pulse rounded" />
            <div className="bg-muted h-5 w-16 animate-pulse rounded" />
            <div className="bg-muted h-7 w-36 animate-pulse rounded" />
          </div>
        ))}
      </div>
    )
  }
  if (error && !items.length) {
    return (
      <div
        role="alert"
        className="border-destructive/40 bg-destructive/10 text-destructive rounded-lg border p-4 text-sm"
      >
        <p>{t("extensionCenter.loadFailed")}</p>
        <p className="mt-1 font-mono text-xs break-all opacity-90">
          [{error.code}] {translateError(t, error)}
        </p>
        <Button variant="outline" size="sm" className="mt-2" onClick={onRefresh}>
          {t("extensionCenter.retry")}
        </Button>
      </div>
    )
  }
  if (items.length === 0) {
    return (
      <div className="rounded-lg border border-dashed p-8 text-center">
        <p className="text-sm font-medium">{t("extensionCenter.empty")}</p>
        <p className="text-muted-foreground mt-1 text-xs">{t("extensionCenter.emptyHint")}</p>
        <Button className="mt-3" onClick={onBrowse}>
          {t("extensionCenter.tabMarket")}
        </Button>
      </div>
    )
  }

  return (
    <div className="@container max-h-full overflow-auto rounded-lg border">
      {error && (
        <FloatingNotice>
          <p role="alert" className="text-destructive text-xs">
            {t("extensionCenter.loadFailed")} · {translateError(t, error)}
          </p>
          <Button variant="outline" size="sm" onClick={onRefresh}>
            {t("extensionCenter.retry")}
          </Button>
        </FloatingNotice>
      )}
      <div
        className={cn(
          "bg-muted text-muted-foreground sticky top-0 z-10 grid items-center gap-2 px-3 py-2 text-xs font-medium",
          GRID,
        )}
      >
        <span>{t("extensionCenter.name")}</span>
        <span>{t("extensionCenter.version")}</span>
        <span className="hidden @min-[48rem]:inline">{t("extensionCenter.distributionLabel")}</span>
        <span>{t("extensionCenter.status")}</span>
        <span className="text-right">{t("extensionCenter.actions")}</span>
      </div>
      {items.map((item) => {
        const busy = loading || Boolean(error) || busyIds.length > 0
        const target = updates[item.id]
        const preparing = updating(item.id, target ?? item.version)
        const displayName = selectMetadata(
          locale,
          { zh: item.displayZh, en: item.displayEn },
          item.id,
        )
        const storageExpanded = expandedStorageId === item.id
        const storage = storageById[item.id]
        const storageErr = storageErrorById[item.id]
        const storageLoading = Boolean(storageLoadingIds?.has(item.id))

        return (
          <div key={item.id} className="border-t">
            <div
              className={cn(
                "hover:bg-muted/35 grid items-center gap-2 px-3 py-2.5 transition-colors motion-reduce:transition-none",
                GRID,
              )}
            >
              <div className="min-w-0">
                <div className="flex items-center gap-1">
                  {onInspect ? (
                    <button
                      type="button"
                      onClick={() => onInspect(item.id)}
                      className="focus-visible:ring-ring hover:text-primary truncate rounded text-left text-sm font-medium transition-colors focus-visible:ring-2 motion-reduce:transition-none"
                      title={displayName}
                    >
                      {displayName}
                    </button>
                  ) : (
                    <p className="truncate text-sm font-medium" title={displayName}>
                      {displayName}
                    </p>
                  )}
                  {onInspect && (
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon-sm"
                      className="text-muted-foreground hover:text-foreground size-6 shrink-0"
                      aria-label={t("extensionCenter.detail.openDetails")}
                      title={t("extensionCenter.detail.openDetails")}
                      onClick={() => onInspect(item.id)}
                    >
                      <Info size={12} />
                    </Button>
                  )}
                  {onLoadStorage && (
                    <Button
                      type="button"
                      variant={storageExpanded ? "secondary" : "ghost"}
                      size="icon-sm"
                      className="text-muted-foreground hover:text-foreground size-6 shrink-0"
                      aria-label={t("extensionCenter.storage.toggle")}
                      title={t("extensionCenter.storage.toggle")}
                      aria-expanded={storageExpanded}
                      onClick={() => toggleStorage(item.id)}
                    >
                      <HardDrive size={12} />
                    </Button>
                  )}
                </div>
                <p className="text-muted-foreground truncate font-mono text-[11px]" title={item.id}>
                  {item.id}
                </p>
              </div>
              <span className="inline-flex items-center gap-1 font-mono text-xs tabular-nums">
                {target ? (
                  <>
                    <span className="text-muted-foreground">{item.version}</span>
                    <ArrowRight size={11} className="text-muted-foreground" aria-hidden />
                    <span className="text-primary font-semibold">{target}</span>
                  </>
                ) : (
                  item.version
                )}
              </span>
              <Badge variant="outline" className="hidden @min-[48rem]:inline-flex">
                {item.distribution === "bundled"
                  ? t("extensionCenter.distribution.bundled")
                  : t("extensionCenter.distribution.market")}
              </Badge>
              <div className="flex flex-col items-start gap-1">
                {item.revoked ? (
                  <Badge variant="destructive">{t("extensionCenter.market.revoked")}</Badge>
                ) : (
                  <Badge
                    variant="outline"
                    className={cn(
                      item.enabled
                        ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
                        : "border-amber-500/35 bg-amber-500/10 text-amber-700 dark:text-amber-300",
                    )}
                  >
                    {item.enabled ? t("extensionCenter.enabled") : t("extensionCenter.disabled")}
                  </Badge>
                )}
                {!item.compatible && (
                  <Badge variant="destructive">{t("extensionCenter.incompatible")}</Badge>
                )}
              </div>
              <div className="flex justify-end gap-1 [&_button]:px-2">
                {target && (
                  <Button
                    size="sm"
                    aria-busy={preparing}
                    disabled={busy || preparing || marketLoading}
                    onClick={() => onUpdate(item.id, target)}
                  >
                    {t("extensionCenter.market.update")}
                  </Button>
                )}
                <Button
                  size="sm"
                  variant="outline"
                  disabled={busy || !item.enabled || !item.compatible || Boolean(item.revoked)}
                  onClick={() => onOpen(item.id)}
                >
                  {t("extensionCenter.open")}
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={busy || item.revoked}
                  onClick={() => onToggleEnabled(item)}
                >
                  {item.enabled ? t("extensionCenter.disable") : t("extensionCenter.enable")}
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                  disabled={busy}
                  onClick={() => onUninstall(item)}
                >
                  {t("extensionCenter.uninstall")}
                </Button>
                {!target && repairs.has(item.id) && (
                  <Button
                    variant="outline"
                    size="sm"
                    aria-busy={preparing}
                    disabled={busy || preparing || marketLoading}
                    onClick={() => onUpdate(item.id, item.version)}
                  >
                    {t("extensionCenter.market.reinstall")}
                  </Button>
                )}
              </div>
            </div>

            {storageExpanded && (
              <div className="bg-muted/30 border-t px-3 py-2 text-xs">
                {storageLoading ? (
                  <span className="text-muted-foreground inline-flex items-center gap-1.5">
                    <Loader2 size={12} className="animate-spin" />
                    {t("extensionCenter.storage.loading")}
                  </span>
                ) : storageErr ? (
                  <div className="text-destructive flex items-center justify-between gap-2">
                    <span>
                      {translateError(t, storageErr, t("extensionCenter.storage.failed"))}
                    </span>
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      className="h-6 px-2 text-xs"
                      onClick={() => onLoadStorage?.(item.id)}
                    >
                      {t("extensionCenter.retry")}
                    </Button>
                  </div>
                ) : storage ? (
                  <div className="text-muted-foreground flex flex-wrap items-center gap-x-4 gap-y-1 font-mono tabular-nums">
                    <span>
                      {t("extensionCenter.storage.code")}: {formatBytes(storage.codeBytes, locale)}
                    </span>
                    <span>
                      {t("extensionCenter.storage.config")}:{" "}
                      {formatBytes(storage.configBytes, locale)}
                    </span>
                    <span>
                      {t("extensionCenter.storage.userData")}:{" "}
                      {formatBytes(storage.userDataBytes, locale)}
                    </span>
                    <span>
                      {t("extensionCenter.storage.cache")}:{" "}
                      {formatBytes(storage.cacheBytes, locale)}
                    </span>
                    <span>
                      {t("extensionCenter.storage.sharedRuntime")}:{" "}
                      {formatBytes(storage.sharedRuntimeBytes, locale)}
                    </span>
                    <span className="text-foreground font-medium">
                      {t("extensionCenter.storage.total")}:{" "}
                      {formatBytes(
                        storage.codeBytes +
                          storage.configBytes +
                          storage.userDataBytes +
                          storage.cacheBytes +
                          storage.sharedRuntimeBytes,
                        locale,
                      )}
                    </span>
                  </div>
                ) : null}
              </div>
            )}
          </div>
        )
      })}
    </div>
  )
}

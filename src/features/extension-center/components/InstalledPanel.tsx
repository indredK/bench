import { FloatingNotice } from "@/components/common/FloatingNotice"
/**
 * Installed Panel / 已安装插件: 只做渲染.
 *
 * 一行 = 一个已安装插件：名称 | 版本（有更新时显示 已装 → 最新）| 来源 | 状态 | 打开 · 更新 · 启停 · 卸载。
 */
import { useTranslation } from "react-i18next"
import { ArrowRight, Loader2 } from "lucide-react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import type { ExtensionSummary } from "@/lib/tauri/types/extension-center"
import type { AppErrorShape } from "@/lib/tauri/errors"

import { selectMetadata, useResolvedLocale } from "../lib/metadata"

const GRID =
  "min-w-[42rem] grid-cols-[minmax(0,1fr)_8rem_6rem_18rem] @min-[48rem]:grid-cols-[minmax(0,1fr)_8rem_5rem_6rem_18rem]"

export function InstalledPanel({
  items,
  loading,
  marketLoading,
  error,
  busyIds,
  updates,
  repairs,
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

  if (loading && items.length === 0) {
    return (
      <div className="text-muted-foreground flex items-center gap-2 py-12 text-sm">
        <Loader2 size={16} className="animate-spin" />
        {t("extensionCenter.loading")}
      </div>
    )
  }
  if (error && !items.length) {
    return (
      <div className="rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-700">
        <p>{t("extensionCenter.loadFailed")}</p>
        <p className="mt-1 font-mono text-xs opacity-80">
          [{error.code}] {error.message}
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
            {t("extensionCenter.loadFailed")} · {error.message}
          </p>
          <Button variant="outline" size="sm" onClick={onRefresh}>
            {t("extensionCenter.retry")}
          </Button>
        </FloatingNotice>
      )}
      <div
        className={`bg-muted text-muted-foreground sticky top-0 z-10 grid ${GRID} items-center gap-2 px-3 py-2 text-xs font-medium`}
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
        return (
          <div key={item.id} className={`grid ${GRID} items-center gap-2 border-t px-3 py-2.5`}>
            <div className="min-w-0">
              <p className="truncate text-sm font-medium">
                {selectMetadata(locale, { zh: item.displayZh, en: item.displayEn }, item.id)}
              </p>
              <p className="text-muted-foreground truncate text-xs">{item.id}</p>
            </div>
            <span className="inline-flex items-center gap-1 font-mono text-xs">
              {target ? (
                <>
                  <span className="text-muted-foreground">{item.version}</span>
                  <ArrowRight size={11} className="text-muted-foreground" aria-hidden />
                  <span className="font-semibold">{target}</span>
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
              <Badge
                variant="outline"
                className={
                  item.enabled
                    ? "border-green-300 text-green-700 dark:text-green-300"
                    : "border-amber-300 text-amber-700 dark:text-amber-300"
                }
              >
                {item.revoked
                  ? t("extensionCenter.market.revoked")
                  : item.enabled
                    ? t("extensionCenter.enabled")
                    : t("extensionCenter.disabled")}
              </Badge>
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
                disabled={busy || !item.enabled || !item.compatible}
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
        )
      })}
    </div>
  )
}

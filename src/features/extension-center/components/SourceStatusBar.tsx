import { useTranslation } from "react-i18next"
import { ArrowDownToLine, CloudOff, Loader2, RefreshCw } from "lucide-react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { translateError, type AppErrorShape } from "@/lib/tauri/errors"
import type { SourceSummary } from "@/lib/tauri/types/extension-center"
import { cn } from "@/lib/utils"

export type InstalledStatusFilter = "all" | "enabled" | "disabled" | "updates" | "revoked"
export type MarketStatusFilter = "all" | "notInstalled" | "installed" | "updates" | "new"

export interface StatusChipItem<T extends string> {
  id: T
  label: string
  count: number
}

interface SourceStatusBarProps<T extends string> {
  chips: StatusChipItem<T>[]
  activeChip: T
  onSelectChip: (chip: T) => void
  updateCount: number
  onUpdateAll?: () => void
  updateAllDisabled?: boolean
  checkedAt: number | null
  locale: string
  fromCache: boolean
  cachedAtUnix: number | null
  cacheStale: boolean
  offlineErrorCode: string | null
  readOnly: boolean
  missingVerificationKey: boolean
  refreshRecordFailed: boolean
  marketError: AppErrorShape | null
  marketLoading: boolean
  activeSourceSummary?: SourceSummary
  onRefresh: () => void
}

export function SourceStatusBar<T extends string>({
  chips,
  activeChip,
  onSelectChip,
  updateCount,
  onUpdateAll,
  updateAllDisabled,
  checkedAt,
  locale,
  fromCache,
  cachedAtUnix,
  cacheStale,
  offlineErrorCode,
  readOnly,
  missingVerificationKey,
  refreshRecordFailed,
  marketError,
  marketLoading,
  activeSourceSummary,
  onRefresh,
}: SourceStatusBarProps<T>) {
  const { t } = useTranslation()

  const dotClass = marketError
    ? "bg-destructive"
    : fromCache || readOnly
      ? "bg-amber-500"
      : "bg-emerald-500"

  const statusText = marketError
    ? t("extensionCenter.sourceBar.error")
    : fromCache
      ? cacheStale
        ? t("extensionCenter.sourceBar.staleCache")
        : t("extensionCenter.sourceBar.offlineCache")
      : readOnly
        ? t("extensionCenter.sourceBar.readOnly")
        : t("extensionCenter.sourceBar.live")

  return (
    <div className="flex shrink-0 flex-col gap-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div
          role="group"
          aria-label={t("extensionCenter.status")}
          className="flex flex-wrap items-center gap-1"
        >
          {chips.map((chip) => {
            const active = chip.id === activeChip
            return (
              <button
                key={chip.id}
                type="button"
                aria-pressed={active}
                onClick={() => onSelectChip(chip.id)}
                className={cn(
                  "inline-flex h-7 items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium transition-colors motion-reduce:transition-none",
                  active
                    ? "border-primary/40 bg-primary/10 text-primary"
                    : "border-border/80 bg-background/60 text-muted-foreground hover:bg-muted/60 hover:text-foreground",
                )}
              >
                {chip.label}
                <span
                  className={cn(
                    "font-mono text-[10px] tabular-nums",
                    active ? "text-primary/80" : "text-muted-foreground/80",
                  )}
                >
                  {chip.count}
                </span>
              </button>
            )
          })}
        </div>

        <div className="ml-auto flex flex-wrap items-center gap-2">
          {updateCount > 0 && onUpdateAll && !readOnly && (
            <Button
              type="button"
              size="sm"
              className="h-7 px-2.5 text-xs"
              disabled={updateAllDisabled}
              onClick={onUpdateAll}
            >
              <ArrowDownToLine size={13} />
              {t("extensionCenter.batchUpdate.button", { count: updateCount })}
            </Button>
          )}

          {checkedAt && (
            <div
              role="status"
              className="bg-muted/40 border-border/70 text-muted-foreground inline-flex max-w-full flex-wrap items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px]"
            >
              <span aria-hidden className={cn("size-1.5 shrink-0 rounded-full", dotClass)} />
              <span className="text-foreground font-medium">{statusText}</span>
              <span>·</span>
              <span className="tabular-nums">
                {t("extensionCenter.market.lastChecked", {
                  time: new Date(checkedAt).toLocaleString(locale),
                })}
              </span>
              {activeSourceSummary && (
                <span>
                  · {t(`extensionCenter.vault.adapter.${activeSourceSummary.adapterKind}`)}
                </span>
              )}
              {refreshRecordFailed && !marketError && (
                <span className="text-destructive">
                  · {t("extensionCenter.market.refreshRecordFailed")}
                </span>
              )}
              {activeSourceSummary?.lastError && !marketError && (
                <span className="text-destructive">
                  ·{" "}
                  {t("extensionCenter.vault.sourceLastError", {
                    error: activeSourceSummary.lastError,
                  })}
                </span>
              )}
              {readOnly && !fromCache && (
                <span>
                  ·{" "}
                  {missingVerificationKey && !marketError
                    ? t("extensionCenter.vault.noProbeKey")
                    : t("extensionCenter.market.snapshotOnly")}
                </span>
              )}
            </div>
          )}
        </div>
      </div>

      {fromCache && (
        <div
          role="status"
          className="flex flex-wrap items-center gap-2.5 rounded-lg border border-amber-500/35 bg-amber-500/10 px-3 py-2 text-xs text-amber-950 dark:text-amber-200"
        >
          <CloudOff size={15} className="shrink-0 text-amber-600 dark:text-amber-400" />
          <div className="min-w-0 flex-1 space-y-0.5">
            <div className="flex flex-wrap items-center gap-1.5 font-medium">
              <span>{t("extensionCenter.sourceBar.offlineBannerTitle")}</span>
              {cachedAtUnix && (
                <Badge
                  variant="outline"
                  className="border-amber-500/40 bg-amber-500/10 text-[10px] text-amber-900 dark:text-amber-200"
                >
                  {t("extensionCenter.sourceBar.cachedAt", {
                    time: new Date(cachedAtUnix * 1000).toLocaleString(locale),
                  })}
                </Badge>
              )}
              {cacheStale && (
                <Badge
                  variant="outline"
                  className="border-destructive/40 bg-destructive/10 text-destructive text-[10px]"
                >
                  {t("extensionCenter.sourceBar.staleCache")}
                </Badge>
              )}
            </div>
            <p className="text-[11px] [overflow-wrap:anywhere] opacity-90">
              {t("extensionCenter.sourceBar.offlineBannerDesc")}
              {offlineErrorCode
                ? ` (${translateError(t, { code: offlineErrorCode, message: offlineErrorCode })})`
                : ""}
            </p>
          </div>
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-7 shrink-0 px-2.5 text-xs"
            disabled={marketLoading}
            onClick={onRefresh}
          >
            {marketLoading ? (
              <Loader2 size={12} className="animate-spin" />
            ) : (
              <RefreshCw size={12} />
            )}
            {t("extensionCenter.sourceBar.refreshNow")}
          </Button>
        </div>
      )}
    </div>
  )
}

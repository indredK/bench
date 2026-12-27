/**
 * Market Panel / 插件市场: 只做渲染.
 *
 * 官方插件目录（plugin-market 仓库的静态 registry）：一行 = 一个插件，
 * 名称/说明 | 最新版本（已装 → 最新）| 状态 | 安装 · 更新。
 * 安装走「prepare 校验 → 信任披露 → commit」两段，这里只触发 prepare。
 */
import { discoveryFields, platformNames } from "../lib/discovery"
import { useRef, useState, useLayoutEffect, type ReactNode } from "react"
import { useVirtualizer, type VirtualItem } from "@tanstack/react-virtual"
import { useTranslation } from "react-i18next"
import { ArrowRight, Info, Puzzle, Star } from "lucide-react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"
import type {
  ExtensionSummary,
  MarketExtensionSummary,
  MarketListing,
  RevokedHit,
} from "@/lib/tauri/types/extension-center"
import { translateError, type AppErrorShape } from "@/lib/tauri/errors"

import { selectMetadata, useResolvedLocale } from "../lib/metadata"
import { latestInstallable, marketAction } from "../lib/versions"

type ScrollPosition = { top: number; end?: boolean; measurements?: VirtualItem[] }

const GRID = "grid-cols-[minmax(0,1fr)_9rem_7rem_15rem] min-w-[43rem]"

export function MarketPanel({
  scroll,
  favorites,
  unreadIds,
  listing,
  loading,
  error,
  busyIds,
  installedVersions,
  installed,
  onOpen,
  onUninstall,
  onInspect,
  onToggleFavorite,
  onView,
  readOnly,
  blocked,
  onRefresh,
  onInstall,
}: {
  scroll: ScrollPosition
  favorites: ReadonlySet<string>
  unreadIds: ReadonlySet<string>
  listing: MarketListing | null
  loading: boolean
  error: AppErrorShape | null
  busyIds: string[]
  /** 本地已装插件的版本（id → version），用来显示「已装 → 最新」。 */
  installed: ExtensionSummary[]
  onOpen: (id: string) => void
  onUninstall: (item: ExtensionSummary) => void
  onInspect?: (id: string) => void
  onToggleFavorite: (id: string) => void
  onView: (id: string) => void
  readOnly: boolean
  blocked: boolean
  installedVersions: Record<string, string>
  onRefresh: () => void
  onInstall: (extensionId: string, version: string) => void
}) {
  const { t } = useTranslation()
  const locale = useResolvedLocale()

  const byId = new Map(installed.map((item) => [item.id, item]))
  const revokedById = new Map<string, RevokedHit>(
    (listing?.revokedHits ?? []).map((hit) => [hit.id, hit]),
  )

  if (loading && listing === null && !error) {
    return (
      <div className="rounded-lg border" aria-busy="true" aria-label={t("extensionCenter.loading")}>
        <div className="bg-muted/60 h-9 border-b px-4 py-2" />
        {[0, 1, 2, 3].map((index) => (
          <div key={index} className="flex items-center gap-4 border-t px-4 py-3">
            <div className="min-w-0 flex-1 space-y-1.5">
              <div className="bg-muted h-4 w-40 animate-pulse rounded" />
              <div className="bg-muted/70 h-3 w-64 animate-pulse rounded" />
            </div>
            <div className="bg-muted h-4 w-16 animate-pulse rounded" />
            <div className="bg-muted h-5 w-20 animate-pulse rounded" />
            <div className="bg-muted h-7 w-28 animate-pulse rounded" />
          </div>
        ))}
      </div>
    )
  }

  if (error && listing === null) {
    return (
      <div
        role="alert"
        className="border-destructive/40 bg-destructive/10 text-destructive rounded-lg border p-4 text-sm"
      >
        <p>{t("extensionCenter.market.loadFailed")}</p>
        <p className="mt-1 font-mono text-xs break-all opacity-90">
          [{error.code}] {translateError(t, error)}
        </p>
        <Button variant="outline" size="sm" className="mt-2" onClick={onRefresh}>
          {t("extensionCenter.retry")}
        </Button>
      </div>
    )
  }

  const extensions = listing?.extensions ?? []

  return (
    <div className="flex h-full min-h-0 flex-col gap-2">
      {error && (
        <div className="flex shrink-0 items-center gap-3 rounded-md border border-amber-400/50 bg-amber-500/5 px-3 py-2">
          <p role="status" className="min-w-0 flex-1 text-xs [overflow-wrap:anywhere]">
            {t("extensionCenter.market.refreshFailed")} · {translateError(t, error)}
          </p>
          <Button variant="outline" size="sm" disabled={loading} onClick={onRefresh}>
            {t("extensionCenter.retry")}
          </Button>
        </div>
      )}
      {!!listing?.revokedHits.length && (
        <div
          role="alert"
          className="text-destructive border-destructive/40 max-h-24 shrink-0 overflow-auto rounded-lg border p-3 text-sm [overflow-wrap:anywhere]"
        >
          <p className="font-semibold">{t("extensionCenter.market.revokedBanner")}</p>
          <ul className="mt-1 list-inside list-disc text-xs">
            {listing.revokedHits.map((hit) => (
              <li key={hit.id}>
                {hit.id} @ {hit.version} — {hit.reason}
              </li>
            ))}
          </ul>
        </div>
      )}

      {extensions.length === 0 ? (
        <div className="text-muted-foreground flex flex-col items-center gap-2 rounded-xl border border-dashed py-10 text-center">
          <Puzzle size={28} className="opacity-40" />
          <p className="text-sm">{t("extensionCenter.market.empty")}</p>
        </div>
      ) : (
        <MarketRows entries={extensions} scroll={scroll}>
          {(entry) => (
            <MarketRow
              key={entry.id}
              entry={entry}
              locale={locale}
              revoked={revokedById.get(entry.id)}
              installedVersion={installedVersions[entry.id]}
              local={byId.get(entry.id)}
              favorite={favorites.has(entry.id)}
              onToggleFavorite={onToggleFavorite}
              onView={onView}
              unread={unreadIds.has(entry.id)}
              onOpen={onOpen}
              onUninstall={onUninstall}
              onInspect={onInspect}
              readOnly={readOnly}
              blocked={blocked}
              busy={entry.versions.some((version) =>
                busyIds.includes(`${entry.id}@${version.version}`),
              )}
              onInstall={onInstall}
            />
          )}
        </MarketRows>
      )}
    </div>
  )
}

function MarketRows({
  entries,
  scroll,
  children,
}: {
  entries: MarketExtensionSummary[]
  scroll: ScrollPosition
  children: (entry: MarketExtensionSummary) => ReactNode
}) {
  const { t } = useTranslation()
  const container = useRef<HTMLDivElement>(null)
  const virtual = useVirtualizer({
    count: entries.length,
    getItemKey: (index) => entries[index].id,
    getScrollElement: () => container.current,
    estimateSize: () => 65,
    initialMeasurementsCache: scroll.measurements,
    scrollPaddingStart: 32,
    initialOffset: () => scroll.top,
    initialRect: { width: 960, height: 600 },
    overscan: 6,
  })
  useLayoutEffect(() => {
    if (scroll.end) virtual.scrollToEnd()
    else if (container.current) container.current.scrollTop = scroll.top
    return () => {
      scroll.measurements = virtual.takeSnapshot()
    }
  }, [scroll, virtual])
  return (
    <div
      ref={container}
      data-market-scroll
      className="min-h-0 overflow-auto rounded-lg border"
      onScroll={(event) => {
        const { scrollTop, scrollHeight, clientHeight } = event.currentTarget
        scroll.top = scrollTop
        scroll.end = scrollTop > 0 && scrollHeight - clientHeight - scrollTop <= 1
      }}
      onKeyDown={(event) => {
        const target = event.target as HTMLElement
        const row = target.closest<HTMLElement>("[data-index]")
        if (!row || !target.matches("button[aria-expanded]")) return
        const from = Number(row.dataset.index)
        const to =
          event.key === "Home"
            ? 0
            : event.key === "End"
              ? entries.length - 1
              : event.key === "ArrowDown"
                ? from + 1
                : event.key === "ArrowUp"
                  ? from - 1
                  : null
        if (to == null || to < 0 || to >= entries.length) return
        event.preventDefault()
        virtual.scrollToIndex(to, { align: "auto" })
        requestAnimationFrame(() =>
          container.current
            ?.querySelector<HTMLButtonElement>(`[data-index="${to}"] button[aria-expanded]`)
            ?.focus({ preventScroll: true }),
        )
      }}
    >
      <div
        className={cn(
          "bg-muted text-muted-foreground sticky top-0 z-10 grid items-center gap-3 px-4 py-2 text-xs font-medium",
          GRID,
        )}
      >
        <span>{t("extensionCenter.name")}</span>
        <span>{t("extensionCenter.market.latest")}</span>
        <span>{t("extensionCenter.status")}</span>
        <span className="text-right">{t("extensionCenter.actions")}</span>
      </div>
      <div
        role="list"
        className="relative min-w-[43rem]"
        style={{ height: virtual.getTotalSize() }}
      >
        {virtual.getVirtualItems().map((row) => (
          <div
            key={row.key}
            role="listitem"
            aria-posinset={row.index + 1}
            aria-setsize={entries.length}
            ref={virtual.measureElement}
            data-index={row.index}
            className="absolute inset-x-0 top-0"
            style={{ transform: `translateY(${row.start}px)` }}
          >
            {children(entries[row.index])}
          </div>
        ))}
      </div>
    </div>
  )
}

function MarketRow({
  favorite,
  unread,
  entry,
  locale,
  revoked,
  installedVersion,
  local,
  onOpen,
  onUninstall,
  onInspect,
  onToggleFavorite,
  onView,
  readOnly,
  blocked,
  busy,
  onInstall,
}: {
  favorite: boolean
  unread: boolean
  entry: MarketExtensionSummary
  locale: string
  revoked: RevokedHit | undefined
  local: ExtensionSummary | undefined
  onOpen: (id: string) => void
  onUninstall: (item: ExtensionSummary) => void
  onInspect?: (id: string) => void
  onToggleFavorite: (id: string) => void
  onView: (id: string) => void
  readOnly: boolean
  blocked: boolean
  installedVersion: string | undefined
  busy: boolean
  onInstall: (extensionId: string, version: string) => void
}) {
  const { t } = useTranslation()
  const [expanded, setExpanded] = useState(false)
  const latest = latestInstallable(entry)
  const description = selectMetadata(locale, { zh: entry.descriptionZh, en: entry.descriptionEn })
  const name = selectMetadata(locale, { zh: entry.displayZh, en: entry.displayEn }, entry.id)
  const favoriteLabel = t("extensionCenter.market.favorite", { name })
  const action = revoked ? null : marketAction(entry, installedVersion)
  const detail = [entry.id, entry.publisherName].filter(Boolean).join(" · ")

  return (
    <div
      className={cn(
        "hover:bg-muted/35 grid items-center gap-3 border-t px-4 py-2.5 transition-colors motion-reduce:transition-none",
        GRID,
      )}
    >
      <div className="min-w-0">
        <div className="flex items-center gap-1">
          <Button
            type="button"
            size="icon-sm"
            variant="ghost"
            title={favoriteLabel}
            aria-label={favoriteLabel}
            aria-pressed={favorite}
            onClick={() => onToggleFavorite(entry.id)}
          >
            <Star aria-hidden className={favorite ? "fill-current text-amber-500" : ""} />
          </Button>
          <button
            type="button"
            className="focus-visible:ring-ring flex min-w-0 flex-1 items-center gap-2 rounded text-left text-sm font-medium focus-visible:ring-2"
            aria-expanded={expanded}
            onClick={() => {
              if (!expanded) onView(entry.id)
              setExpanded(!expanded)
            }}
          >
            <span className="truncate" title={name}>
              {name}
            </span>
            {unread && <Badge variant="secondary">{t("extensionCenter.market.newPlugin")}</Badge>}
          </button>
          {onInspect && (
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              className="text-muted-foreground hover:text-foreground size-6 shrink-0"
              aria-label={t("extensionCenter.detail.openDetails")}
              title={t("extensionCenter.detail.openDetails")}
              onClick={() => {
                onView(entry.id)
                onInspect(entry.id)
              }}
            >
              <Info size={12} />
            </Button>
          )}
        </div>
        <p
          className={
            expanded
              ? "text-muted-foreground text-xs break-words"
              : "text-muted-foreground truncate text-xs"
          }
          title={description || detail}
        >
          {description || detail}
        </p>
        {expanded && <p className="text-muted-foreground text-xs break-all">{detail}</p>}
        {expanded && entry.discovery && (
          <div className="text-muted-foreground text-xs break-words">
            <p>
              {entry.discovery.version} · {platformNames(entry.discovery.platforms)}
            </p>
            <p>{discoveryFields(entry).join(" · ")}</p>
          </div>
        )}
        {revoked ? (
          <p className="text-destructive truncate text-xs" title={revoked.reason}>
            {t("extensionCenter.market.revokedNote").replace("{reason}", revoked.reason)}
          </p>
        ) : null}
      </div>
      <span className="inline-flex items-center gap-1 font-mono text-xs">
        {action === "update" && latest && installedVersion ? (
          <>
            <span className="text-muted-foreground">{installedVersion}</span>
            <ArrowRight size={11} className="text-muted-foreground" aria-hidden />
            <span className="font-semibold">{latest.version}</span>
          </>
        ) : (
          (installedVersion ?? latest?.version ?? "—")
        )}
      </span>
      <div className="flex flex-col items-start gap-1">
        {entry.claimRequired ? (
          <Badge variant="outline">{t("extensionCenter.market.unbound")}</Badge>
        ) : action === "update" ? (
          <Badge
            variant="outline"
            className="border-blue-500/35 bg-blue-500/10 text-blue-700 dark:text-blue-300"
          >
            {t("extensionCenter.market.updateAvailable")}
          </Badge>
        ) : installedVersion ? (
          <Badge variant="secondary">{t("extensionCenter.market.installed")}</Badge>
        ) : (
          <span className="text-muted-foreground text-xs">
            {t("extensionCenter.market.notInstalled")}
          </span>
        )}
        {latest?.platformUnsupported && (
          <p className="text-destructive text-xs break-words">
            {t("errors.MARKET_PLATFORM_UNSUPPORTED")}
          </p>
        )}
        {latest?.compatible &&
          !latest.platformUnsupported &&
          latest.runtimeUnavailable &&
          !readOnly && (
            <p className="text-destructive text-xs break-words">
              {t("extensionCenter.market.runtimeUnavailable")}
            </p>
          )}
        {latest && !latest.compatible ? (
          <Badge variant="destructive">
            {t("extensionCenter.market.requiresBench").replace("{range}", latest.enginesBench)}
          </Badge>
        ) : null}
      </div>
      <div className="flex justify-end gap-1 [&_button]:px-2">
        {local?.enabled && local.compatible && !revoked && (
          <Button variant="outline" size="sm" disabled={blocked} onClick={() => onOpen(local.id)}>
            {t("extensionCenter.open")}
          </Button>
        )}
        {local && (
          <Button
            className="text-destructive"
            size="sm"
            variant="ghost"
            disabled={blocked}
            onClick={() => onUninstall(local)}
          >
            {t("extensionCenter.uninstall")}
          </Button>
        )}
        {latest && action && (
          <Button
            variant={action === "reinstall" ? "outline" : "default"}
            size="sm"
            aria-busy={busy}
            disabled={blocked || busy || readOnly}
            onClick={() => {
              onView(entry.id)
              onInstall(entry.id, latest.version)
            }}
          >
            {entry.claimRequired
              ? t("extensionCenter.market.reviewSource")
              : action === "update"
                ? t("extensionCenter.market.update")
                : action === "reinstall"
                  ? t("extensionCenter.market.reinstall")
                  : t("extensionCenter.market.install")}
          </Button>
        )}
        {!latest && <Badge variant="outline">{t("extensionCenter.market.yanked")}</Badge>}
      </div>
    </div>
  )
}

import { CatalogToolbar, CatalogEmpty, useCatalogFilter } from "@/components/common/CatalogToolbar"
import { FloatingNotice } from "@/components/common/FloatingNotice"
/**
 * Extension Center / 插件中心: 只管 Bench 插件的生命周期（安装 · 更新 · 启停 · 卸载 · 诊断 · 私有源解锁 · 主面板内嵌运行）.
 *
 * 浏览器扩展 / MCP / 原生应用属于「跨端接入」模块，不在这里。
 */
import { useCallback, useEffect, useMemo, useState } from "react"
import { useTranslation } from "react-i18next"
import {
  Activity,
  ArrowUpDown,
  Cpu,
  History,
  KeyRound,
  Loader2,
  Lock,
  PackageCheck,
  RefreshCw,
  ShieldCheck,
  Star,
  Store,
} from "lucide-react"

import { DestructiveConfirmDialog } from "@/components/common/DestructiveConfirmDialog"
import { PageBody, PageHeader, PageShell, PageTabs } from "@/components/layout/PageHeader"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Button } from "@/components/ui/button"
import { useExtensionCenterController } from "@/features/extension-center/hooks/useExtensionCenterController"
import { useMarketController } from "@/features/extension-center/hooks/useMarketController"
import { usePrivateVaultController } from "@/features/extension-center/hooks/usePrivateVaultController"
import { selectMetadata, useResolvedLocale } from "@/features/extension-center/lib/metadata"
import { discoveryFields, platformNames } from "./lib/discovery"
import { selectCollection } from "./lib/collection"
import {
  compareVersions,
  findAvailableUpdates,
  latestInstallable,
  marketAction,
} from "@/features/extension-center/lib/versions"
import {
  BatchUpdateDialog,
  type BatchUpdateItem,
} from "@/features/extension-center/components/BatchUpdateDialog"
import { DiagnosticsPanel } from "@/features/extension-center/components/DiagnosticsPanel"
import { EmbeddedExtensionStage } from "@/features/extension-center/components/EmbeddedExtensionStage"
import { EncryptedAndTasksPanel } from "@/features/extension-center/components/EncryptedAndTasksPanel"
import { InstallConfirmDialog } from "@/features/extension-center/components/InstallConfirmDialog"
import { InstalledPanel } from "@/features/extension-center/components/InstalledPanel"
import { MarketPanel } from "@/features/extension-center/components/MarketPanel"
import { PluginDetailSheet } from "@/features/extension-center/components/PluginDetailSheet"
import {
  PrivateVaultLockScreen,
  PrivateVaultSettingsDialog,
} from "@/features/extension-center/components/PrivateVaultGate"
import { RuntimeManager } from "@/features/extension-center/components/RuntimeManager"
import {
  SourceStatusBar,
  type InstalledStatusFilter,
  type MarketStatusFilter,
} from "@/features/extension-center/components/SourceStatusBar"
import type { ExtensionSummary } from "@/lib/tauri/types/extension-center"
import { cn } from "@/lib/utils"

type TabKey = "runtime" | "installed" | "market" | "encrypted" | "diagnostics"
type SortKey = "default" | "name" | "status" | "version"

export default function ExtensionCenterPage() {
  const { t } = useTranslation()
  const locale = useResolvedLocale()
  const vault = usePrivateVaultController()
  const {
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
  } = useExtensionCenterController()
  const {
    marketListing,
    marketLoading,
    marketError,
    refreshMarket,
    prepareInstall,
    pendingPreview,
    committing,
    confirmInstall,
    cancelInstall,
    prepareBatchItem,
    commitBatchItem,
    cancelBatchPreview,
    checkedAt,
    fromCache,
    cachedAtUnix,
    cacheStale,
    offlineErrorCode,
    collection,
    collectionView,
    recordOpened,
    setCollectionView,
    toggleFavorite,
    markViewed,
    unreadMarketIds,
    readOnly,
  } = useMarketController(vault.loading ? undefined : (vault.status?.marketScope ?? null))
  const [uninstallTarget, setUninstallTarget] = useState<ExtensionSummary | null>(null)
  const [tab, setTab] = useState<TabKey>("installed")
  const [vaultSettingsOpen, setVaultSettingsOpen] = useState(false)
  const [batchUpdateOpen, setBatchUpdateOpen] = useState(false)
  const [detailPluginId, setDetailPluginId] = useState<string | null>(null)
  const [installedFilter, setInstalledFilter] = useState<InstalledStatusFilter>("all")
  const [marketFilter, setMarketFilter] = useState<MarketStatusFilter>("all")
  const [sortBy, setSortBy] = useState<SortKey>("default")
  const [openEmbeddedIds, setOpenEmbeddedIds] = useState<string[]>([])
  const [activeEmbeddedId, setActiveEmbeddedId] = useState<string | null>(null)
  const [request, setRequest] = useState<{ id: string; version: string } | null>(null)

  const unlocked = Boolean(vault.status?.unlocked)
  const marketScope = vault.status?.marketScope ?? null

  useEffect(() => {
    setInstalledFilter("all")
    setMarketFilter("all")
    setDetailPluginId(null)
    setBatchUpdateOpen(false)
  }, [marketScope])

  // 解锁后静默拉一次市场目录；锁定或离开页面时隐藏所有嵌入式子 Webview 防止遮挡主界面。
  useEffect(() => {
    if (!unlocked) {
      setRequest(null)
      setDetailPluginId(null)
      setBatchUpdateOpen(false)
      setOpenEmbeddedIds([])
      setActiveEmbeddedId(null)
      hideAllEmbedded()
    }
  }, [unlocked, hideAllEmbedded])

  useEffect(() => {
    if (!activeEmbeddedId) {
      hideAllEmbedded()
    }
  }, [activeEmbeddedId, hideAllEmbedded])

  useEffect(() => {
    return () => {
      hideAllEmbedded()
    }
  }, [hideAllEmbedded])

  const openEmbeddedTabs = useMemo(
    () =>
      openEmbeddedIds
        .map((id) => items.find((item) => item.id === id && item.enabled && !item.revoked))
        .filter((item): item is ExtensionSummary => Boolean(item)),
    [openEmbeddedIds, items],
  )

  const handleOpenInPanel = useCallback((id: string) => {
    setOpenEmbeddedIds((prev) => (prev.includes(id) ? prev : [...prev, id]))
    setActiveEmbeddedId(id)
  }, [])

  const handleCloseEmbeddedTab = useCallback(
    (id: string) => {
      closeEmbedded(id)
      setOpenEmbeddedIds((prev) => {
        const next = prev.filter((item) => item !== id)
        setActiveEmbeddedId((current) =>
          current === id ? (next[next.length - 1] ?? null) : current,
        )
        return next
      })
    },
    [closeEmbedded],
  )

  const handlePopOutEmbedded = useCallback(
    (id: string) => {
      setOpenEmbeddedIds((prev) => prev.filter((item) => item !== id))
      setActiveEmbeddedId((current) => (current === id ? null : current))
      void open(id)
    },
    [open],
  )

  const installedVersions = useMemo(
    () => Object.fromEntries(items.map((item) => [item.id, item.version])),
    [items],
  )

  const updates = useMemo(
    () => findAvailableUpdates(marketListing, installedVersions),
    [marketListing, installedVersions],
  )
  const repairs = useMemo(() => {
    const revoked = new Set(marketListing?.revokedHits.map((hit) => hit.id))
    return new Set(
      marketListing?.extensions
        .filter(
          (entry) =>
            !entry.claimRequired &&
            !revoked.has(entry.id) &&
            marketAction(entry, installedVersions[entry.id]) === "reinstall",
        )
        .map((entry) => entry.id),
    )
  }, [marketListing, installedVersions])

  const batchUpdateItems = useMemo<BatchUpdateItem[]>(
    () =>
      items
        .filter((item) => Boolean(updates[item.id]))
        .map((item) => ({
          id: item.id,
          displayName: selectMetadata(locale, { zh: item.displayZh, en: item.displayEn }, item.id),
          currentVersion: item.version,
          targetVersion: updates[item.id],
        })),
    [items, locale, updates],
  )

  const updateCount = Object.keys(updates).length
  const refreshing = marketLoading || loading
  const filter = useCatalogFilter("extensions", marketScope)
  const marketScroll = useMemo(
    () => ({ top: 0 }),
    [marketScope, filter.query, filter.updates, collectionView, marketFilter, sortBy],
  )
  const discoveryById = useMemo(
    () => new Map(marketListing?.extensions.map((entry) => [entry.id, entry] as const)),
    [marketListing],
  )

  const installedChips = useMemo(() => {
    const enabledCount = items.filter((item) => item.enabled && !item.revoked).length
    const disabledCount = items.filter((item) => !item.enabled && !item.revoked).length
    const revokedCount = items.filter((item) => Boolean(item.revoked)).length
    return [
      { id: "all" as const, label: t("extensionCenter.filters.all"), count: items.length },
      { id: "enabled" as const, label: t("extensionCenter.filters.enabled"), count: enabledCount },
      {
        id: "disabled" as const,
        label: t("extensionCenter.filters.disabled"),
        count: disabledCount,
      },
      ...(updateCount > 0
        ? [
            {
              id: "updates" as const,
              label: t("extensionCenter.filters.updates"),
              count: updateCount,
            },
          ]
        : []),
      ...(revokedCount > 0
        ? [
            {
              id: "revoked" as const,
              label: t("extensionCenter.filters.revoked"),
              count: revokedCount,
            },
          ]
        : []),
    ]
  }, [items, t, updateCount])

  const marketChips = useMemo(() => {
    const allMarket = marketListing?.extensions ?? []
    const installedInMarket = allMarket.filter((entry) =>
      Boolean(installedVersions[entry.id]),
    ).length
    const notInstalledCount = allMarket.length - installedInMarket
    return [
      { id: "all" as const, label: t("extensionCenter.filters.all"), count: allMarket.length },
      {
        id: "notInstalled" as const,
        label: t("extensionCenter.filters.notInstalled"),
        count: notInstalledCount,
      },
      {
        id: "installed" as const,
        label: t("extensionCenter.filters.installed"),
        count: installedInMarket,
      },
      ...(updateCount > 0
        ? [
            {
              id: "updates" as const,
              label: t("extensionCenter.filters.updates"),
              count: updateCount,
            },
          ]
        : []),
      ...(unreadMarketIds.size > 0
        ? [
            {
              id: "new" as const,
              label: t("extensionCenter.filters.new"),
              count: unreadMarketIds.size,
            },
          ]
        : []),
    ]
  }, [installedVersions, marketListing, t, unreadMarketIds.size, updateCount])

  const visibleItems = useMemo(() => {
    const filtered = selectCollection(items, collection, collectionView).filter((item) => {
      if (installedFilter === "enabled" && (!item.enabled || item.revoked)) return false
      if (installedFilter === "disabled" && (item.enabled || item.revoked)) return false
      if (installedFilter === "updates" && !updates[item.id]) return false
      if (installedFilter === "revoked" && !item.revoked) return false
      return filter.matches(
        Boolean(updates[item.id]),
        item.id,
        item.displayZh,
        item.displayEn,
        item.version,
        item.descriptionZh,
        item.descriptionEn,
        platformNames(item.platforms),
        ...discoveryFields(discoveryById.get(item.id), item.version),
      )
    })
    if (sortBy === "default") return filtered
    return [...filtered].sort((a, b) => {
      if (sortBy === "version") return compareVersions(b.version, a.version)
      if (sortBy === "status") {
        const rank = (x: ExtensionSummary) =>
          x.revoked ? 0 : updates[x.id] ? 1 : !x.compatible ? 2 : x.enabled ? 3 : 4
        return rank(a) - rank(b)
      }
      const nameA = selectMetadata(locale, { zh: a.displayZh, en: a.displayEn }, a.id)
      const nameB = selectMetadata(locale, { zh: b.displayZh, en: b.displayEn }, b.id)
      return nameA.localeCompare(nameB, locale)
    })
  }, [
    collection,
    collectionView,
    discoveryById,
    filter,
    installedFilter,
    items,
    locale,
    sortBy,
    updates,
  ])

  const extensions = useMemo(() => {
    const filtered = selectCollection(
      marketListing?.extensions ?? [],
      collection,
      collectionView,
    ).filter((item) => {
      if (marketFilter === "installed" && !installedVersions[item.id]) return false
      if (marketFilter === "notInstalled" && installedVersions[item.id]) return false
      if (marketFilter === "updates" && !updates[item.id]) return false
      if (marketFilter === "new" && !unreadMarketIds.has(item.id)) return false
      return filter.matches(
        Boolean(updates[item.id]),
        item.id,
        item.displayZh,
        item.displayEn,
        item.descriptionEn,
        item.descriptionZh,
        item.publisherName,
        platformNames(item.discovery?.platforms),
        ...discoveryFields(item),
      )
    })
    if (sortBy === "default") return filtered
    return [...filtered].sort((a, b) => {
      if (sortBy === "version") {
        const verA = latestInstallable(a)?.version ?? "0.0.0"
        const verB = latestInstallable(b)?.version ?? "0.0.0"
        return compareVersions(verB, verA)
      }
      if (sortBy === "status") {
        const rank = (x: typeof a) =>
          unreadMarketIds.has(x.id) ? 0 : updates[x.id] ? 1 : installedVersions[x.id] ? 2 : 3
        return rank(a) - rank(b)
      }
      const nameA = selectMetadata(locale, { zh: a.displayZh, en: a.displayEn }, a.id)
      const nameB = selectMetadata(locale, { zh: b.displayZh, en: b.displayEn }, b.id)
      return nameA.localeCompare(nameB, locale)
    })
  }, [
    collection,
    collectionView,
    filter,
    installedVersions,
    locale,
    marketFilter,
    marketListing,
    sortBy,
    unreadMarketIds,
    updates,
  ])

  const total = tab === "installed" ? items.length : (marketListing?.extensions.length ?? 0)
  const count = tab === "installed" ? visibleItems.length : extensions.length
  const statusFilterActive =
    (tab === "installed" && installedFilter !== "all") ||
    (tab === "market" && marketFilter !== "all")
  const status = vault.status
  const saved = [
    ...new Set([
      ...(status?.registryUrls ?? []),
      ...(status?.registryUrl ? [status.registryUrl] : []),
    ]),
  ]
  const activeSource =
    status?.registrySource === "custom"
      ? (status.registryUrl ?? "default")
      : (status?.registrySource ?? "default")
  const sources = [
    {
      key: "default",
      url: status?.defaultRegistry,
      label:
        t("extensionCenter.vault.sourceDefault") +
        " · " +
        (status?.defaultRegistry
          ?.replace(/^https:\/\/raw\.githubusercontent\.com\/[^/]+\//, "")
          .replace(/\/main$/, "") ?? "plugin-market"),
    },
    {
      key: "private",
      url: status?.privateRegistry,
      label: t("extensionCenter.vault.sourcePrivate") + " · plugin-market-private",
    },
    ...saved.map((url) => ({
      key: url,
      url,
      label: url.replace(/^https:\/\/(raw\.githubusercontent\.com\/)?/, ""),
    })),
  ]
  const sourceUrl = sources.find((s) => s.key === activeSource)?.url
  const activeSourceSummary =
    status?.sources?.find((entry) => entry.enabled) ??
    (sourceUrl ? status?.sources?.find((entry) => entry.location === sourceUrl) : undefined)
  const sourceBusy =
    vault.busy ||
    vault.loading ||
    loading ||
    !!busyIds.length ||
    committing ||
    !!pendingPreview ||
    !!request ||
    batchUpdateOpen

  const sourceDotClass = marketError
    ? "bg-destructive"
    : fromCache || readOnly
      ? "bg-amber-500"
      : "bg-emerald-500"

  const handleRefresh = () => {
    void refresh()
    void refreshMarket()
  }

  const detailInstalled = detailPluginId
    ? items.find((item) => item.id === detailPluginId)
    : undefined
  const detailMarket = detailPluginId ? discoveryById.get(detailPluginId) : undefined

  if (vault.loading && !vault.status) {
    return (
      <PageShell>
        <div className="text-muted-foreground flex h-full items-center justify-center gap-2 text-sm">
          <Loader2 size={16} className="animate-spin" />
          {t("extensionCenter.loading")}
        </div>
      </PageShell>
    )
  }

  if (!unlocked) {
    return (
      <PageShell>
        <PrivateVaultLockScreen busy={vault.busy} onUnlock={vault.unlock} />
      </PageShell>
    )
  }

  if (activeEmbeddedId && openEmbeddedTabs.some((item) => item.id === activeEmbeddedId)) {
    return (
      <PageShell>
        <EmbeddedExtensionStage
          onOpened={recordOpened}
          openTabs={openEmbeddedTabs}
          activeId={activeEmbeddedId}
          onSelectTab={setActiveEmbeddedId}
          onCloseTab={handleCloseEmbeddedTab}
          onPopOut={handlePopOutEmbedded}
          onBack={() => setActiveEmbeddedId(null)}
        />
      </PageShell>
    )
  }

  return (
    <PageShell>
      <PageHeader
        title={t("extensionCenter.title")}
        nav={
          <PageTabs
            ariaLabel={t("extensionCenter.title")}
            value={tab}
            onChange={setTab}
            items={[
              {
                id: "installed",
                icon: <PackageCheck />,
                label: t("extensionCenter.tabInstalled"),
                badge: updateCount,
              },
              {
                id: "market",
                icon: <Store />,
                label: t("extensionCenter.tabMarket"),
                badge: unreadMarketIds.size,
              },
              { id: "runtime", icon: <Cpu />, label: t("extensionCenter.runtime.title") },
              {
                id: "encrypted",
                icon: <ShieldCheck />,
                label: t("extensionCenter.tabEncrypted"),
              },
              { id: "diagnostics", icon: <Activity />, label: t("extensionCenter.tabDiagnostics") },
            ]}
          />
        }
        actions={
          <div className="flex items-center gap-1.5">
            {tab !== "diagnostics" && tab !== "runtime" && tab !== "encrypted" && (
              <Button
                variant="outline"
                size="sm"
                onClick={handleRefresh}
                disabled={refreshing || busyIds.length > 0}
              >
                {refreshing ? (
                  <Loader2 size={14} className="animate-spin" />
                ) : (
                  <RefreshCw size={14} />
                )}
                {t("extensionCenter.refresh")}
              </Button>
            )}
            <Button
              variant="outline"
              size="sm"
              onClick={() => setVaultSettingsOpen(true)}
              disabled={sourceBusy}
            >
              <KeyRound size={14} />
              {t("extensionCenter.vault.settings")}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => void vault.lock()}
              disabled={vault.busy}
            >
              <Lock size={14} />
              {t("extensionCenter.vault.lock")}
            </Button>
          </div>
        }
      />

      {(tab === "installed" || tab === "market") && (
        <div className="flex shrink-0 flex-col gap-2">
          <div className="flex items-center gap-2">
            <div className="min-w-0 flex-1">
              <CatalogToolbar filter={filter} count={count} total={total} />
            </div>
            {(["favorites", "recent"] as const).map((mode) => {
              const label = t(
                mode === "favorites"
                  ? "extensionCenter.market.favorites"
                  : "extensionCenter.market.recent",
              )
              const Icon = mode === "favorites" ? Star : History
              return (
                <Button
                  key={mode}
                  size="icon-sm"
                  variant={collectionView === mode ? "secondary" : "outline"}
                  aria-label={label}
                  title={label}
                  aria-pressed={collectionView === mode}
                  onClick={() => setCollectionView(collectionView === mode ? "all" : mode)}
                >
                  <Icon aria-hidden />
                </Button>
              )
            })}
            <Select value={sortBy} onValueChange={(v) => setSortBy(v as SortKey)}>
              <SelectTrigger
                size="sm"
                className="w-[7.5rem] [&>span]:truncate"
                aria-label={t("extensionCenter.filters.sortLabel")}
              >
                <ArrowUpDown size={12} className="text-muted-foreground shrink-0" aria-hidden />
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="default">{t("extensionCenter.filters.sortLabel")}</SelectItem>
                <SelectItem value="name">{t("extensionCenter.filters.sortName")}</SelectItem>
                <SelectItem value="status">{t("extensionCenter.filters.sortStatus")}</SelectItem>
                <SelectItem value="version">{t("extensionCenter.filters.sortVersion")}</SelectItem>
              </SelectContent>
            </Select>
            <Select
              disabled={sourceBusy}
              value={activeSource}
              onValueChange={async (value) => {
                if (sourceBusy) return
                if (value === "add") {
                  setVaultSettingsOpen(true)
                  return
                }
                const config =
                  value === "private" || value === "default"
                    ? { registrySource: value as "private" | "default" }
                    : saved.includes(value)
                      ? { registrySource: "custom" as const, registryUrl: value }
                      : null
                if (config) await vault.configure(config)
              }}
            >
              <SelectTrigger
                title={sourceUrl ?? undefined}
                size="sm"
                className="max-w-[14rem] [&>span]:truncate"
                aria-label={t("extensionCenter.vault.source")}
              >
                <span
                  aria-hidden
                  className={cn("size-1.5 shrink-0 rounded-full", sourceDotClass)}
                />
                <SelectValue />
              </SelectTrigger>
              <SelectContent className="max-w-[75vw]">
                {sources.map(({ key, url, label }) => (
                  <SelectItem key={key} value={key} title={url ?? undefined} textValue={label}>
                    <span className="block max-w-[55vw] truncate">{label}</span>
                  </SelectItem>
                ))}
                <SelectItem value="add">{t("extensionCenter.vault.manageSources")}</SelectItem>
              </SelectContent>
            </Select>
          </div>

          <SourceStatusBar
            chips={tab === "installed" ? installedChips : marketChips}
            activeChip={tab === "installed" ? installedFilter : marketFilter}
            onSelectChip={(next) => {
              if (tab === "installed") setInstalledFilter(next as InstalledStatusFilter)
              else setMarketFilter(next as MarketStatusFilter)
            }}
            updateCount={updateCount}
            onUpdateAll={() => setBatchUpdateOpen(true)}
            updateAllDisabled={sourceBusy || refreshing || Boolean(error)}
            checkedAt={checkedAt}
            locale={locale}
            fromCache={fromCache}
            cachedAtUnix={cachedAtUnix}
            cacheStale={cacheStale}
            offlineErrorCode={offlineErrorCode}
            readOnly={readOnly}
            missingVerificationKey={Boolean(marketListing?.missingVerificationKey)}
            refreshRecordFailed={Boolean(marketListing?.refreshRecordFailed)}
            marketError={marketError}
            marketLoading={marketLoading}
            activeSourceSummary={activeSourceSummary}
            onRefresh={handleRefresh}
          />
        </div>
      )}

      <PageBody>
        {busyIds.some((id) => id.includes("@")) && (
          <FloatingNotice dismissible={false}>
            <p role="status" className="text-muted-foreground mb-2 flex items-center gap-2 text-xs">
              <Loader2 size={14} className="animate-spin" />
              {t("extensionCenter.market.preparing")} · {busyIds.find((id) => id.includes("@"))}
            </p>
          </FloatingNotice>
        )}
        {tab !== "diagnostics" &&
        tab !== "runtime" &&
        tab !== "encrypted" &&
        (filter.active || collectionView !== "all" || statusFilterActive) &&
        total > 0 &&
        !count &&
        !marketError ? (
          <CatalogEmpty
            filter={{
              ...filter,
              change: (next) => {
                filter.change(next)
                setCollectionView("all")
                setInstalledFilter("all")
                setMarketFilter("all")
              },
            }}
          />
        ) : (
          <>
            {tab === "installed" && (
              <InstalledPanel
                items={visibleItems}
                loading={loading}
                marketLoading={marketLoading || vault.busy || readOnly}
                error={error}
                busyIds={busyIds}
                updates={updates}
                repairs={repairs}
                storageById={storageById}
                storageErrorById={storageErrorById}
                storageLoadingIds={storageLoadingIds}
                onLoadStorage={(id) => void loadStorageAccounting(id)}
                onInspect={setDetailPluginId}
                onBrowse={() => setTab("market")}
                updating={(id, version) => busyIds.includes(`${id}@${version}`)}
                onRefresh={() => void refresh()}
                onOpen={handleOpenInPanel}
                onToggleEnabled={(item) => void toggleEnabled(item)}
                onUpdate={(id, version) => setRequest({ id, version })}
                onUninstall={setUninstallTarget}
              />
            )}
            {tab === "market" && (
              <MarketPanel
                scroll={marketScroll}
                listing={marketListing ? { ...marketListing, extensions } : null}
                loading={marketLoading}
                error={marketError}
                favorites={collection.favorites}
                onToggleFavorite={toggleFavorite}
                unreadIds={unreadMarketIds}
                onView={markViewed}
                readOnly={readOnly}
                busyIds={busyIds}
                installedVersions={installedVersions}
                installed={items}
                onOpen={handleOpenInPanel}
                onUninstall={setUninstallTarget}
                onInspect={setDetailPluginId}
                blocked={
                  vault.busy ||
                  refreshing ||
                  Boolean(error) ||
                  busyIds.length > 0 ||
                  !!pendingPreview ||
                  batchUpdateOpen
                }
                onRefresh={handleRefresh}
                onInstall={(id, version) => setRequest({ id, version })}
              />
            )}
            {(tab === "runtime" || request) && (
              <RuntimeManager
                key={request?.id ?? "panel"}
                request={request}
                packageBytes={
                  request
                    ? marketListing?.extensions
                        .find((entry) => entry.id === request.id)
                        ?.versions.find((item) => item.version === request.version)?.size
                    : undefined
                }
                close={() => setRequest(null)}
                proceed={prepareInstall}
              />
            )}
            {tab === "encrypted" && (
              <EncryptedAndTasksPanel
                installedVersions={installedVersions}
                onInstalled={() => void refresh()}
              />
            )}
            {tab === "diagnostics" && <DiagnosticsPanel />}
          </>
        )}
      </PageBody>

      <PluginDetailSheet
        open={detailPluginId !== null}
        onOpenChange={(openSheet) => {
          if (!openSheet) setDetailPluginId(null)
        }}
        installed={detailInstalled}
        market={detailMarket}
        updateVersion={detailPluginId ? updates[detailPluginId] : undefined}
        busy={sourceBusy || refreshing}
        readOnly={readOnly}
        storage={detailPluginId ? storageById[detailPluginId] : undefined}
        storageError={detailPluginId ? storageErrorById[detailPluginId] : null}
        storageLoading={Boolean(detailPluginId && storageLoadingIds.has(detailPluginId))}
        onLoadStorage={(id) => void loadStorageAccounting(id)}
        verifyReport={detailPluginId ? verifyById[detailPluginId] : undefined}
        verifyError={detailPluginId ? verifyErrorById[detailPluginId] : null}
        verifying={Boolean(detailPluginId && verifyingIds.has(detailPluginId))}
        onVerify={(id) => void verifyExtension(id)}
        onOpen={handleOpenInPanel}
        onToggleEnabled={(item) => void toggleEnabled(item)}
        onInstallOrUpdate={(id, version) => setRequest({ id, version })}
        onUninstall={setUninstallTarget}
      />

      <BatchUpdateDialog
        open={batchUpdateOpen}
        items={batchUpdateItems}
        onOpenChange={setBatchUpdateOpen}
        onPrepare={prepareBatchItem}
        onCommit={commitBatchItem}
        onCancelPreview={cancelBatchPreview}
        onComplete={() => {
          void refresh()
          void refreshMarket()
        }}
      />

      {vault.status && vaultSettingsOpen && (
        <PrivateVaultSettingsDialog
          open={vaultSettingsOpen}
          status={vault.status}
          busy={vault.busy}
          onOpenChange={setVaultSettingsOpen}
          onSaveConfig={async (params) => {
            const changed =
              params.registryUrl?.trim() && params.registryUrl.trim() !== vault.status?.registryUrl
            const ok = await vault.configure(
              changed ? { ...params, registrySource: "custom" } : params,
            )
            return ok
          }}
          onProbe={vault.checkSource}
          onReviewRemoval={vault.reviewRemoval}
          onConfirmRemoval={vault.confirmRemoval}
          onChangePin={vault.changePin}
        />
      )}

      <InstallConfirmDialog
        preview={pendingPreview}
        installedVersion={pendingPreview ? installedVersions[pendingPreview.id] : undefined}
        committing={committing}
        readOnly={readOnly || marketLoading}
        onConfirm={confirmInstall}
        onCancel={cancelInstall}
      />

      <DestructiveConfirmDialog
        open={uninstallTarget !== null}
        onOpenChange={(openDialog) => {
          if (!openDialog) setUninstallTarget(null)
        }}
        title={t("extensionCenter.uninstallConfirmTitle")}
        description={
          uninstallTarget
            ? t("extensionCenter.uninstallConfirmDescription").replace(
                "{name}",
                selectMetadata(
                  locale,
                  { zh: uninstallTarget.displayZh, en: uninstallTarget.displayEn },
                  uninstallTarget.id,
                ),
              )
            : ""
        }
        consequence={t("extensionCenter.uninstallConfirmConsequence")}
        confirmLabel={t("extensionCenter.uninstall")}
        cancelLabel={t("extensionCenter.cancel")}
        loading={uninstallTarget !== null && busyIds.includes(uninstallTarget.id)}
        onConfirm={async () => {
          if (uninstallTarget) {
            if (!(await uninstall(uninstallTarget))) return
            setOpenEmbeddedIds((prev) => prev.filter((id) => id !== uninstallTarget.id))
            setActiveEmbeddedId((current) => (current === uninstallTarget.id ? null : current))
          }
          setUninstallTarget(null)
        }}
      />
    </PageShell>
  )
}

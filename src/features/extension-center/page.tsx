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
  Star,
  History,
  Store,
  PackageCheck,
  Cpu,
  Activity,
  KeyRound,
  Loader2,
  Lock,
  RefreshCw,
  ShieldCheck,
} from "lucide-react"

import { DestructiveConfirmDialog } from "@/components/common/DestructiveConfirmDialog"
import { PageBody, PageHeader, PageShell, PageTabs } from "@/components/layout/PageHeader"
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
  SelectValue,
} from "@/components/ui/select"
import { Button } from "@/components/ui/button"
import { useExtensionCenterController } from "@/features/extension-center/hooks/useExtensionCenterController"
import { useMarketController } from "@/features/extension-center/hooks/useMarketController"
import { usePrivateVaultController } from "@/features/extension-center/hooks/usePrivateVaultController"
import { selectMetadata, useResolvedLocale } from "@/features/extension-center/lib/metadata"
import { discoveryFields, platformNames } from "./lib/discovery"
import { selectCollection } from "./lib/collection"
import { findAvailableUpdates, marketAction } from "@/features/extension-center/lib/versions"
import { DiagnosticsPanel } from "@/features/extension-center/components/DiagnosticsPanel"
import { EmbeddedExtensionStage } from "@/features/extension-center/components/EmbeddedExtensionStage"
import { InstallConfirmDialog } from "@/features/extension-center/components/InstallConfirmDialog"
import { InstalledPanel } from "@/features/extension-center/components/InstalledPanel"
import { MarketPanel } from "@/features/extension-center/components/MarketPanel"
import {
  PrivateVaultLockScreen,
  PrivateVaultSettingsDialog,
} from "@/features/extension-center/components/PrivateVaultGate"
import type { ExtensionSummary } from "@/lib/tauri/types/extension-center"

import { RuntimeManager } from "./components/RuntimeManager"
import { EncryptedAndTasksPanel } from "./components/EncryptedAndTasksPanel"
type TabKey = "runtime" | "installed" | "market" | "encrypted" | "diagnostics"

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
    refresh,
    open,
    toggleEnabled,
    uninstall,
    loadStorageAccounting,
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
    checkedAt,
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
  const [openEmbeddedIds, setOpenEmbeddedIds] = useState<string[]>([])
  const [activeEmbeddedId, setActiveEmbeddedId] = useState<string | null>(null)

  const [request, setRequest] = useState<{ id: string; version: string } | null>(null)
  const unlocked = Boolean(vault.status?.unlocked)

  // 解锁后静默拉一次市场目录；锁定或离开页面时隐藏所有嵌入式子 Webview 防止遮挡主界面。
  useEffect(() => {
    if (!unlocked) {
      setRequest(null)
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
  const updateCount = Object.keys(updates).length
  const refreshing = marketLoading || loading
  const filter = useCatalogFilter("extensions", vault.status?.marketScope ?? null)
  const marketScroll = useMemo(
    () => ({ top: 0 }),
    [vault.status?.marketScope, filter.query, filter.updates, collectionView],
  )
  const discoveryById = useMemo(
    () => new Map(marketListing?.extensions.map((entry) => [entry.id, entry] as const)),
    [marketListing],
  )
  const visibleItems = selectCollection(items, collection, collectionView).filter((item) =>
    filter.matches(
      Boolean(updates[item.id]),
      item.id,
      item.displayZh,
      item.displayEn,
      item.version,
      item.descriptionZh,
      item.descriptionEn,
      platformNames(item.platforms),
      ...discoveryFields(discoveryById.get(item.id), item.version),
    ),
  )
  const extensions = selectCollection(
    marketListing?.extensions ?? [],
    collection,
    collectionView,
  ).filter((item) =>
    filter.matches(
      Boolean(updates[item.id]),
      item.id,
      item.displayZh,
      item.displayEn,
      item.descriptionEn,
      item.descriptionZh,
      item.publisherName,
      platformNames(item.discovery?.platforms),
      ...discoveryFields(item),
    ),
  )
  const total = tab === "installed" ? items.length : (marketListing?.extensions.length ?? 0)
  const count = tab === "installed" ? visibleItems.length : extensions.length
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
    !!request
  const handleRefresh = () => {
    void refresh()
    void refreshMarket()
  }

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

      {tab !== "diagnostics" && tab !== "runtime" && tab !== "encrypted" && (
        <div className="flex shrink-0 items-center gap-2">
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
              className="max-w-[15rem] [&>span]:truncate"
              aria-label={t("extensionCenter.vault.source")}
            >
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
      )}
      {checkedAt && (tab === "installed" || tab === "market") && (
        <p role="status" className="text-muted-foreground shrink-0 text-xs">
          {t("extensionCenter.market.lastChecked", {
            time: new Date(checkedAt).toLocaleString(locale),
          })}
          {activeSourceSummary && (
            <span> · {t(`extensionCenter.vault.adapter.${activeSourceSummary.adapterKind}`)}</span>
          )}
          {marketListing?.refreshRecordFailed && !marketError && (
            <span className="text-destructive">
              {" "}
              · {t("extensionCenter.market.refreshRecordFailed")}
            </span>
          )}
          {activeSourceSummary?.lastError && !marketError && (
            <span className="text-destructive">
              {" "}
              ·{" "}
              {t("extensionCenter.vault.sourceLastError", { error: activeSourceSummary.lastError })}
            </span>
          )}
          {readOnly && (
            <>
              {" "}
              ·{" "}
              {marketListing?.missingVerificationKey && !marketError
                ? t("extensionCenter.vault.noProbeKey")
                : t("extensionCenter.market.snapshotOnly")}
            </>
          )}
        </p>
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
        (filter.active || collectionView !== "all") &&
        total > 0 &&
        !count &&
        !marketError ? (
          <CatalogEmpty
            filter={{
              ...filter,
              change: (next) => {
                filter.change(next)
                setCollectionView("all")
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
                blocked={
                  vault.busy ||
                  refreshing ||
                  Boolean(error) ||
                  busyIds.length > 0 ||
                  !!pendingPreview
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

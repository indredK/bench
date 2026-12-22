import { CatalogToolbar, CatalogEmpty, useCatalogFilter } from "@/components/common/CatalogToolbar"
/**
 * Feature Page / 功能页面: compose controller & view; 只做装配.
 *
 * v2 重设计：运行结果查看并入卡片聚焦层（左输出 / 右详情），
 * 原 CommandCardDetail 弹窗与 RunDrawer 已移除。确认弹窗（提权/删除）
 * 因安全约束保留。复制成功等提示走 sonner 右下角通知。
 */
import { useCallback, useEffect, useMemo, useState } from "react"
import { useTranslation } from "react-i18next"
import { Store, Download, Loader2, Plus, RefreshCw, Terminal, Upload } from "lucide-react"
import { toast } from "sonner"
import { DestructiveConfirmDialog } from "@/components/common/DestructiveConfirmDialog"
import { Button } from "@/components/ui/button"
import { PageBody, PageHeader, PageShell, PageTabs } from "@/components/layout/PageHeader"
import { RuntimeFeatureGate } from "@/components/common/RuntimeFeatureGate"
import { CommandCardEditor } from "@/features/command-center/components/CommandCardEditor"
import { CommandMarketPanel } from "@/features/command-center/components/CommandMarketPanel"
import { CommandCenterPageContent } from "@/features/command-center/components/CommandCenterPageContent"
import { RunDetailDrawer } from "@/features/command-center/components/RunDetailDrawer"
import { useCommandCenterController } from "@/features/command-center/hooks/useCommandCenterController"
import { useCommandMarketController } from "@/features/command-center/hooks/useCommandMarketController"
import { useCommandCenterStore } from "@/features/command-center/store"
import type { FeatureDescriptor } from "@/platform/capabilities"
import { openPlatformDialog, savePlatformDialog } from "@/platform/dialog"
import type { CommandCard, MarketCommandSummary } from "@/lib/tauri/types/command-center"

type CommandCenterTab = "mine" | "market"

export default function CommandCenter({ feature }: { feature?: FeatureDescriptor }) {
  const { t } = useTranslation()
  const controller = useCommandCenterController()
  const expandedId = useCommandCenterStore((s) => s.expandedId)
  const setExpandedId = useCommandCenterStore((s) => s.setExpandedId)

  const [editorCard, setEditorCard] = useState<CommandCard | null>(null)
  const [confirmRun, setConfirmRun] = useState<CommandCard | null>(null)
  const [confirmDelete, setConfirmDelete] = useState<CommandCard | null>(null)
  const [ioBusy, setIoBusy] = useState<"export" | "import" | null>(null)
  const [tab, setTab] = useState<CommandCenterTab>("mine")
  const [confirmUninstall, setConfirmUninstall] = useState<MarketCommandSummary | null>(null)

  const market = useCommandMarketController({ onCardsChanged: () => void controller.loadCards() })
  const refreshMarket = market.refresh

  // 进页面就静默拉一次目录：标签上的「可更新」角标和卡片版本徽标依赖它；失败只在市场标签里展示。
  useEffect(() => {
    void refreshMarket()
  }, [refreshMarket])

  const updatableIds = useMemo(
    () =>
      new Set(
        (market.market?.commands ?? [])
          .filter((entry) => entry.upgradable)
          .map((entry) => entry.id),
      ),
    [market.market],
  )

  const filter = useCatalogFilter(tab)
  const cards = controller.cards.filter((c) =>
    filter.matches(
      updatableIds.has(c.id),
      c.title,
      c.description,
      c.id,
      c.kind,
      t(`commandCenter.kind.${c.kind}`),
      c.command,
    ),
  )
  const commands = (market.market?.commands ?? []).filter((c) =>
    filter.matches(
      c.upgradable,
      c.title,
      c.description,
      c.id,
      c.kind,
      t(`commandCenter.kind.${c.kind}`),
    ),
  )
  const total = tab === "mine" ? controller.cards.length : (market.market?.commands.length ?? 0)
  const count = tab === "mine" ? cards.length : commands.length
  const handleAdd = useCallback(() => {
    setEditorCard(controller.createDraft())
  }, [controller])

  const handleExport = useCallback(async () => {
    if (ioBusy) return
    setIoBusy("export")
    try {
      const path = await savePlatformDialog({
        title: t("commandCenter.io.exportTitle"),
        defaultPath: "command-cards.json",
        filters: [{ name: "JSON", extensions: ["json"] }],
      })
      if (!path) {
        toast.message(t("commandCenter.io.exportCanceled"))
        return
      }
      const count = await controller.exportCards(path, controller.cards)
      if (count !== null) toast.success(t("commandCenter.io.exported", { count }))
    } finally {
      setIoBusy(null)
    }
  }, [controller, ioBusy, t])

  const handleImport = useCallback(async () => {
    if (ioBusy) return
    setIoBusy("import")
    try {
      const selected = await openPlatformDialog({
        title: t("commandCenter.io.importTitle"),
        multiple: false,
        filters: [{ name: "JSON", extensions: ["json"] }],
      })
      const path = Array.isArray(selected) ? selected[0] : selected
      if (!path) {
        toast.message(t("commandCenter.io.importCanceled"))
        return
      }
      const next = await controller.importCards(path)
      if (next !== null) toast.success(t("commandCenter.io.imported", { count: next.length }))
    } finally {
      setIoBusy(null)
    }
  }, [controller, ioBusy, t])

  const runCard = useCallback(
    async (card: CommandCard) => {
      const outcome = await controller.runCard(card)
      if (!outcome) {
        // 被独占锁挡下 = 这条命令压根没跑。绝不能沿用上一次结论弹「执行成功」，
        // 也不能静默无反应（用户会以为命令秒过）。
        toast.error(t("commandCenter.result.locked"))
        return
      }
      if (card.kind === "copy") {
        if (outcome.result?.success) {
          toast.success(t("commandCenter.result.copied"))
        } else {
          toast.error(t("commandCenter.result.copyFailed"))
        }
        return
      }
      setExpandedId(card.id)
      if (outcome.result?.success) {
        toast.success(t("commandCenter.result.success"))
      } else {
        toast.error(t("commandCenter.result.failed", { code: outcome.result?.exitCode ?? "?" }))
      }
    },
    [controller, setExpandedId, t],
  )

  // 终止：仅向后端发取消信号；Esc/点遮罩只是关弹窗，不打断命令。
  const cancelRun = useCallback(() => {
    void controller.cancelRun()
  }, [controller])

  const handleRunRequest = useCallback(
    (card: CommandCard) => {
      if (controller.requiresConfirm(card.kind)) {
        setConfirmRun(card)
      } else {
        void runCard(card)
      }
    },
    [controller, runCard],
  )

  const handleReorder = useCallback(
    async (orderedIds: string[]) => {
      const ok = await controller.reorderCards(orderedIds)
      if (ok) toast.success(t("commandCenter.reordered"))
      else toast.error(controller.error || t("commandCenter.errors.saveFailed"))
    },
    [controller, t],
  )

  const handleSubmit = useCallback(
    async (card: CommandCard) => {
      const ok = await controller.saveCard(card)
      if (ok) setEditorCard(null)
    },
    [controller],
  )

  const hasResult = useCallback(
    (id: string) => Boolean(controller.runOutcome[id]?.result),
    [controller.runOutcome],
  )

  const runConsequence = confirmRun ? confirmRun.command : ""

  const expandedCard = expandedId
    ? (controller.cards.find((c) => c.id === expandedId) ?? null)
    : null

  // 抽屉内点编辑：先关抽屉，再开编辑器（避免 Sheet 与 Dialog 同时争焦点）
  const handleEditFromDrawer = useCallback(
    (card: CommandCard) => {
      setExpandedId(null)
      setEditorCard(card)
    },
    [setEditorCard, setExpandedId],
  )

  return (
    <RuntimeFeatureGate
      feature={feature}
      title={t("commandCenter.title")}
      icon={<Terminal size={32} className="opacity-40" />}
    >
      <PageShell>
        <PageHeader
          title={t("commandCenter.title")}
          nav={
            <PageTabs
              ariaLabel={t("commandCenter.title")}
              value={tab}
              onChange={setTab}
              items={[
                { id: "mine", icon: <Terminal />, label: t("commandCenter.tabMine") },
                {
                  id: "market",
                  icon: <Store />,
                  label: t("commandCenter.tabMarket"),
                  badge: market.upgradableCount,
                },
              ]}
            />
          }
          actions={
            tab === "mine" ? (
              <>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={handleImport}
                  disabled={ioBusy !== null}
                >
                  {ioBusy === "import" ? (
                    <Loader2 size={14} className="animate-spin" />
                  ) : (
                    <Download size={14} />
                  )}
                  {t("commandCenter.io.import")}
                </Button>
                <Button
                  variant="outline"
                  size="sm"
                  onClick={handleExport}
                  disabled={ioBusy !== null}
                >
                  {ioBusy === "export" ? (
                    <Loader2 size={14} className="animate-spin" />
                  ) : (
                    <Upload size={14} />
                  )}
                  {t("commandCenter.io.export")}
                </Button>
                <Button size="sm" onClick={handleAdd}>
                  <Plus size={14} />
                  {t("commandCenter.addCard")}
                </Button>
              </>
            ) : (
              <Button
                variant="outline"
                size="sm"
                onClick={() => void market.refresh()}
                disabled={market.loading || market.busyId !== null}
              >
                {market.loading ? (
                  <Loader2 size={14} className="animate-spin" />
                ) : (
                  <RefreshCw size={14} />
                )}
                {t("commandCenter.market.refresh")}
              </Button>
            )
          }
        />
        <CatalogToolbar filter={filter} count={count} total={total} />
        <PageBody>
          {filter.active && total > 0 && !count ? (
            <CatalogEmpty filter={filter} />
          ) : (
            <>
              {tab === "mine" ? (
                <CommandCenterPageContent
                  cards={cards}
                  dragDisabled={filter.active}
                  loading={controller.loading}
                  error={controller.error}
                  runningIds={controller.runningIds}
                  onAdd={handleAdd}
                  onEdit={setEditorCard}
                  onRun={handleRunRequest}
                  onDelete={setConfirmDelete}
                  onExpand={(card) => setExpandedId(card.id)}
                  onTerminate={cancelRun}
                  onReorder={handleReorder}
                  onDismissError={controller.clearError}
                  hasResult={hasResult}
                  updatableIds={updatableIds}
                />
              ) : (
                <CommandMarketPanel
                  listing={market.market ? { ...market.market, commands } : null}
                  loading={market.loading}
                  error={market.error}
                  busyId={market.busyId}
                  onRefresh={() => void market.refresh()}
                  onInstall={(entry) => void market.install(entry)}
                  onUninstall={setConfirmUninstall}
                />
              )}
            </>
          )}
        </PageBody>
      </PageShell>

      <RunDetailDrawer
        card={expandedCard}
        runningIds={controller.runningIds}
        runStatus={controller.runStatus}
        onRun={(card) => {
          if (controller.requiresConfirm(card.kind)) {
            setConfirmRun(card)
          } else {
            void runCard(card)
          }
        }}
        onEdit={handleEditFromDrawer}
        onTerminate={cancelRun}
        onOpenChange={(open) => {
          if (!open) setExpandedId(null)
        }}
      />

      <CommandCardEditor
        open={editorCard !== null}
        draft={editorCard}
        onOpenChange={(open) => {
          if (!open) setEditorCard(null)
        }}
        onSubmit={handleSubmit}
      />

      {confirmRun && (
        <DestructiveConfirmDialog
          open={confirmRun !== null}
          onOpenChange={(open) => {
            if (!open) setConfirmRun(null)
          }}
          title={t("commandCenter.confirmRun.title")}
          description={t("commandCenter.confirmRun.description", { title: confirmRun.title })}
          consequence={<span className="font-mono text-xs break-all">{runConsequence}</span>}
          confirmLabel={t("commandCenter.confirmRun.action")}
          cancelLabel={t("common.cancel")}
          loading={controller.runningIds.has(confirmRun.id)}
          onConfirm={async () => {
            const card = confirmRun
            await runCard(card)
          }}
        />
      )}

      {confirmUninstall && (
        <DestructiveConfirmDialog
          open={confirmUninstall !== null}
          onOpenChange={(open) => {
            if (!open) setConfirmUninstall(null)
          }}
          title={t("commandCenter.market.uninstallConfirm.title")}
          description={t("commandCenter.market.uninstallConfirm.description", {
            title: confirmUninstall.title,
          })}
          confirmLabel={t("commandCenter.market.uninstall")}
          cancelLabel={t("common.cancel")}
          onConfirm={async () => {
            await market.uninstall(confirmUninstall)
          }}
        />
      )}

      {confirmDelete && (
        <DestructiveConfirmDialog
          open={confirmDelete !== null}
          onOpenChange={(open) => {
            if (!open) setConfirmDelete(null)
          }}
          title={t("commandCenter.confirmDelete.title")}
          description={t("commandCenter.confirmDelete.description", { title: confirmDelete.title })}
          confirmLabel={t("common.delete")}
          cancelLabel={t("common.cancel")}
          onConfirm={async () => {
            const id = confirmDelete.id
            await controller.deleteCard(id)
          }}
        />
      )}
    </RuntimeFeatureGate>
  )
}

import { useState } from "react"
import {
  AlertTriangle,
  Copy,
  Download,
  Loader2,
  Play,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  ShieldCheck,
  Workflow,
  XCircle,
} from "lucide-react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import { DestructiveConfirmDialog } from "@/components/common/DestructiveConfirmDialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { useRoadmapPanelController } from "@/features/extension-center/hooks/useRoadmapPanelController"
import { platformNames } from "@/features/extension-center/lib/discovery"
import { selectMetadata, useResolvedLocale } from "@/features/extension-center/lib/metadata"
import { compareVersions } from "@/features/extension-center/lib/versions"
import { translateError } from "@/lib/tauri/errors"
import type {
  BackgroundTask,
  EncryptedPluginDto,
  EncryptedVersionDto,
} from "@/lib/tauri/types/extension-center"

interface EncryptedAndTasksPanelProps {
  installedVersions?: Record<string, string>
  onInstalled: () => void
}

interface PendingEncryptedInstall {
  plugin: EncryptedPluginDto
  version: EncryptedVersionDto
}

function formatBytes(bytes: number, locale: string): string {
  if (bytes < 1024) return `${bytes.toLocaleString(locale)} B`
  if (bytes < 1048576) {
    return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(bytes / 1024)} KiB`
  }
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(bytes / 1048576)} MiB`
}

export function EncryptedAndTasksPanel({
  installedVersions = {},
  onInstalled,
}: EncryptedAndTasksPanelProps) {
  const { t } = useTranslation()
  const locale = useResolvedLocale()
  const ctrl = useRoadmapPanelController(onInstalled)
  const [pendingInstall, setPendingInstall] = useState<PendingEncryptedInstall | null>(null)
  const [installConsent, setInstallConsent] = useState(false)
  const [cancelTarget, setCancelTarget] = useState<BackgroundTask | null>(null)

  const catalogExpired = Boolean(
    ctrl.catalog?.expiresAt &&
    !Number.isNaN(Date.parse(ctrl.catalog.expiresAt)) &&
    Date.parse(ctrl.catalog.expiresAt) <= Date.now(),
  )

  const copyEnrollRequest = () => {
    if (!ctrl.device) return
    void navigator.clipboard.writeText(ctrl.device.enrollRequestJson).then(
      () => {
        toast.success(t("extensionCenter.encrypted.copied"))
      },
      () => {
        toast.error(t("extensionCenter.encrypted.copyFailed"))
      },
    )
  }

  const openInstallConfirm = (plugin: EncryptedPluginDto, version: EncryptedVersionDto) => {
    setInstallConsent(false)
    setPendingInstall({ plugin, version })
  }

  const handleConfirmInstall = async () => {
    if (!pendingInstall || !installConsent || ctrl.installing) return
    const { plugin, version } = pendingInstall
    const ok = await ctrl.installPlugin(plugin.id, version.version)
    if (ok) {
      setPendingInstall(null)
      setInstallConsent(false)
    }
  }

  const canFetch = !ctrl.catalogLoading && ctrl.urlValid && ctrl.pubkeyValid

  return (
    <div className="flex flex-col gap-4">
      <section className="border-border bg-card rounded-lg border p-4">
        <div className="mb-3 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <ShieldCheck size={16} className="text-primary" />
            <h3 className="text-sm font-semibold">{t("extensionCenter.encrypted.deviceTitle")}</h3>
          </div>
          <Button
            type="button"
            size="sm"
            variant="outline"
            onClick={copyEnrollRequest}
            disabled={!ctrl.device || ctrl.deviceLoading}
          >
            <Copy size={13} />
            {t("extensionCenter.encrypted.copyEnroll")}
          </Button>
        </div>
        {ctrl.device ? (
          <div className="text-muted-foreground space-y-1 text-xs">
            <p className="truncate" title={ctrl.device.deviceId}>
              {t("extensionCenter.encrypted.deviceId")}:{" "}
              <code className="text-foreground font-mono">{ctrl.device.deviceId}</code>
            </p>
            <p className="truncate" title={ctrl.device.fingerprintSha256}>
              {t("extensionCenter.encrypted.fingerprint")}:{" "}
              <code className="text-foreground font-mono">
                {ctrl.device.fingerprintSha256.slice(0, 24)}…
              </code>
            </p>
          </div>
        ) : ctrl.deviceError ? (
          <div
            role="alert"
            className="border-destructive/40 bg-destructive/5 text-destructive flex items-center justify-between gap-2 rounded-md border px-3 py-2 text-xs"
          >
            <span className="min-w-0 flex-1 break-words">
              {translateError(t, ctrl.deviceError, t("extensionCenter.encrypted.deviceLoadFailed"))}
            </span>
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={ctrl.deviceLoading}
              onClick={() => void ctrl.refreshDevice()}
            >
              {t("extensionCenter.retry")}
            </Button>
          </div>
        ) : (
          <p className="text-muted-foreground text-xs">{t("extensionCenter.loading")}</p>
        )}
      </section>

      <section className="border-border bg-card rounded-lg border p-4">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">{t("extensionCenter.encrypted.sourceTitle")}</h3>
          <div className="flex flex-wrap items-center gap-1.5">
            {ctrl.isCustomPubkey && (
              <Button
                type="button"
                size="sm"
                variant="ghost"
                className="h-6 px-2 text-xs"
                onClick={ctrl.resetDefaults}
              >
                <RotateCcw size={12} />
                {t("extensionCenter.encrypted.resetDefaultSource")}
              </Button>
            )}
            {ctrl.catalog && (
              <Badge variant="secondary">
                {t("extensionCenter.encrypted.revision", { rev: ctrl.catalog.revision })}
              </Badge>
            )}
          </div>
        </div>
        <div className="flex flex-col gap-2">
          <div className="space-y-1">
            <Input
              aria-label={t("extensionCenter.encrypted.urlLabel")}
              value={ctrl.baseUrl}
              onChange={(e) => ctrl.setBaseUrl(e.target.value)}
              placeholder={t("extensionCenter.encrypted.urlPlaceholder")}
            />
            {ctrl.baseUrl.trim() && !ctrl.urlValid && (
              <p role="alert" className="text-destructive text-xs">
                {t("extensionCenter.encrypted.invalidHttpsUrl")}
              </p>
            )}
          </div>
          <div className="space-y-1">
            <div className="flex gap-2">
              <Input
                aria-label={t("extensionCenter.encrypted.pubkeyLabel")}
                value={ctrl.rootPubkeyB64}
                onChange={(e) => ctrl.setRootPubkeyB64(e.target.value)}
                placeholder={t("extensionCenter.encrypted.pubkeyPlaceholder")}
                className="font-mono text-xs"
              />
              <Button
                type="button"
                size="sm"
                onClick={() => void ctrl.fetchCatalog()}
                disabled={!canFetch}
              >
                {ctrl.catalogLoading ? (
                  <Loader2 size={14} className="animate-spin" />
                ) : (
                  <RefreshCw size={14} />
                )}
                {t("extensionCenter.encrypted.fetchBtn")}
              </Button>
            </div>
            {ctrl.rootPubkeyB64.trim() && !ctrl.pubkeyValid ? (
              <p role="alert" className="text-destructive text-xs">
                {t("extensionCenter.encrypted.invalidPubkey")}
              </p>
            ) : ctrl.pubkeyValid ? (
              <p className="text-muted-foreground text-xs">
                {t("extensionCenter.encrypted.trustAnchorReady")}
              </p>
            ) : null}
          </div>
        </div>

        {ctrl.isCustomPubkey && (
          <div
            role="alert"
            className="mt-2 flex items-start gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-xs text-amber-900 dark:text-amber-200"
          >
            <AlertTriangle size={14} className="mt-0.5 shrink-0" />
            <span>{t("extensionCenter.encrypted.pubkeyModifiedWarning")}</span>
          </div>
        )}

        {ctrl.catalogError && (
          <p role="alert" className="text-destructive mt-2 text-xs break-words">
            [{ctrl.catalogError.code}] {translateError(t, ctrl.catalogError)}
          </p>
        )}

        {ctrl.catalog && (
          <div className="mt-3 space-y-2.5">
            <div className="text-muted-foreground flex flex-wrap items-center gap-x-3 gap-y-1 text-xs">
              <span className="font-mono">
                {t("extensionCenter.encrypted.sourceIdLabel", { id: ctrl.catalog.sourceId })}
              </span>
              {ctrl.catalog.expiresAt && (
                <span>
                  {t("extensionCenter.encrypted.expiresAt", {
                    time: Number.isNaN(Date.parse(ctrl.catalog.expiresAt))
                      ? ctrl.catalog.expiresAt
                      : new Date(ctrl.catalog.expiresAt).toLocaleString(locale),
                  })}
                </span>
              )}
            </div>

            {catalogExpired && (
              <div
                role="alert"
                className="border-destructive/40 bg-destructive/10 text-destructive flex items-start gap-2 rounded-md border px-3 py-2 text-xs"
              >
                <ShieldAlert size={14} className="mt-0.5 shrink-0" />
                <span>{t("extensionCenter.encrypted.catalogExpired")}</span>
              </div>
            )}

            {ctrl.catalog.revokedCount > 0 && (
              <div
                role="alert"
                className="flex items-start gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-xs text-amber-900 dark:text-amber-200"
              >
                <ShieldAlert size={14} className="mt-0.5 shrink-0" />
                <span>
                  {t("extensionCenter.encrypted.revokedNotice", {
                    count: ctrl.catalog.revokedCount,
                  })}
                </span>
              </div>
            )}

            {ctrl.catalog.plugins.length === 0 ? (
              <p className="text-muted-foreground rounded border border-dashed p-4 text-center text-xs">
                {t("extensionCenter.encrypted.catalogEmpty")}
              </p>
            ) : (
              ctrl.catalog.plugins.map((plugin) => {
                const name = selectMetadata(
                  locale,
                  { zh: plugin.displayZh, en: plugin.displayEn },
                  plugin.id,
                )
                const latest = [...plugin.versions]
                  .filter((v) => !v.yanked)
                  .sort((a, b) => compareVersions(b.version, a.version))[0]
                const installedVersion = installedVersions[plugin.id]
                const diff =
                  latest && installedVersion
                    ? compareVersions(latest.version, installedVersion)
                    : null
                const busy = latest
                  ? ctrl.installingKey === `${plugin.id}@${latest.version}`
                  : false

                return (
                  <div
                    key={plugin.id}
                    className="border-border flex flex-wrap items-center justify-between gap-3 rounded-md border px-3 py-2"
                  >
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <p className="truncate text-sm font-medium" title={name}>
                          {name}
                        </p>
                        {installedVersion && (
                          <Badge variant={diff && diff > 0 ? "outline" : "secondary"}>
                            {diff && diff > 0
                              ? t("extensionCenter.market.updateAvailable")
                              : t("extensionCenter.market.installed")}
                          </Badge>
                        )}
                      </div>
                      <p
                        className="text-muted-foreground truncate font-mono text-xs"
                        title={plugin.id}
                      >
                        {plugin.id}
                        {latest && (
                          <>
                            {" · "}
                            {platformNames(latest.platforms)}
                            {" · "}
                            {t("extensionCenter.market.hostRequirement")} {latest.enginesBench}
                            {" · "}
                            {formatBytes(latest.plaintextSize, locale)}
                          </>
                        )}
                      </p>
                    </div>
                    <div className="flex shrink-0 items-center gap-2">
                      {latest ? (
                        <Button
                          type="button"
                          size="sm"
                          onClick={() => openInstallConfirm(plugin, latest)}
                          disabled={ctrl.installing || catalogExpired}
                        >
                          {busy ? (
                            <Loader2 size={13} className="animate-spin" />
                          ) : (
                            <Download size={13} />
                          )}
                          {t("extensionCenter.encrypted.installBtn", { version: latest.version })}
                        </Button>
                      ) : (
                        <Badge variant="outline">{t("extensionCenter.encrypted.allYanked")}</Badge>
                      )}
                    </div>
                  </div>
                )
              })
            )}
          </div>
        )}
      </section>

      <section className="border-border bg-card rounded-lg border p-4">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Workflow size={16} className="text-primary" />
            <h3 className="text-sm font-semibold">{t("extensionCenter.encrypted.tasksTitle")}</h3>
          </div>
          <div className="flex items-center gap-1.5">
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={ctrl.previewLoading}
              onClick={() => void ctrl.loadWorkflowPreview("media-ingest")}
            >
              <Play size={13} />
              {t("extensionCenter.encrypted.workflowMedia")}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={ctrl.previewLoading}
              onClick={() => void ctrl.loadWorkflowPreview("work-briefing")}
            >
              <Play size={13} />
              {t("extensionCenter.encrypted.workflowBriefing")}
            </Button>
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              aria-label={t("extensionCenter.encrypted.refreshTasks")}
              title={t("extensionCenter.encrypted.refreshTasks")}
              onClick={() => void ctrl.refreshTasks()}
              disabled={ctrl.tasksLoading}
            >
              <RefreshCw size={13} className={ctrl.tasksLoading ? "animate-spin" : undefined} />
            </Button>
          </div>
        </div>

        {ctrl.workflowPreview && (
          <div className="bg-muted/50 mb-3 rounded-md p-2.5 text-xs">
            <p className="mb-1 font-medium">
              {t("extensionCenter.encrypted.dagOrder", { id: ctrl.workflowPreview.workflowId })}
            </p>
            <p className="text-muted-foreground font-mono break-words">
              {ctrl.workflowPreview.orderedSteps.join(" → ")}
            </p>
          </div>
        )}

        {ctrl.tasksError ? (
          <div
            role="alert"
            className="border-destructive/40 bg-destructive/5 text-destructive flex items-center justify-between gap-2 rounded-md border px-3 py-2 text-xs"
          >
            <span className="min-w-0 flex-1 break-words">
              {translateError(t, ctrl.tasksError, t("extensionCenter.encrypted.tasksLoadFailed"))}
            </span>
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={ctrl.tasksLoading}
              onClick={() => void ctrl.refreshTasks()}
            >
              {t("extensionCenter.retry")}
            </Button>
          </div>
        ) : ctrl.tasks.length === 0 ? (
          <p className="text-muted-foreground text-xs">
            {t("extensionCenter.encrypted.tasksEmpty")}
          </p>
        ) : (
          <div className="space-y-1.5">
            {ctrl.tasks.map((task) => {
              const cancelling = ctrl.cancellingTaskIds.has(task.taskId)
              return (
                <div
                  key={task.taskId}
                  className="border-border flex items-center justify-between gap-2 rounded-md border px-3 py-1.5 text-xs"
                >
                  <div className="min-w-0 flex-1 truncate">
                    <span className="font-medium">{task.owner}</span>
                    <span className="text-muted-foreground ml-2 font-mono">
                      {task.idempotencyKey}
                    </span>
                  </div>
                  <div className="flex shrink-0 items-center gap-2">
                    <Badge variant="secondary">
                      {t(`extensionCenter.encrypted.taskLane.${task.lane}`)}
                    </Badge>
                    <Badge variant="outline">
                      {t(`extensionCenter.encrypted.taskState.${task.state}`)}
                    </Badge>
                    {(task.state === "queued" || task.state === "running") && (
                      <Button
                        type="button"
                        size="icon-sm"
                        variant="ghost"
                        aria-label={t("extensionCenter.encrypted.cancelTask")}
                        title={t("extensionCenter.encrypted.cancelTask")}
                        disabled={cancelling}
                        onClick={() => setCancelTarget(task)}
                      >
                        {cancelling ? (
                          <Loader2 size={13} className="animate-spin" />
                        ) : (
                          <XCircle size={13} />
                        )}
                      </Button>
                    )}
                  </div>
                </div>
              )
            })}
          </div>
        )}
      </section>

      <Dialog
        open={pendingInstall !== null}
        onOpenChange={(openDialog) => {
          if (!openDialog && !ctrl.installing) {
            setPendingInstall(null)
            setInstallConsent(false)
          }
        }}
      >
        <DialogContent className="max-h-[85vh] overflow-y-auto">
          <DialogHeader>
            <DialogTitle>{t("extensionCenter.encrypted.installConfirmTitle")}</DialogTitle>
            <DialogDescription>
              {pendingInstall
                ? t("extensionCenter.encrypted.installConfirmDesc", {
                    name: selectMetadata(
                      locale,
                      { zh: pendingInstall.plugin.displayZh, en: pendingInstall.plugin.displayEn },
                      pendingInstall.plugin.id,
                    ),
                    version: pendingInstall.version.version,
                  })
                : ""}
            </DialogDescription>
          </DialogHeader>
          {pendingInstall && (
            <div className="space-y-3 text-xs">
              <dl className="bg-muted/40 space-y-1.5 rounded-md border p-3">
                <div>
                  <dt className="text-muted-foreground">
                    {t("extensionCenter.market.sourceLocation")}
                  </dt>
                  <dd className="font-mono break-all">{ctrl.baseUrl.trim()}</dd>
                </div>
                <div>
                  <dt className="text-muted-foreground">
                    {t("extensionCenter.encrypted.pubkeyLabel")}
                  </dt>
                  <dd className="font-mono break-all">{ctrl.rootPubkeyB64.trim()}</dd>
                </div>
                <div className="flex flex-wrap gap-x-4 gap-y-1 pt-1">
                  <span>
                    {t("extensionCenter.market.compatibility")}:{" "}
                    {platformNames(pendingInstall.version.platforms)}
                  </span>
                  <span>
                    {t("extensionCenter.market.hostRequirement")}:{" "}
                    {pendingInstall.version.enginesBench}
                  </span>
                  <span>
                    {t("extensionCenter.encrypted.plaintextSize")}:{" "}
                    {formatBytes(pendingInstall.version.plaintextSize, locale)}
                  </span>
                </div>
              </dl>

              {ctrl.isCustomPubkey && (
                <div
                  role="alert"
                  className="rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-amber-900 dark:text-amber-200"
                >
                  {t("extensionCenter.encrypted.pubkeyModifiedWarning")}
                </div>
              )}

              <label className="flex items-start gap-2 text-sm">
                <input
                  type="checkbox"
                  className="mt-1 shrink-0"
                  disabled={ctrl.installing}
                  checked={installConsent}
                  onChange={(event) => setInstallConsent(event.target.checked)}
                />
                <span>{t("extensionCenter.encrypted.installConfirmConsent")}</span>
              </label>
            </div>
          )}
          <DialogFooter>
            <Button
              type="button"
              variant="ghost"
              disabled={ctrl.installing}
              onClick={() => {
                setPendingInstall(null)
                setInstallConsent(false)
              }}
            >
              {t("extensionCenter.cancel")}
            </Button>
            <Button
              type="button"
              disabled={!installConsent || ctrl.installing}
              onClick={() => void handleConfirmInstall()}
            >
              {ctrl.installing && <Loader2 size={14} className="animate-spin" />}
              {ctrl.installing
                ? t("extensionCenter.market.installing")
                : t("extensionCenter.encrypted.installConfirmBtn")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <DestructiveConfirmDialog
        open={cancelTarget !== null}
        onOpenChange={(openDialog) => {
          if (!openDialog) setCancelTarget(null)
        }}
        title={t("extensionCenter.encrypted.cancelTaskTitle")}
        description={
          cancelTarget
            ? t("extensionCenter.encrypted.cancelTaskDesc", {
                owner: cancelTarget.owner,
                key: cancelTarget.idempotencyKey,
              })
            : ""
        }
        consequence={t("extensionCenter.encrypted.cancelTaskConsequence")}
        confirmLabel={t("extensionCenter.encrypted.cancelTask")}
        cancelLabel={t("extensionCenter.cancel")}
        loading={cancelTarget !== null && ctrl.cancellingTaskIds.has(cancelTarget.taskId)}
        onConfirm={async () => {
          if (!cancelTarget) return
          await ctrl.cancelTask(cancelTarget.taskId)
        }}
      />
    </div>
  )
}

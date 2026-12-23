import {
  Copy,
  Download,
  Loader2,
  Play,
  RefreshCw,
  ShieldCheck,
  Workflow,
  XCircle,
} from "lucide-react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { useRoadmapPanelController } from "@/features/extension-center/hooks/useRoadmapPanelController"

interface EncryptedAndTasksPanelProps {
  onInstalled: () => void
}

export function EncryptedAndTasksPanel({ onInstalled }: EncryptedAndTasksPanelProps) {
  const { t } = useTranslation()
  const ctrl = useRoadmapPanelController(onInstalled)

  const copyEnrollRequest = () => {
    if (!ctrl.device) return
    void navigator.clipboard.writeText(ctrl.device.enrollRequestJson).then(() => {
      toast.success(t("extensionCenter.encrypted.copied"))
    })
  }

  return (
    <div className="flex flex-col gap-4">
      <section className="border-border bg-card rounded-lg border p-4">
        <div className="mb-3 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <ShieldCheck size={16} className="text-primary" />
            <h3 className="text-sm font-semibold">{t("extensionCenter.encrypted.deviceTitle")}</h3>
          </div>
          <Button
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
            <p className="truncate">
              {t("extensionCenter.encrypted.deviceId")}:{" "}
              <code className="text-foreground font-mono">{ctrl.device.deviceId}</code>
            </p>
            <p className="truncate">
              {t("extensionCenter.encrypted.fingerprint")}:{" "}
              <code className="text-foreground font-mono">
                {ctrl.device.fingerprintSha256.slice(0, 24)}…
              </code>
            </p>
          </div>
        ) : (
          <p className="text-muted-foreground text-xs">{t("extensionCenter.loading")}</p>
        )}
      </section>

      <section className="border-border bg-card rounded-lg border p-4">
        <div className="mb-3 flex items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">{t("extensionCenter.encrypted.sourceTitle")}</h3>
          {ctrl.catalog && (
            <Badge variant="secondary">
              {t("extensionCenter.encrypted.revision", { rev: ctrl.catalog.revision })}
            </Badge>
          )}
        </div>
        <div className="flex flex-col gap-2">
          <Input
            value={ctrl.baseUrl}
            onChange={(e) => ctrl.setBaseUrl(e.target.value)}
            placeholder={t("extensionCenter.encrypted.urlPlaceholder")}
          />
          <div className="flex gap-2">
            <Input
              value={ctrl.rootPubkeyB64}
              onChange={(e) => ctrl.setRootPubkeyB64(e.target.value)}
              placeholder={t("extensionCenter.encrypted.pubkeyPlaceholder")}
              className="font-mono text-xs"
            />
            <Button
              size="sm"
              onClick={() => void ctrl.fetchCatalog()}
              disabled={ctrl.catalogLoading || !ctrl.baseUrl.trim() || !ctrl.rootPubkeyB64.trim()}
            >
              {ctrl.catalogLoading ? (
                <Loader2 size={14} className="animate-spin" />
              ) : (
                <RefreshCw size={14} />
              )}
              {t("extensionCenter.encrypted.fetchBtn")}
            </Button>
          </div>
        </div>
        {ctrl.error && <p className="text-destructive mt-2 text-xs">{ctrl.error}</p>}
        {ctrl.catalog && (
          <div className="mt-3 space-y-2">
            {ctrl.catalog.plugins.map((plugin) => (
              <div
                key={plugin.id}
                className="border-border flex items-center justify-between rounded-md border px-3 py-2"
              >
                <div className="min-w-0">
                  <p className="truncate text-sm font-medium">
                    {plugin.displayZh || plugin.displayEn}
                  </p>
                  <p className="text-muted-foreground truncate font-mono text-xs">{plugin.id}</p>
                </div>
                <div className="flex items-center gap-2">
                  {plugin.versions
                    .filter((v) => !v.yanked)
                    .slice(0, 1)
                    .map((ver) => {
                      const key = `${plugin.id}@${ver.version}`
                      const busy = ctrl.installingKey === key
                      return (
                        <Button
                          key={ver.version}
                          size="sm"
                          onClick={() => void ctrl.installPlugin(plugin.id, ver.version)}
                          disabled={ctrl.installingKey !== null}
                        >
                          {busy ? (
                            <Loader2 size={13} className="animate-spin" />
                          ) : (
                            <Download size={13} />
                          )}
                          {t("extensionCenter.encrypted.installBtn", { version: ver.version })}
                        </Button>
                      )
                    })}
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="border-border bg-card rounded-lg border p-4">
        <div className="mb-3 flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Workflow size={16} className="text-primary" />
            <h3 className="text-sm font-semibold">{t("extensionCenter.encrypted.tasksTitle")}</h3>
          </div>
          <div className="flex items-center gap-1.5">
            <Button
              size="sm"
              variant="outline"
              onClick={() => void ctrl.loadWorkflowPreview("media-ingest")}
            >
              <Play size={13} />
              {t("extensionCenter.encrypted.workflowMedia")}
            </Button>
            <Button
              size="sm"
              variant="outline"
              onClick={() => void ctrl.loadWorkflowPreview("work-briefing")}
            >
              <Play size={13} />
              {t("extensionCenter.encrypted.workflowBriefing")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => void ctrl.refreshTasks()}
              disabled={ctrl.tasksLoading}
            >
              <RefreshCw size={13} />
            </Button>
          </div>
        </div>

        {ctrl.workflowPreview && (
          <div className="bg-muted/50 mb-3 rounded-md p-2.5 text-xs">
            <p className="mb-1 font-medium">
              {t("extensionCenter.encrypted.dagOrder", { id: ctrl.workflowPreview.workflowId })}
            </p>
            <p className="text-muted-foreground font-mono">
              {ctrl.workflowPreview.orderedSteps.join(" → ")}
            </p>
          </div>
        )}

        {ctrl.tasks.length === 0 ? (
          <p className="text-muted-foreground text-xs">
            {t("extensionCenter.encrypted.tasksEmpty")}
          </p>
        ) : (
          <div className="space-y-1.5">
            {ctrl.tasks.map((task) => (
              <div
                key={task.taskId}
                className="border-border flex items-center justify-between rounded-md border px-3 py-1.5 text-xs"
              >
                <div className="min-w-0">
                  <span className="font-medium">{task.owner}</span>
                  <span className="text-muted-foreground ml-2 font-mono">
                    {task.idempotencyKey}
                  </span>
                </div>
                <div className="flex items-center gap-2">
                  <Badge variant="outline">{task.state}</Badge>
                  {(task.state === "queued" || task.state === "running") && (
                    <Button
                      size="icon-sm"
                      variant="ghost"
                      onClick={() => void ctrl.cancelTask(task.taskId)}
                    >
                      <XCircle size={13} />
                    </Button>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  )
}

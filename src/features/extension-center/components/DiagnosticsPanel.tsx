import { FloatingNotice } from "@/components/common/FloatingNotice"
import { useEffect, useState } from "react"
import { useTranslation } from "react-i18next"
import { Cpu, Square } from "lucide-react"
import { toast } from "sonner"

import { Button } from "@/components/ui/button"
import {
  getExtensionDiagnostics,
  listRunningExtensionServices,
  stopHostExtensionService,
} from "@/lib/tauri/commands/extension-center"
import type {
  ExtensionDiagnostics,
  SidecarResourceSnapshot,
} from "@/lib/tauri/types/extension-center"
import { parseCommandError } from "@/lib/tauri/errors"
import type { AppErrorShape } from "@/lib/tauri/errors"

function DiagnosticsList({
  title,
  lines,
  emptyText,
}: {
  title: string
  lines: string[]
  emptyText: string
}) {
  return (
    <section>
      <h3 className="mb-2 text-sm font-medium">{title}</h3>
      {lines.length === 0 ? (
        <p className="text-muted-foreground rounded border border-dashed p-4 text-xs">
          {emptyText}
        </p>
      ) : (
        <div className="bg-muted/30 max-h-64 overflow-auto rounded border p-2">
          {lines.map((line, index) => (
            <pre
              key={index}
              className="font-mono text-[11px] leading-5 break-all whitespace-pre-wrap"
            >
              {line}
            </pre>
          ))}
        </div>
      )}
    </section>
  )
}

/** P4 诊断面板：Sidecar 资源监控 + 插件审计日志 + 运行时错误（JSONL 尾部）。 */
export function DiagnosticsPanel() {
  const { t } = useTranslation()
  const [data, setData] = useState<ExtensionDiagnostics | null>(null)
  const [services, setServices] = useState<SidecarResourceSnapshot[]>([])
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<AppErrorShape | null>(null)

  const refresh = async () => {
    setLoading(true)
    setError(null)
    try {
      const [diag, running] = await Promise.all([
        getExtensionDiagnostics(),
        listRunningExtensionServices(),
      ])
      setData(diag)
      setServices(running)
    } catch (rawError) {
      setError(parseCommandError(rawError))
    } finally {
      setLoading(false)
    }
  }

  const handleStopService = async (extensionId: string) => {
    try {
      await stopHostExtensionService(extensionId)
      toast.success(t("extensionCenter.diagnostics.sidecarStopped"))
      await refresh()
    } catch (rawError) {
      setError(parseCommandError(rawError))
    }
  }

  useEffect(() => {
    void refresh()
  }, [])

  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between">
        <p className="text-muted-foreground text-sm">{t("extensionCenter.diagnostics.hint")}</p>
        <Button variant="outline" size="sm" onClick={() => void refresh()} disabled={loading}>
          {t("extensionCenter.refresh")}
        </Button>
      </div>
      {error ? (
        <FloatingNotice>
          {" "}
          <div className="rounded border border-red-200 bg-red-50 p-4 text-sm text-red-700">
            <p className="font-mono text-xs">
              [{error.code}] {error.message}
            </p>
          </div>
        </FloatingNotice>
      ) : null}

      <section>
        <h3 className="mb-2 flex items-center gap-1.5 text-sm font-medium">
          <Cpu size={14} />
          {t("extensionCenter.diagnostics.sidecarsTitle")}
        </h3>
        {services.length === 0 ? (
          <p className="text-muted-foreground rounded border border-dashed p-4 text-xs">
            {t("extensionCenter.diagnostics.sidecarsEmpty")}
          </p>
        ) : (
          <div className="grid gap-2">
            {services.map((svc) => (
              <div
                key={svc.extensionId}
                className="bg-muted/20 border-border flex items-center justify-between rounded border px-3 py-2 text-xs"
              >
                <div className="flex flex-wrap items-center gap-3 font-mono">
                  <span className="font-sans font-medium">{svc.extensionId}</span>
                  <span>
                    {t("extensionCenter.diagnostics.sidecarMetrics", {
                      pid: svc.pid,
                      port: svc.port,
                      mem: (svc.memoryKb / 1024).toFixed(1),
                      cpu: svc.cpuPercent.toFixed(1),
                      uptime: svc.uptimeSecs,
                    })}
                  </span>
                </div>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="h-7 px-2 text-xs"
                  onClick={() => void handleStopService(svc.extensionId)}
                >
                  <Square size={12} />
                  {t("extensionCenter.diagnostics.sidecarStop")}
                </Button>
              </div>
            ))}
          </div>
        )}
      </section>

      {data ? (
        <>
          <DiagnosticsList
            title={t("extensionCenter.diagnostics.audit")}
            lines={data.audit}
            emptyText={t("extensionCenter.diagnostics.empty")}
          />
          <DiagnosticsList
            title={t("extensionCenter.diagnostics.runtime")}
            lines={data.runtime}
            emptyText={t("extensionCenter.diagnostics.empty")}
          />
        </>
      ) : error ? null : (
        <p className="text-muted-foreground text-sm">{t("extensionCenter.loading")}</p>
      )}
    </div>
  )
}

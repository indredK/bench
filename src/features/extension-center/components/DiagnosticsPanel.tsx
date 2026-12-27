import { useMemo, useState } from "react"
import { useTranslation } from "react-i18next"
import { Copy, Cpu, Loader2, RefreshCw, Search, ShieldAlert, Square } from "lucide-react"
import { toast } from "sonner"

import { DestructiveConfirmDialog } from "@/components/common/DestructiveConfirmDialog"
import { FloatingNotice } from "@/components/common/FloatingNotice"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import {
  parseDiagnosticLine,
  useDiagnosticsController,
  type ParsedDiagnosticEntry,
} from "@/features/extension-center/hooks/useDiagnosticsController"
import { translateError } from "@/lib/tauri/errors"
import { cn } from "@/lib/utils"
import type { SidecarResourceSnapshot } from "@/lib/tauri/types/extension-center"

function DiagnosticsList({
  title,
  lines,
  emptyText,
  noMatchesText,
  query,
  securityOnly,
  rawMode,
  onCopy,
  copyLabel,
}: {
  title: string
  lines: string[]
  emptyText: string
  noMatchesText: string
  query: string
  securityOnly: boolean
  rawMode: boolean
  onCopy: (text: string) => void
  copyLabel: string
}) {
  const parsed = useMemo(() => lines.map(parseDiagnosticLine), [lines])
  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase()
    return parsed.filter((entry) => {
      if (securityOnly && entry.severity === "info") return false
      if (!needle) return true
      return entry.raw.toLowerCase().includes(needle)
    })
  }, [parsed, query, securityOnly])

  return (
    <section>
      <div className="mb-2 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <h3 className="text-sm font-medium">{title}</h3>
          <Badge variant="outline" className="font-mono text-[11px] tabular-nums">
            {filtered.length}/{lines.length}
          </Badge>
        </div>
        {filtered.length > 0 && (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-7 px-2 text-xs"
            onClick={() => onCopy(filtered.map((entry) => entry.raw).join("\n"))}
          >
            <Copy size={12} />
            {copyLabel}
          </Button>
        )}
      </div>
      {lines.length === 0 ? (
        <p className="text-muted-foreground rounded border border-dashed p-4 text-xs">
          {emptyText}
        </p>
      ) : filtered.length === 0 ? (
        <p className="text-muted-foreground rounded border border-dashed p-4 text-xs">
          {noMatchesText}
        </p>
      ) : rawMode ? (
        <div className="bg-muted/30 max-h-64 overflow-auto rounded border p-2">
          {filtered.map((entry, index) => (
            <pre
              key={index}
              className="font-mono text-[11px] leading-5 break-all whitespace-pre-wrap"
            >
              {entry.raw}
            </pre>
          ))}
        </div>
      ) : (
        <div className="bg-muted/20 max-h-64 divide-y overflow-auto rounded border">
          {filtered.map((entry, index) => (
            <DiagnosticRow key={index} entry={entry} />
          ))}
        </div>
      )}
    </section>
  )
}

function DiagnosticRow({ entry }: { entry: ParsedDiagnosticEntry }) {
  if (!entry.event && !entry.pluginId && !entry.reason && !entry.timestamp) {
    return (
      <pre className="px-2.5 py-1.5 font-mono text-[11px] leading-5 break-all whitespace-pre-wrap">
        {entry.raw}
      </pre>
    )
  }

  return (
    <div
      className={cn(
        "flex flex-wrap items-baseline gap-x-2 gap-y-0.5 px-2.5 py-1.5 text-xs",
        entry.severity === "security" && "bg-destructive/5",
        entry.severity === "error" && "bg-amber-500/5",
      )}
    >
      {entry.timestamp && (
        <span className="text-muted-foreground shrink-0 font-mono text-[11px] tabular-nums">
          {entry.timestamp}
        </span>
      )}
      {entry.event && (
        <Badge
          variant={entry.severity === "security" ? "destructive" : "outline"}
          className={cn(
            "h-5 px-1.5 font-mono text-[10px]",
            entry.severity === "error" && "border-amber-400 text-amber-700 dark:text-amber-300",
          )}
        >
          {entry.event}
        </Badge>
      )}
      {entry.pluginId && (
        <span className="font-mono text-[11px] font-medium break-all">
          {entry.pluginId}
          {entry.version ? `@${entry.version}` : ""}
        </span>
      )}
      {entry.reason && (
        <span className="text-muted-foreground min-w-0 flex-1 text-[11px] break-words">
          {entry.reason}
        </span>
      )}
    </div>
  )
}

/** P4 诊断面板：Sidecar 资源监控 + 插件审计日志 + 运行时错误（JSONL 尾部）。 */
export function DiagnosticsPanel() {
  const { t } = useTranslation()
  const { data, services, loading, error, stoppingIds, refresh, stopService } =
    useDiagnosticsController()
  const [query, setQuery] = useState("")
  const [securityOnly, setSecurityOnly] = useState(false)
  const [rawMode, setRawMode] = useState(false)
  const [stopTarget, setStopTarget] = useState<SidecarResourceSnapshot | null>(null)

  const handleCopyLogs = (text: string) => {
    void navigator.clipboard.writeText(text).then(
      () => {
        toast.success(t("extensionCenter.diagnostics.copiedLogs"))
      },
      () => {
        toast.error(t("extensionCenter.diagnostics.copyFailed"))
      },
    )
  }

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative max-w-sm min-w-[12rem] flex-1">
          <Search
            aria-hidden
            className="text-muted-foreground pointer-events-none absolute top-2 left-2.5 size-4"
          />
          <Input
            type="text"
            role="searchbox"
            aria-label={t("extensionCenter.diagnostics.filterPlaceholder")}
            placeholder={t("extensionCenter.diagnostics.filterPlaceholder")}
            className="h-8 pl-8 text-xs"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
        </div>
        <p className="text-muted-foreground hidden text-xs xl:block">
          {t("extensionCenter.diagnostics.hint")}
        </p>
        <div className="ml-auto flex items-center gap-1.5">
          <Button
            type="button"
            variant={securityOnly ? "secondary" : "outline"}
            size="sm"
            aria-pressed={securityOnly}
            onClick={() => setSecurityOnly((prev) => !prev)}
          >
            <ShieldAlert size={13} />
            {securityOnly
              ? t("extensionCenter.diagnostics.filterSecurity")
              : t("extensionCenter.diagnostics.filterAll")}
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            aria-pressed={rawMode}
            onClick={() => setRawMode((prev) => !prev)}
          >
            {rawMode
              ? t("extensionCenter.diagnostics.structuredView")
              : t("extensionCenter.diagnostics.rawView")}
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => void refresh()}
            disabled={loading}
          >
            {loading ? <Loader2 size={13} className="animate-spin" /> : <RefreshCw size={13} />}
            {t("extensionCenter.refresh")}
          </Button>
        </div>
      </div>

      {error ? (
        <FloatingNotice>
          <div className="border-destructive/40 bg-destructive/10 text-destructive flex items-center justify-between gap-3 rounded border p-3 text-xs">
            <p className="min-w-0 flex-1 font-mono break-all">
              [{error.code}] {translateError(t, error, t("extensionCenter.diagnostics.loadFailed"))}
            </p>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={loading}
              onClick={() => void refresh()}
            >
              {t("extensionCenter.retry")}
            </Button>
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
            {services.map((svc) => {
              const stopping = stoppingIds.has(svc.extensionId)
              return (
                <div
                  key={svc.extensionId}
                  className="bg-muted/20 border-border flex items-center justify-between gap-2 rounded border px-3 py-2 text-xs"
                >
                  <div className="flex min-w-0 flex-wrap items-center gap-3 font-mono">
                    <span className="truncate font-sans font-medium" title={svc.extensionId}>
                      {svc.extensionId}
                    </span>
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
                    className="h-7 shrink-0 px-2 text-xs"
                    disabled={stopping}
                    onClick={() => setStopTarget(svc)}
                  >
                    {stopping ? (
                      <Loader2 size={12} className="animate-spin" />
                    ) : (
                      <Square size={12} />
                    )}
                    {t("extensionCenter.diagnostics.sidecarStop")}
                  </Button>
                </div>
              )
            })}
          </div>
        )}
      </section>

      {data ? (
        <>
          <DiagnosticsList
            title={t("extensionCenter.diagnostics.audit")}
            lines={data.audit}
            emptyText={t("extensionCenter.diagnostics.empty")}
            noMatchesText={t("extensionCenter.diagnostics.noMatches")}
            query={query}
            securityOnly={securityOnly}
            rawMode={rawMode}
            onCopy={handleCopyLogs}
            copyLabel={t("extensionCenter.diagnostics.copyLogs")}
          />
          <DiagnosticsList
            title={t("extensionCenter.diagnostics.runtime")}
            lines={data.runtime}
            emptyText={t("extensionCenter.diagnostics.empty")}
            noMatchesText={t("extensionCenter.diagnostics.noMatches")}
            query={query}
            securityOnly={securityOnly}
            rawMode={rawMode}
            onCopy={handleCopyLogs}
            copyLabel={t("extensionCenter.diagnostics.copyLogs")}
          />
        </>
      ) : error ? (
        <div className="border-destructive/40 bg-destructive/5 text-destructive flex items-center justify-between gap-3 rounded-lg border p-4 text-sm">
          <p className="min-w-0 flex-1 break-words">
            {translateError(t, error, t("extensionCenter.diagnostics.loadFailed"))}
          </p>
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={loading}
            onClick={() => void refresh()}
          >
            {t("extensionCenter.retry")}
          </Button>
        </div>
      ) : (
        <div className="space-y-3" aria-busy="true">
          {[0, 1].map((idx) => (
            <div key={idx} className="space-y-2">
              <div className="bg-muted h-4 w-44 animate-pulse rounded" />
              <div className="bg-muted/40 h-24 w-full animate-pulse rounded border" />
            </div>
          ))}
        </div>
      )}

      <DestructiveConfirmDialog
        open={stopTarget !== null}
        onOpenChange={(openDialog) => {
          if (!openDialog) setStopTarget(null)
        }}
        title={t("extensionCenter.diagnostics.sidecarStopConfirmTitle")}
        description={
          stopTarget
            ? t("extensionCenter.diagnostics.sidecarStopConfirmDesc", {
                id: stopTarget.extensionId,
                pid: stopTarget.pid,
                port: stopTarget.port,
              })
            : ""
        }
        consequence={t("extensionCenter.diagnostics.sidecarStopConfirmConsequence")}
        confirmLabel={t("extensionCenter.diagnostics.sidecarStop")}
        cancelLabel={t("extensionCenter.cancel")}
        loading={stopTarget !== null && stoppingIds.has(stopTarget.extensionId)}
        onConfirm={async () => {
          if (!stopTarget) return
          await stopService(stopTarget.extensionId)
        }}
      />
    </div>
  )
}

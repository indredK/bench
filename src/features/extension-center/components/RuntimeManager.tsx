import { useCallback, useEffect, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import { listenToPlatformEvent } from "@/platform/events"
import { Loader2, RefreshCw } from "lucide-react"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogFooter,
} from "@/components/ui/dialog"
import { parseCommandError, translateError, type AppErrorShape } from "@/lib/tauri/errors"
import { manageRuntime } from "@/lib/tauri/commands/extension-center"
import type { RuntimeAction, RuntimeReport, RuntimeRow } from "@/lib/tauri/types/extension-center"
import { selectMetadata, useResolvedLocale } from "../lib/metadata"

type Transfer = {
  id: string
  stage: "check" | "download" | "verify" | "activate"
  received: number
  total: number
}
type Choice = { action: RuntimeAction; row: RuntimeRow }
type Props = {
  packageBytes?: number
  request: { id: string; version: string } | null
  close: () => void
  proceed: (id: string, version: string) => Promise<void>
}
function useEnvironments() {
  const [report, set] = useState<RuntimeReport>()
  const [busy, working] = useState(false)
  const [error, fail] = useState<AppErrorShape | null>(null)
  const [transfer, setTransfer] = useState<Transfer>()
  const lock = useRef(false)
  const mounted = useRef(true)
  const activeOff = useRef<(() => void) | undefined>(undefined)

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
      activeOff.current?.()
      activeOff.current = undefined
    }
  }, [])

  const run = useCallback(async (action: RuntimeAction, ids: string[] = []) => {
    if (lock.current) return
    lock.current = true
    if (mounted.current) {
      working(true)
      fail(null)
      setTransfer(undefined)
    }
    let off: (() => void) | undefined
    let live = true
    try {
      if (ids.length && action !== "remove") {
        off = await listenToPlatformEvent<Transfer>("bench-runtime-progress", ({ payload }) => {
          if (live && mounted.current && ids.includes(payload.id)) setTransfer(payload)
        })
        if (!mounted.current) {
          off?.()
          return
        }
        activeOff.current = off
      }
      const result = await manageRuntime(action, ids)
      if (!mounted.current) return
      set(result)
      return result
    } catch (e) {
      if (mounted.current) fail(parseCommandError(e))
    } finally {
      live = false
      off?.()
      if (activeOff.current === off) activeOff.current = undefined
      lock.current = false
      if (mounted.current) working(false)
    }
  }, [])
  useEffect(() => {
    void run("status")
  }, [run])
  return { report, busy, error, run, transfer }
}
export function RuntimeManager({ request, close, proceed, packageBytes }: Props) {
  const { t } = useTranslation()
  const locale = useResolvedLocale()
  const label = (key: string) => t("extensionCenter.runtime." + key)
  const { report, busy, error, run, transfer } = useEnvironments()
  const [choice, choose] = useState<Choice>()
  const [extras, select] = useState<string[]>([])
  const plan = request ? report?.plugins[request.id] : undefined
  const rows = report?.rows ?? []
  const ids = plan ? [...plan.required, ...extras] : choice ? [choice.row.asset.id] : []
  if (
    ids.some((id) => ["services", "yt-dlp", "pycryptodome", "unicorn"].includes(id)) &&
    !ids.includes("python") &&
    choice?.action !== "remove"
  )
    ids.unshift("python")
  const unsupported =
    !!report &&
    ((!!request && plan?.version !== request.version) ||
      ids.some((id) => !rows.some((r) => r.asset.id === id)))
  const needed = rows.filter((r) => ids.includes(r.asset.id) && (!r.ready || choice?.row === r))
  const action = choice?.action ?? "install"
  const size = (n: number) =>
    n < 104858
      ? n.toLocaleString(locale) + " B"
      : new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(n / 1048576) + " MiB"
  const total = needed.reduce((sum, r) => sum + (r.cached ? 0 : r.asset.bytes), 0)
  const knownSize =
    packageBytes !== undefined && Number.isSafeInteger(packageBytes) && packageBytes > 0
  const reuse = rows.filter((r) => ids.includes(r.asset.id) && r.ready).length
  const fromCache = needed.filter((r) => r.cached).length
  const confirm = async () => {
    if (busy || unsupported || !report) return
    if (
      needed.length &&
      !(await run(
        action,
        needed.map((r) => r.asset.id),
      ))
    )
      return
    choose(undefined)
    if (request) {
      close()
      await proceed(request.id, request.version)
    }
  }
  const summary = (r: RuntimeRow) => (
    <div className="min-w-0 flex-1 text-sm">
      <strong>
        {label(r.asset.id)} · {r.asset.version}
      </strong>
      <div className="text-muted-foreground text-xs">{label(r.asset.id + "Use")}</div>
      <div className="text-xs break-words">
        {label(r.ready ? "ready" : r.installed ? "broken" : r.cached ? "cached" : "missing")} ·{" "}
        {size(r.ready ? r.size : r.asset.bytes)} {r.users.length > 0 && " · " + r.users.join(", ")}
      </div>
    </div>
  )
  const notice = (
    <>
      {busy && (
        <div role="status" className="space-y-1.5 text-xs">
          <div className="flex items-center gap-2">
            <Loader2 size={14} className="animate-spin" />
            {transfer ? (
              <>
                {needed.findIndex((r) => r.asset.id === transfer.id) + 1}/{needed.length} ·{" "}
                {label(transfer.id)} · {label("phase" + transfer.stage)}
                {transfer.stage === "download" && transfer.total > 0 && (
                  <span className="ml-auto tabular-nums">
                    {size(transfer.received)} / {size(transfer.total)} ·{" "}
                    {Math.floor((transfer.received * 100) / transfer.total)}%
                  </span>
                )}
              </>
            ) : (
              label("working")
            )}
          </div>
          <progress
            aria-label={label("title")}
            className="[&::-webkit-progress-bar]:bg-muted [&::-webkit-progress-value]:bg-primary [&::-moz-progress-bar]:bg-primary block h-2 w-full appearance-none overflow-hidden rounded-full [&::-webkit-progress-bar]:rounded-full [&::-webkit-progress-value]:rounded-full"
            max={transfer?.total || 1}
            value={
              transfer?.stage === "download" && transfer.total > 0 ? transfer.received : undefined
            }
          />
        </div>
      )}
      {error && (
        <div
          role="alert"
          className="border-destructive/40 bg-destructive/10 text-destructive flex items-center justify-between gap-3 rounded-md border px-3 py-2 text-xs break-all"
        >
          <span className="min-w-0 flex-1">{translateError(t, error)}</span>
          <Button
            variant="outline"
            size="sm"
            disabled={busy}
            onClick={() => {
              choose(undefined)
              void run("status")
            }}
          >
            {label("refresh")}
          </Button>
        </div>
      )}
    </>
  )
  return (
    <>
      {!request && (
        <div className="h-full space-y-2 overflow-auto pr-1">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-sm font-semibold">
              {label("title")} · {size(rows.reduce((acc, r) => acc + r.size, 0))}
            </h2>
            <Button
              className="ml-auto"
              size="sm"
              variant="outline"
              disabled={busy}
              onClick={() => void run("status")}
            >
              <RefreshCw size={13} className={busy ? "animate-spin" : ""} />
              {label("refresh")}
            </Button>
          </div>
          {!choice && notice}
          {report && (
            <details className="text-muted-foreground text-xs">
              <summary className="cursor-pointer">
                {label("history")} · {label("cache")} {size(report.cacheBytes)}
              </summary>
              <p className="mt-2">{label("help")}</p>
              <p className="mb-2 break-all select-text">{report.root}</p>
              {report.history.map((e, i) => (
                <p key={i}>
                  {new Date(e.time * 1000).toLocaleString(locale)} · {label(e.action)} · {e.id}{" "}
                  {e.version}
                </p>
              ))}
              {!report.history.length && <p>{label("empty")}</p>}
            </details>
          )}
          {rows.map((r) => (
            <section
              key={r.asset.id}
              className="flex flex-wrap items-center gap-3 rounded-lg border px-3 py-2"
            >
              {summary(r)}
              <details className="text-muted-foreground max-w-full text-xs break-all">
                <summary>{label("source")}</summary>
                {r.asset.source}
                <br />
                {r.asset.license}
                <br />
                {label("hash")} {r.asset.sha}
              </details>
              <Button
                size="sm"
                variant="outline"
                disabled={busy}
                onClick={() => choose({ row: r, action: r.installed ? "repair" : "install" })}
              >
                {label(r.installed ? "repair" : r.previous ? "upgrade" : "install")}
              </Button>
              {r.installed && (
                <Button
                  size="sm"
                  variant="outline"
                  disabled={
                    busy ||
                    !!r.users.length ||
                    (r.asset.id === "python" &&
                      rows.some(
                        (x) =>
                          x.installed &&
                          ["yt-dlp", "services", "pycryptodome", "unicorn"].includes(x.asset.id),
                      ))
                  }
                  onClick={() => choose({ row: r, action: "remove" })}
                >
                  {label("remove")}
                </Button>
              )}
            </section>
          ))}
        </div>
      )}
      <Dialog
        open={!!request || !!choice}
        onOpenChange={(open) => {
          if (!open && !busy) {
            choose(undefined)
            close()
          }
        }}
      >
        <DialogContent className="max-h-[85vh] overflow-auto">
          <DialogTitle>
            {label("title")} · {request?.id ?? choice?.row.asset.id}
          </DialogTitle>
          <DialogDescription>
            {plan ? selectMetadata(locale, plan) : label("help")}
          </DialogDescription>
          {action !== "remove" && needed.length > 0 && (
            <p className="text-muted-foreground text-xs">{label("steps")}</p>
          )}
          {notice}
          {unsupported ? (
            <p role="alert">{label("unsupported")}</p>
          ) : (
            <>
              {plan && plan.required.length === 0 && <p>{label("none")}</p>}
              {rows
                .filter((r) => ids.includes(r.asset.id) || plan?.optional.includes(r.asset.id))
                .map((r) => (
                  <div key={r.asset.id} className="flex items-center gap-2 rounded-lg border p-2">
                    {plan?.optional.includes(r.asset.id) && (
                      <label className="text-xs">
                        <input
                          type="checkbox"
                          disabled={busy || r.ready}
                          checked={r.ready || extras.includes(r.asset.id)}
                          onChange={(e) =>
                            select(
                              e.target.checked
                                ? [...extras, r.asset.id]
                                : extras.filter((x) => x !== r.asset.id),
                            )
                          }
                        />{" "}
                        {label("optional")}
                      </label>
                    )}
                    {summary(r)}
                  </div>
                ))}
              {request && report && (
                <dl className="grid grid-cols-[1fr_auto] gap-x-3 gap-y-1 text-sm">
                  <dt>{t("extensionCenter.runtime.packageBytes")}</dt>
                  <dd>
                    {knownSize ? size(packageBytes) : t("extensionCenter.runtime.unknownSize")}
                  </dd>
                  <dt>{t("extensionCenter.runtime.reuseCount")}</dt>
                  <dd>{reuse}</dd>
                  <dt>{t("extensionCenter.runtime.fromCache")}</dt>
                  <dd>{fromCache}</dd>
                  <dt>{t("extensionCenter.runtime.netBytes")}</dt>
                  <dd>
                    {knownSize
                      ? size(packageBytes + total)
                      : t("extensionCenter.runtime.unknownSize")}
                  </dd>
                </dl>
              )}
              {report && (
                <p className="text-sm">
                  {action === "remove"
                    ? label("retire")
                    : label("download") + " " + size(total) + " · " + label("scope")}
                </p>
              )}
            </>
          )}
          <DialogFooter>
            <Button
              disabled={busy}
              variant="outline"
              onClick={() => {
                choose(undefined)
                close()
              }}
            >
              {label("cancel")}
            </Button>
            <Button
              variant={action === "remove" ? "destructive" : "default"}
              disabled={busy || !report || unsupported || !!error}
              onClick={() => void confirm()}
            >
              {busy && <Loader2 size={14} className="animate-spin" />}
              {label(request ? (needed.length ? "continue" : "next") : action)}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}

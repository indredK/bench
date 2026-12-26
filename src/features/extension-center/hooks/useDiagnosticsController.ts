/**
 * Diagnostics Controller / 诊断面板控制器: orchestrate audit/runtime logs & sidecars.
 */
import { useCallback, useEffect, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import { useGuardedAsync, useGuardedAsyncSet } from "@/hooks/useGuardedAsync"
import {
  getExtensionDiagnostics,
  listRunningExtensionServices,
  stopHostExtensionService,
} from "@/lib/tauri/commands/extension-center"
import { parseCommandError, translateError, type AppErrorShape } from "@/lib/tauri/errors"
import type {
  ExtensionDiagnostics,
  SidecarResourceSnapshot,
} from "@/lib/tauri/types/extension-center"

export interface ParsedDiagnosticEntry {
  raw: string
  timestamp: string | null
  event: string | null
  pluginId: string | null
  version: string | null
  reason: string | null
  severity: "security" | "error" | "info"
}

const SECURITY_EVENTS = new Set(["verify_fail", "acl_deny", "revoke_hit"])
const ERROR_EVENTS = new Set(["window-error", "unhandledrejection", "console.error", "error"])

/** Parse a single JSONL audit or runtime diagnostic line into a structured view. */
export function parseDiagnosticLine(raw: string): ParsedDiagnosticEntry {
  try {
    const parsed: unknown = JSON.parse(raw)
    if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
      const record = parsed as Record<string, unknown>
      const event =
        typeof record.event === "string"
          ? record.event
          : typeof record.kind === "string"
            ? record.kind
            : typeof record.type === "string"
              ? record.type
              : null
      const timestamp =
        typeof record.ts === "string"
          ? record.ts
          : typeof record.timestamp === "string"
            ? record.timestamp
            : null
      const pluginId =
        typeof record.id === "string"
          ? record.id
          : typeof record.extensionId === "string"
            ? record.extensionId
            : typeof record.pluginId === "string"
              ? record.pluginId
              : null
      const version = typeof record.version === "string" ? record.version : null
      const reason =
        typeof record.reason === "string"
          ? record.reason
          : typeof record.message === "string"
            ? record.message
            : typeof record.error === "string"
              ? record.error
              : null
      const severity: ParsedDiagnosticEntry["severity"] =
        event && SECURITY_EVENTS.has(event)
          ? "security"
          : (event && ERROR_EVENTS.has(event)) || (reason && /error|fail|deny|revok/i.test(reason))
            ? "error"
            : "info"
      return { raw, timestamp, event, pluginId, version, reason, severity }
    }
  } catch {
    // Non-JSON line falls back to raw display.
  }
  return {
    raw,
    timestamp: null,
    event: null,
    pluginId: null,
    version: null,
    reason: null,
    severity: /error|fail|deny|revok/i.test(raw) ? "error" : "info",
  }
}

export function useDiagnosticsController() {
  const { t } = useTranslation()
  const [data, setData] = useState<ExtensionDiagnostics | null>(null)
  const [services, setServices] = useState<SidecarResourceSnapshot[]>([])
  const [error, setError] = useState<AppErrorShape | null>(null)
  const { pending: loading, run: runRefresh } = useGuardedAsync()
  const { pendingKeys: stoppingIds, run: runStop } = useGuardedAsyncSet<string>()
  const mountedRef = useRef(true)
  const requestRef = useRef(0)

  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
    }
  }, [])

  const refresh = useCallback(async () => {
    await runRefresh(async () => {
      const requestId = ++requestRef.current
      if (mountedRef.current) setError(null)
      try {
        const [diag, running] = await Promise.all([
          getExtensionDiagnostics(),
          listRunningExtensionServices(),
        ])
        if (!mountedRef.current || requestRef.current !== requestId) return
        setData(diag)
        setServices(running)
      } catch (rawError) {
        if (!mountedRef.current || requestRef.current !== requestId) return
        setError(parseCommandError(rawError))
      }
    })
  }, [runRefresh])

  const stopService = useCallback(
    async (extensionId: string) => {
      const stopped = await runStop(extensionId, async () => {
        try {
          await stopHostExtensionService(extensionId)
          if (!mountedRef.current) return true
          toast.success(t("extensionCenter.diagnostics.sidecarStopped"))
          return true
        } catch (rawError) {
          if (!mountedRef.current) return false
          const parsed = parseCommandError(rawError)
          setError(parsed)
          toast.error(translateError(t, parsed, t("extensionCenter.diagnostics.sidecarStopFailed")))
          return false
        }
      })
      if (stopped && mountedRef.current) {
        await refresh()
      }
      return Boolean(stopped)
    },
    [refresh, runStop, t],
  )

  useEffect(() => {
    void refresh()
  }, [refresh])

  return {
    data,
    services,
    loading,
    error,
    stoppingIds,
    refresh,
    stopService,
  }
}

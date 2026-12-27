import { useCallback, useEffect, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import { ArrowRight, CheckCircle2, Loader2, ShieldAlert, XCircle } from "lucide-react"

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
import { groupAclCommands } from "@/features/extension-center/lib/acl-groups"
import { selectMetadata, useResolvedLocale } from "@/features/extension-center/lib/metadata"
import { translateError } from "@/lib/tauri/errors"
import type { MarketInstallPreview } from "@/lib/tauri/types/extension-center"
import { cn } from "@/lib/utils"

export interface BatchUpdateItem {
  id: string
  displayName: string
  currentVersion: string
  targetVersion: string
}

type BatchItemStatus =
  "queued" | "preparing" | "review" | "installing" | "done" | "failed" | "skipped" | "cancelled"

interface BatchItemState extends BatchUpdateItem {
  status: BatchItemStatus
  error?: string
}

interface BatchUpdateDialogProps {
  open: boolean
  items: BatchUpdateItem[]
  onOpenChange: (open: boolean) => void
  onPrepare: (extensionId: string, version: string) => Promise<MarketInstallPreview | null>
  onCommit: (preview: MarketInstallPreview, claimAccepted: boolean) => Promise<boolean>
  onCancelPreview: (reviewId: string) => void
  onComplete: () => void
}

export function BatchUpdateDialog({
  open,
  items,
  onOpenChange,
  onPrepare,
  onCommit,
  onCancelPreview,
  onComplete,
}: BatchUpdateDialogProps) {
  const { t } = useTranslation()
  const locale = useResolvedLocale()
  const [rows, setRows] = useState<BatchItemState[]>([])
  const [started, setStarted] = useState(false)
  const [activeIndex, setActiveIndex] = useState<number>(-1)
  const [activePreview, setActivePreview] = useState<MarketInstallPreview | null>(null)
  const [accepted, setAccepted] = useState(false)
  const [claimed, setClaimed] = useState(false)
  const [submitting, setSubmitting] = useState(false)
  const generation = useRef(0)
  const committing = useRef(false)
  const pending = useRef<string | null>(null)
  const completedAnyRef = useRef(false)
  const wasOpenRef = useRef(false)

  useEffect(() => {
    if (open && !wasOpenRef.current) {
      wasOpenRef.current = true
      setRows(items.map((item) => ({ ...item, status: "queued" })))
      setStarted(false)
      setActiveIndex(-1)
      setActivePreview(null)
      setAccepted(false)
      setClaimed(false)
      setSubmitting(false)
      generation.current++
      committing.current = false
      completedAnyRef.current = false
    } else if (!open && wasOpenRef.current) {
      wasOpenRef.current = false
      generation.current++
    }
  }, [open, items])

  useEffect(() => {
    if (!open) return
    return () => {
      generation.current++
      if (pending.current) onCancelPreview(pending.current)
      pending.current = null
    }
  }, [open, onCancelPreview])

  const advanceTo = useCallback(
    async (nextIndex: number, snapshot: BatchItemState[]) => {
      const run = generation.current
      if (nextIndex >= snapshot.length) {
        setActiveIndex(-1)
        setActivePreview(null)
        return
      }
      const target = snapshot[nextIndex]
      setActiveIndex(nextIndex)
      setActivePreview(null)
      setAccepted(false)
      setClaimed(false)
      setRows((prev) =>
        prev.map((row, idx) => (idx === nextIndex ? { ...row, status: "preparing" } : row)),
      )

      try {
        const preview = await onPrepare(target.id, target.targetVersion)
        if (run !== generation.current) {
          if (preview) onCancelPreview(preview.reviewId)
          return
        }
        if (!preview) {
          const updated = snapshot.map((row, idx) =>
            idx === nextIndex
              ? {
                  ...row,
                  status: "failed" as const,
                  error: t("extensionCenter.market.prepareFailed"),
                }
              : row,
          )
          setRows(updated)
          await advanceTo(nextIndex + 1, updated)
          return
        }
        pending.current = preview.reviewId
        setActivePreview(preview)
        setRows((prev) =>
          prev.map((row, idx) => (idx === nextIndex ? { ...row, status: "review" } : row)),
        )
      } catch (rawError) {
        if (run !== generation.current) return
        const msg = translateError(t, rawError, t("extensionCenter.market.prepareFailed"))
        const updated = snapshot.map((row, idx) =>
          idx === nextIndex ? { ...row, status: "failed" as const, error: msg } : row,
        )
        setRows(updated)
        await advanceTo(nextIndex + 1, updated)
      }
    },
    [onCancelPreview, onPrepare, t],
  )

  const handleStart = () => {
    if (started || rows.length === 0) return
    setStarted(true)
    void advanceTo(0, rows)
  }

  const handleApproveCurrent = async () => {
    if (
      !activePreview ||
      activeIndex < 0 ||
      !canApprove ||
      committing.current ||
      pending.current !== activePreview.reviewId
    )
      return
    const run = generation.current
    committing.current = true
    pending.current = null
    setSubmitting(true)
    setRows((prev) =>
      prev.map((row, idx) => (idx === activeIndex ? { ...row, status: "installing" } : row)),
    )
    let updated: BatchItemState[] = rows
    try {
      const ok = await onCommit(activePreview, claimed)
      if (generation.current !== run) return
      if (ok) completedAnyRef.current = true
      updated = rows.map((row, idx) =>
        idx === activeIndex
          ? {
              ...row,
              status: ok ? ("done" as const) : ("failed" as const),
              error: ok ? undefined : t("extensionCenter.market.commitFailed"),
            }
          : row,
      )
    } catch (rawError) {
      const msg = translateError(t, rawError, t("extensionCenter.market.commitFailed"))
      updated = rows.map((row, idx) =>
        idx === activeIndex ? { ...row, status: "failed" as const, error: msg } : row,
      )
    } finally {
      if (generation.current === run) {
        committing.current = false
        setSubmitting(false)
        setActivePreview(null)
      }
    }
    if (generation.current !== run) return
    setRows(updated)
    await advanceTo(activeIndex + 1, updated)
  }

  const handleSkipCurrent = () => {
    if (activeIndex < 0 || committing.current || !pending.current) return
    onCancelPreview(pending.current)
    pending.current = null
    setActivePreview(null)
    const updated = rows.map((row, idx) =>
      idx === activeIndex ? { ...row, status: "skipped" as const } : row,
    )
    setRows(updated)
    void advanceTo(activeIndex + 1, updated)
  }

  const handleCancelRemaining = () => {
    if (committing.current) return
    generation.current++
    if (pending.current) {
      onCancelPreview(pending.current)
      pending.current = null
      setActivePreview(null)
    }
    setActiveIndex(-1)
    setRows((prev) =>
      prev.map((row) =>
        row.status === "queued" || row.status === "preparing" || row.status === "review"
          ? { ...row, status: "cancelled" }
          : row,
      ),
    )
  }

  const doneCount = rows.filter((r) => r.status === "done").length
  const failedCount = rows.filter((r) => r.status === "failed").length
  const skippedCount = rows.filter((r) => r.status === "skipped" || r.status === "cancelled").length
  const finishedCount = doneCount + failedCount + skippedCount
  const allFinished = started && rows.length > 0 && finishedCount === rows.length
  const inProgress = started && !allFinished

  const notice = activePreview?.requirements
  const validNotice = Boolean(
    notice && notice.version === activePreview?.version && notice.zh.trim() && notice.en.trim(),
  )
  const canApprove = Boolean(
    activePreview &&
    validNotice &&
    accepted &&
    (!activePreview.claimRequired || claimed) &&
    !submitting,
  )

  const handleClose = () => {
    if (committing.current) return
    if (pending.current) onCancelPreview(pending.current)
    pending.current = null
    generation.current++
    if (completedAnyRef.current) onComplete()
    onOpenChange(false)
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        if (!nextOpen) handleClose()
      }}
    >
      <DialogContent className="max-h-[85vh] max-w-lg overflow-y-auto">
        <DialogHeader>
          <DialogTitle>{t("extensionCenter.batchUpdate.title")}</DialogTitle>
          <DialogDescription>{t("extensionCenter.batchUpdate.description")}</DialogDescription>
        </DialogHeader>

        <div className="space-y-3">
          {started && rows.length > 0 && (
            <div className="space-y-1.5">
              <div className="text-muted-foreground flex items-center justify-between text-xs tabular-nums">
                <span>
                  {t("extensionCenter.batchUpdate.progress", {
                    done: finishedCount,
                    total: rows.length,
                  })}
                </span>
                <span>{Math.round((finishedCount / rows.length) * 100)}%</span>
              </div>
              <div className="bg-muted h-1.5 w-full overflow-hidden rounded-full">
                <div
                  className="bg-primary h-full transition-all motion-reduce:transition-none"
                  style={{ width: `${(finishedCount / rows.length) * 100}%` }}
                />
              </div>
            </div>
          )}

          <ul className="divide-y rounded-lg border">
            {rows.map((row) => (
              <li
                key={row.id}
                className="flex items-center justify-between gap-3 px-3 py-2 text-xs"
              >
                <div className="min-w-0 flex-1">
                  <p className="truncate font-medium" title={row.displayName}>
                    {row.displayName}
                  </p>
                  <p className="text-muted-foreground inline-flex items-center gap-1 font-mono text-[11px]">
                    <span>{row.currentVersion}</span>
                    <ArrowRight size={10} aria-hidden />
                    <span className="text-foreground font-medium">{row.targetVersion}</span>
                  </p>
                  {row.error && (
                    <p className="text-destructive mt-0.5 text-[11px] break-words">{row.error}</p>
                  )}
                </div>
                <Badge
                  variant={row.status === "failed" ? "destructive" : "outline"}
                  className={cn(
                    "shrink-0 gap-1 text-[11px]",
                    row.status === "done" &&
                      "border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300",
                    row.status === "review" &&
                      "border-amber-500/35 bg-amber-500/10 text-amber-700 dark:text-amber-300",
                  )}
                >
                  {(row.status === "preparing" || row.status === "installing") && (
                    <Loader2 size={11} className="animate-spin" />
                  )}
                  {row.status === "done" && <CheckCircle2 size={11} />}
                  {row.status === "failed" && <XCircle size={11} />}
                  {t(`extensionCenter.batchUpdate.status.${row.status}`)}
                </Badge>
              </li>
            ))}
          </ul>

          {activePreview && (
            <div className="bg-muted/30 space-y-2.5 rounded-lg border p-3 text-xs">
              <div className="flex items-center justify-between gap-2">
                <p className="font-semibold">
                  {selectMetadata(
                    locale,
                    { zh: activePreview.displayZh, en: activePreview.displayEn },
                    activePreview.id,
                  )}{" "}
                  <span className="font-mono">v{activePreview.version}</span>
                </p>
                <span className="text-muted-foreground">
                  {activePreview.publisherName ?? t("extensionCenter.market.unknownPublisher")}
                </span>
              </div>

              {validNotice && notice ? (
                <p className="text-muted-foreground leading-relaxed">
                  {selectMetadata(locale, notice)}
                </p>
              ) : (
                <p
                  role="alert"
                  className="border-destructive/40 bg-destructive/10 text-destructive flex items-center gap-1.5 rounded border px-2 py-1.5"
                >
                  <ShieldAlert size={13} className="shrink-0" />
                  {t("extensionCenter.market.runtimeMissing")}
                </p>
              )}

              {activePreview.aclCommands.length > 0 && (
                <div className="flex flex-wrap gap-1">
                  {groupAclCommands(activePreview.aclCommands, activePreview.addedCommands).map(
                    (group) => (
                      <Badge
                        key={group.key}
                        variant="secondary"
                        className={cn(
                          "text-[11px]",
                          group.addedCommands.length > 0 &&
                            "border border-amber-500/40 bg-amber-500/15 text-amber-900 dark:text-amber-200",
                        )}
                      >
                        {t(`extensionCenter.aclGroups.${group.key}`)} ({group.commands.length})
                      </Badge>
                    ),
                  )}
                </div>
              )}

              {activePreview.claimRequired && (
                <label className="flex items-start gap-2 rounded border border-amber-500/40 bg-amber-500/10 p-2 text-amber-900 dark:text-amber-200">
                  <input
                    type="checkbox"
                    className="mt-0.5 shrink-0"
                    disabled={submitting}
                    checked={claimed}
                    onChange={(event) => setClaimed(event.target.checked)}
                  />
                  <span>{t("extensionCenter.market.claimLegacy")}</span>
                </label>
              )}

              {validNotice && (
                <label className="flex items-start gap-2">
                  <input
                    type="checkbox"
                    className="mt-0.5 shrink-0"
                    disabled={submitting}
                    checked={accepted}
                    onChange={(event) => setAccepted(event.target.checked)}
                  />
                  <span>{t("extensionCenter.market.runtimeAccept")}</span>
                </label>
              )}

              <div className="flex justify-end gap-2 pt-1">
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  disabled={submitting}
                  onClick={handleSkipCurrent}
                >
                  {t("extensionCenter.batchUpdate.skip")}
                </Button>
                <Button
                  type="button"
                  size="sm"
                  disabled={!canApprove}
                  onClick={() => void handleApproveCurrent()}
                >
                  {submitting && <Loader2 size={13} className="animate-spin" />}
                  {t("extensionCenter.batchUpdate.approveAndInstall")}
                </Button>
              </div>
            </div>
          )}

          {allFinished && (
            <p role="status" className="text-muted-foreground text-xs font-medium">
              {t("extensionCenter.batchUpdate.summary", {
                done: doneCount,
                failed: failedCount,
                skipped: skippedCount,
              })}
            </p>
          )}
        </div>

        <DialogFooter>
          {!started ? (
            <>
              <Button type="button" variant="ghost" onClick={handleClose}>
                {t("extensionCenter.cancel")}
              </Button>
              <Button type="button" disabled={rows.length === 0} onClick={handleStart}>
                {t("extensionCenter.batchUpdate.start")}
              </Button>
            </>
          ) : inProgress ? (
            <Button
              type="button"
              variant="outline"
              disabled={submitting}
              onClick={handleCancelRemaining}
            >
              {t("extensionCenter.batchUpdate.cancelRemaining")}
            </Button>
          ) : (
            <Button type="button" onClick={handleClose}>
              {t("extensionCenter.batchUpdate.close")}
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

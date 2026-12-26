import { useEffect, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import { ArrowLeft, ExternalLink, X } from "lucide-react"

import { Button } from "@/components/ui/button"
import {
  hideAllEmbeddedExtensions,
  openEmbeddedExtension,
  setEmbeddedExtensionBounds,
} from "@/lib/tauri/commands/extension-center"
import { getErrorMessage, translateError } from "@/lib/tauri/errors"
import { cn } from "@/lib/utils"
import type { EmbeddedBounds, ExtensionSummary } from "@/lib/tauri/types/extension-center"
import { selectMetadata, useResolvedLocale } from "@/features/extension-center/lib/metadata"

interface EmbeddedExtensionStageProps {
  openTabs: ExtensionSummary[]
  activeId: string
  onSelectTab: (id: string) => void
  onCloseTab: (id: string) => void
  onPopOut: (id: string) => void
  onOpened?: (id: string) => void
  onBack: () => void
}

function measureBounds(el: HTMLElement): EmbeddedBounds {
  const rect = el.getBoundingClientRect()
  return {
    x: Math.round(rect.left),
    y: Math.round(rect.top),
    width: Math.max(120, Math.round(rect.width)),
    height: Math.max(120, Math.round(rect.height)),
  }
}

export function EmbeddedExtensionStage({
  openTabs,
  activeId,
  onSelectTab,
  onCloseTab,
  onPopOut,
  onOpened,
  onBack,
}: EmbeddedExtensionStageProps) {
  const { t, i18n } = useTranslation()
  const locale = useResolvedLocale()
  const [attempt, setAttempt] = useState(0)
  const [failure, setFailure] = useState<{
    id: string
    integrity: boolean
    detail: string | null
  } | null>(null)
  const stageRef = useRef<HTMLDivElement | null>(null)

  useEffect(() => {
    const el = stageRef.current
    if (!el || !activeId) return undefined

    // Native child webviews sit above every DOM layer. Radix portals mount
    // directly under body and keep their overlay until the exit animation ends.
    let generation = 0
    let blocked: boolean | undefined
    let rafId = 0
    const syncVisibility = () => {
      const hasOverlay =
        document.body.querySelector(
          ':scope > [data-slot="dialog-overlay"], :scope > [data-slot="alert-dialog-overlay"], :scope > [data-slot="sheet-overlay"]',
        ) !== null
      if (blocked === hasOverlay) return
      const current = ++generation
      blocked = hasOverlay
      cancelAnimationFrame(rafId)
      if (blocked) {
        void Promise.resolve(hideAllEmbeddedExtensions()).catch(() => {
          // Best-effort hide while host modal is visible.
        })
        return
      }
      rafId = requestAnimationFrame(() => {
        if (blocked || !stageRef.current) return
        setFailure(null)
        void openEmbeddedExtension(activeId, i18n.language, measureBounds(stageRef.current)).then(
          () => {
            if (generation === current) onOpened?.(activeId)
          },
          (error: unknown) => {
            if (generation !== current) return
            const rawMessage = getErrorMessage(error)
            const localized = translateError(t, error)
            setFailure({
              id: activeId,
              integrity: /integrity|bundle file|unlisted|undeclared/i.test(rawMessage),
              detail: localized || rawMessage || null,
            })
          },
        )
      })
    }
    const portals = new MutationObserver(syncVisibility)
    portals.observe(document.body, { childList: true })
    syncVisibility()

    const observer = new ResizeObserver(() => {
      if (blocked || !stageRef.current) return
      const bounds = measureBounds(stageRef.current)
      void Promise.resolve(setEmbeddedExtensionBounds(activeId, bounds)).catch(() => {
        // Ignore transient bounds sync errors when child webview closes.
      })
    })
    observer.observe(el)

    const handleResize = () => {
      if (blocked || !stageRef.current) return
      const bounds = measureBounds(stageRef.current)
      void Promise.resolve(setEmbeddedExtensionBounds(activeId, bounds)).catch(() => {
        // Ignore transient bounds sync errors when child webview closes.
      })
    }
    window.addEventListener("resize", handleResize)

    return () => {
      generation++
      portals.disconnect()
      cancelAnimationFrame(rafId)
      observer.disconnect()
      window.removeEventListener("resize", handleResize)
    }
  }, [activeId, i18n.language, attempt, onOpened, t])

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <div className="border-border bg-muted/30 flex items-center gap-1.5 border-b px-2 py-1.5">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          onClick={onBack}
          className="h-7 px-2 text-xs"
        >
          <ArrowLeft size={14} />
          {t("extensionCenter.embedded.backToCenter")}
        </Button>

        <div className="flex flex-1 items-center gap-1 overflow-x-auto">
          {openTabs.map((item) => {
            const active = item.id === activeId
            const label = selectMetadata(
              locale,
              { zh: item.displayZh, en: item.displayEn },
              item.id,
            )
            return (
              <div
                key={item.id}
                className={cn(
                  "flex items-center gap-1 rounded-md border px-2 py-1 text-xs transition-colors",
                  active
                    ? "bg-background border-border text-foreground font-medium shadow-xs"
                    : "text-muted-foreground hover:bg-muted border-transparent",
                )}
              >
                <button
                  type="button"
                  title={label}
                  onClick={() => onSelectTab(item.id)}
                  className="max-w-36 truncate"
                >
                  {label}
                </button>
                <button
                  type="button"
                  aria-label={t("extensionCenter.embedded.closeTab")}
                  title={t("extensionCenter.embedded.closeTab")}
                  onClick={() => onCloseTab(item.id)}
                  className="text-muted-foreground hover:text-foreground rounded p-0.5"
                >
                  <X size={12} />
                </button>
              </div>
            )
          })}
        </div>

        <Button
          type="button"
          variant="outline"
          size="sm"
          onClick={() => onPopOut(activeId)}
          className="h-7 px-2 text-xs"
        >
          <ExternalLink size={13} />
          {t("extensionCenter.embedded.popOut")}
        </Button>
      </div>

      <div
        ref={stageRef}
        className="bg-background text-muted-foreground flex flex-1 items-center justify-center text-xs"
      >
        {failure?.id === activeId ? (
          <div role="alert" className="flex max-w-md flex-col items-center gap-3 px-4 text-center">
            <p className="text-foreground text-sm">
              {failure.integrity
                ? t("extensionCenter.embedded.integrityFailed")
                : t("extensionCenter.embedded.openFailed")}
            </p>
            {failure.detail && (
              <p className="text-muted-foreground font-mono text-[11px] break-all">
                {t("extensionCenter.embedded.errorDetail", { message: failure.detail })}
              </p>
            )}
            <div className="flex items-center gap-2">
              <Button size="sm" variant="outline" onClick={() => setAttempt((value) => value + 1)}>
                {t("extensionCenter.embedded.retry")}
              </Button>
              <Button size="sm" variant="ghost" onClick={onBack}>
                {t("extensionCenter.embedded.backToCenter")}
              </Button>
            </div>
          </div>
        ) : (
          t("extensionCenter.embedded.stageHint")
        )}
      </div>
    </div>
  )
}

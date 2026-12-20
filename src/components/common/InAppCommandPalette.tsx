/**
 * In-App Command Palette / 窗口内快捷切换面板（⌘K / Ctrl+K）.
 *
 * 仅在 Bench 主窗口内生效，不注册系统级全局热键，不与本机浮引Pro冲突。
 */
import { useEffect, useMemo, useState } from "react"
import { useTranslation } from "react-i18next"
import { useLocation } from "wouter"
import { Search, Blocks, Compass } from "lucide-react"

import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { appFeatures } from "@/features/registry"
import { canUseFeature, canUseTauriCommands } from "@/platform/capabilities"
import {
  listInstalledExtensions,
  type ExtensionSummary,
} from "@/lib/tauri/commands/extension-center"
import { selectMetadata, useResolvedLocale } from "@/features/extension-center/lib/metadata"

export function InAppCommandPalette() {
  const { t } = useTranslation()
  const locale = useResolvedLocale()
  const [, navigate] = useLocation()
  const [open, setOpen] = useState(false)
  const [query, setQuery] = useState("")
  const [extensions, setExtensions] = useState<ExtensionSummary[]>([])

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
        event.preventDefault()
        setOpen((prev) => !prev)
      }
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [])

  useEffect(() => {
    if (!open || !canUseTauriCommands()) return
    void listInstalledExtensions()
      .then((list) => setExtensions(list.filter((item) => item.enabled)))
      .catch(() => setExtensions([]))
  }, [open])

  const normalized = query.trim().toLowerCase()

  const matchedFeatures = useMemo(
    () =>
      appFeatures
        .filter((feature) => canUseFeature(feature))
        .filter((feature) => {
          if (!normalized) return true
          const label = t(feature.labelKey).toLowerCase()
          return label.includes(normalized) || feature.id.toLowerCase().includes(normalized)
        }),
    [normalized, t],
  )

  const matchedExtensions = useMemo(
    () =>
      extensions.filter((item) => {
        if (!normalized) return true
        return (
          item.id.toLowerCase().includes(normalized) ||
          item.displayEn.toLowerCase().includes(normalized) ||
          item.displayZh.toLowerCase().includes(normalized)
        )
      }),
    [extensions, normalized],
  )

  const jumpToFeature = (path: string) => {
    setOpen(false)
    setQuery("")
    navigate(path)
  }

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent className="max-w-md p-4">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2 text-sm">
            <Search size={14} />
            {t("extensionCenter.palette.title")}
          </DialogTitle>
        </DialogHeader>
        <Input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t("extensionCenter.palette.placeholder")}
          autoFocus
        />
        <div className="max-h-72 space-y-3 overflow-y-auto pt-1">
          {matchedFeatures.length > 0 && (
            <div className="space-y-1">
              <div className="text-muted-foreground px-1 text-[11px] font-medium">
                {t("extensionCenter.palette.groupFeatures")}
              </div>
              {matchedFeatures.map((feature) => (
                <button
                  key={feature.id}
                  type="button"
                  onClick={() => jumpToFeature(feature.path)}
                  className="hover:bg-muted flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs"
                >
                  <Compass size={13} className="text-muted-foreground" />
                  <span>{t(feature.labelKey)}</span>
                </button>
              ))}
            </div>
          )}

          {matchedExtensions.length > 0 && (
            <div className="space-y-1">
              <div className="text-muted-foreground px-1 text-[11px] font-medium">
                {t("extensionCenter.palette.groupExtensions")}
              </div>
              {matchedExtensions.map((ext) => (
                <button
                  key={ext.id}
                  type="button"
                  onClick={() => jumpToFeature("/extension-center")}
                  className="hover:bg-muted flex w-full items-center justify-between rounded-md px-2 py-1.5 text-left text-xs"
                >
                  <span className="flex items-center gap-2">
                    <Blocks size={13} className="text-muted-foreground" />
                    {selectMetadata(locale, { zh: ext.displayZh, en: ext.displayEn }, ext.id)}
                  </span>
                  <span className="text-muted-foreground font-mono text-[10px]">{ext.version}</span>
                </button>
              ))}
            </div>
          )}

          {matchedFeatures.length === 0 && matchedExtensions.length === 0 && (
            <p className="text-muted-foreground py-6 text-center text-xs">
              {t("extensionCenter.palette.empty")}
            </p>
          )}
        </div>
      </DialogContent>
    </Dialog>
  )
}

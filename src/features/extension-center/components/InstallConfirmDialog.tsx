import { useState } from "react"
import { useTranslation } from "react-i18next"

import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Button } from "@/components/ui/button"
import type { MarketInstallPreview } from "@/lib/tauri/types/extension-center"
import { selectMetadata, useResolvedLocale } from "../lib/metadata"

/**
 * 信任披露弹窗（A4-1，对标 VS Code publisher trust）：安装前展示
 * 发布者、版本与该插件申请的全部宿主命令（ACL，deny-by-default 网关语义）。
 */
export function InstallConfirmDialog({
  preview,
  installedVersion,
  committing,
  onConfirm,
  onCancel,
}: {
  installedVersion?: string
  preview: MarketInstallPreview | null
  committing: boolean
  onConfirm: (reviewed: MarketInstallPreview) => void
  onCancel: () => void
}) {
  const { t } = useTranslation()
  const locale = useResolvedLocale()
  const [accepted, setAccepted] = useState<MarketInstallPreview | null>(null)
  const notice = preview?.requirements
  const valid =
    !!notice && notice.version === preview?.version && !!notice.zh.trim() && !!notice.en.trim()
  const allowed = valid && accepted === preview && !committing
  return (
    <Dialog open={preview !== null} onOpenChange={(open) => !open && !committing && onCancel()}>
      <DialogContent className="max-h-[85vh] overflow-y-auto">
        <DialogHeader>
          <DialogTitle>
            {installedVersion && installedVersion === preview?.version
              ? t("extensionCenter.market.reinstall")
              : t("extensionCenter.market.trustTitle")}
          </DialogTitle>
          <DialogDescription>
            {preview
              ? t("extensionCenter.market.trustDescription")
                  .replace(
                    "{name}",
                    selectMetadata(
                      locale,
                      { zh: preview.displayZh, en: preview.displayEn },
                      preview.id,
                    ),
                  )
                  .replace("{version}", preview.version)
                  .replace(
                    "{publisher}",
                    preview.publisherName ?? t("extensionCenter.market.unknownPublisher"),
                  )
              : ""}
          </DialogDescription>
        </DialogHeader>
        {preview && (
          <div className="flex flex-col gap-3 text-sm">
            <section className="bg-muted/40 space-y-2 rounded-md border p-3 break-words">
              <h3 className="font-medium">
                {t("extensionCenter.market.runtimeTitle")} ·{" "}
                {preview.sizeBytes.toLocaleString(locale)} B
              </h3>
              {valid ? (
                <>
                  <p>{selectMetadata(locale, notice)}</p>
                  <label className="flex items-start gap-2">
                    <input
                      type="checkbox"
                      className="mt-1 shrink-0"
                      disabled={committing}
                      checked={accepted === preview}
                      onChange={(event) => setAccepted(event.target.checked ? preview : null)}
                    />
                    {t("extensionCenter.market.runtimeAccept")}
                  </label>
                </>
              ) : (
                <p role="alert">{t("extensionCenter.market.runtimeMissing")}</p>
              )}
            </section>
            {installedVersion && (
              <p>
                {installedVersion} → {preview.version} · {t("extensionCenter.market.replaceHint")}
              </p>
            )}
            <div>
              <p className="mb-1 text-xs font-medium">
                {t("extensionCenter.market.requestedPermissions")}
              </p>
              {preview.aclCommands.length === 0 ? (
                <p className="text-muted-foreground rounded border border-dashed p-2 text-xs">
                  {t("extensionCenter.market.noPermissions")}
                </p>
              ) : (
                <ul className="bg-muted/30 max-h-40 overflow-auto rounded border p-2">
                  {preview.aclCommands.map((command) => (
                    <li key={command} className="font-mono text-xs">
                      {command}
                    </li>
                  ))}
                </ul>
              )}
            </div>
            <p className="text-muted-foreground text-xs">{t("extensionCenter.market.trustNote")}</p>
          </div>
        )}
        <DialogFooter>
          <Button variant="ghost" onClick={onCancel} disabled={committing}>
            {t("extensionCenter.cancel")}
          </Button>
          <Button onClick={() => allowed && preview && onConfirm(preview)} disabled={!allowed}>
            {committing
              ? t("extensionCenter.market.installing")
              : t("extensionCenter.market.trustAndInstall")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

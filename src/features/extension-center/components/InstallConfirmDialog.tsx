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
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { groupAclCommands } from "@/features/extension-center/lib/acl-groups"
import type { MarketInstallPreview } from "@/lib/tauri/types/extension-center"
import { cn } from "@/lib/utils"
import { selectMetadata, useResolvedLocale } from "../lib/metadata"

/**
 * 信任披露弹窗（A4-1，对标 VS Code publisher trust）：安装前展示
 * 发布者、版本与该插件申请的全部宿主命令（ACL，deny-by-default 网关语义）。
 */
export function InstallConfirmDialog({
  preview,
  installedVersion,
  committing,
  readOnly = false,
  onConfirm,
  onCancel,
}: {
  installedVersion?: string
  preview: MarketInstallPreview | null
  committing: boolean
  readOnly?: boolean
  onConfirm: (reviewed: MarketInstallPreview, claimAccepted: boolean) => void
  onCancel: () => void
}) {
  const { t } = useTranslation()
  const locale = useResolvedLocale()
  const [accepted, setAccepted] = useState<MarketInstallPreview | null>(null)
  const [claimed, setClaimed] = useState<MarketInstallPreview | null>(null)
  const notice = preview?.requirements
  const valid =
    !!notice && notice.version === preview?.version && !!notice.zh.trim() && !!notice.en.trim()
  const complete =
    !!preview &&
    /^[0-9a-f]{64}$/.test(preview.catalogRevision) &&
    /^[0-9a-f]{64}$/.test(preview.packageSha256) &&
    !!preview.platforms?.length &&
    preview.platforms.every((p) => p === "macos" || p === "windows") &&
    !!preview.hostRequirement?.trim() &&
    Number.isSafeInteger(preview.payloadBytes) &&
    preview.payloadBytes >= 0 &&
    (preview.addedCommands === null || Array.isArray(preview.addedCommands))
  const allowed =
    complete &&
    !readOnly &&
    valid &&
    accepted === preview &&
    (!preview?.claimRequired || claimed === preview) &&
    !committing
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
            <p className="break-all">
              {t("extensionCenter.market.sourceLocation")} <bdi>{preview.sourceLocation}</bdi>
            </p>
            {complete ? (
              <div className="min-w-0 space-y-1 text-xs break-words">
                <p>
                  {t("extensionCenter.market.compatibility")} ·{" "}
                  {preview.platforms.map((p) => (p === "macos" ? "macOS" : "Windows")).join(" / ")}{" "}
                  · {t("extensionCenter.market.hostRequirement")}{" "}
                  <bdi>{preview.hostRequirement}</bdi>
                </p>
                <p>
                  {t("extensionCenter.market.payloadBytes")} ·{" "}
                  {preview.payloadBytes.toLocaleString(locale)} B
                </p>
                <details>
                  <summary className="cursor-pointer">
                    {t("extensionCenter.market.packageProof")}
                  </summary>
                  <dl className="mt-1 space-y-1">
                    <dt>{t("extensionCenter.market.catalogRevision")}</dt>
                    <dd className="font-mono break-all">{preview.catalogRevision}</dd>
                    <dt>{t("extensionCenter.market.zipDigest")}</dt>
                    <dd className="font-mono break-all">{preview.packageSha256}</dd>
                  </dl>
                </details>
              </div>
            ) : (
              <p
                role="alert"
                className="border-destructive/40 bg-destructive/10 text-destructive rounded-md border px-3 py-2 text-xs"
              >
                {t("extensionCenter.market.incompletePreview")}
              </p>
            )}
            {preview.claimRequired && (
              <label className="flex items-start gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-900 dark:text-amber-200">
                <input
                  type="checkbox"
                  className="mt-0.5 shrink-0"
                  disabled={committing}
                  checked={claimed === preview}
                  onChange={(event) => setClaimed(event.target.checked ? preview : null)}
                />
                {t("extensionCenter.market.claimLegacy")}
              </label>
            )}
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
                <p
                  role="alert"
                  className="border-destructive/40 bg-destructive/10 text-destructive rounded-md border px-2.5 py-2 text-xs"
                >
                  {t("extensionCenter.market.runtimeMissing")}
                </p>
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
              {preview.addedCommands === null && (
                <p className="mb-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-2.5 py-1.5 text-xs text-amber-900 dark:text-amber-200">
                  {t("extensionCenter.market.unverifiedPrevious")}
                </p>
              )}
              {preview.aclCommands.length === 0 ? (
                <p className="text-muted-foreground rounded border border-dashed p-2 text-xs">
                  {t("extensionCenter.market.noPermissions")}
                </p>
              ) : (
                <div className="space-y-2">
                  <div className="flex flex-wrap gap-1.5">
                    {groupAclCommands(preview.aclCommands, preview.addedCommands).map((group) => (
                      <Badge
                        key={group.key}
                        variant="secondary"
                        className={cn(
                          "gap-1 text-xs",
                          group.addedCommands.length > 0 &&
                            "border border-amber-500/40 bg-amber-500/15 text-amber-900 dark:text-amber-200",
                        )}
                      >
                        <span>{t(`extensionCenter.aclGroups.${group.key}`)}</span>
                        <span className="font-mono text-[10px] opacity-80">
                          ({group.commands.length})
                        </span>
                      </Badge>
                    ))}
                  </div>
                  <ul className="bg-muted/30 max-h-40 space-y-1 overflow-auto rounded border p-2">
                    {preview.aclCommands.map((command) => (
                      <li key={command} className="font-mono text-xs break-all">
                        {command}
                        {preview.addedCommands?.includes(command) && (
                          <strong className="ml-2 inline-block rounded bg-amber-500/15 px-1.5 py-0.5 font-sans text-[11px] text-amber-900 dark:text-amber-200">
                            {t("extensionCenter.market.addedPermission")}
                          </strong>
                        )}
                      </li>
                    ))}
                  </ul>
                </div>
              )}
            </div>
            <p className="text-muted-foreground text-xs">{t("extensionCenter.market.trustNote")}</p>
          </div>
        )}
        {readOnly && !committing && (
          <p
            role="alert"
            className="border-destructive/40 bg-destructive/10 text-destructive rounded-md border px-3 py-2 text-xs"
          >
            {t("extensionCenter.market.snapshotOnly")}
          </p>
        )}
        <DialogFooter>
          <Button variant="ghost" onClick={onCancel} disabled={committing}>
            {t("extensionCenter.cancel")}
          </Button>
          <Button
            onClick={() => allowed && preview && onConfirm(preview, claimed === preview)}
            disabled={!allowed}
          >
            {committing
              ? t("extensionCenter.market.installing")
              : t("extensionCenter.market.trustAndInstall")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

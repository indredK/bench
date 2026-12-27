import { useEffect } from "react"
import { useTranslation } from "react-i18next"
import {
  ArrowRight,
  CheckCircle2,
  HardDrive,
  Loader2,
  ShieldAlert,
  ShieldCheck,
  XCircle,
} from "lucide-react"

import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Sheet, SheetContent, SheetDescription, SheetTitle } from "@/components/ui/sheet"
import { formatBytes, groupAclCommands } from "@/features/extension-center/lib/acl-groups"
import { platformNames } from "@/features/extension-center/lib/discovery"
import { selectMetadata, useResolvedLocale } from "@/features/extension-center/lib/metadata"
import { latestInstallable } from "@/features/extension-center/lib/versions"
import { translateError, type AppErrorShape } from "@/lib/tauri/errors"
import type {
  ExtensionSummary,
  ExtensionVerifyReport,
  MarketExtensionSummary,
  PluginDataAccounting,
} from "@/lib/tauri/types/extension-center"
import { cn } from "@/lib/utils"

interface PluginDetailSheetProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  installed?: ExtensionSummary
  market?: MarketExtensionSummary
  updateVersion?: string
  busy: boolean
  readOnly: boolean
  storage?: PluginDataAccounting
  storageError?: AppErrorShape | null
  storageLoading: boolean
  onLoadStorage: (pluginId: string) => void
  verifyReport?: ExtensionVerifyReport
  verifyError?: AppErrorShape | null
  verifying: boolean
  onVerify: (pluginId: string) => void
  onOpen: (pluginId: string) => void
  onToggleEnabled: (item: ExtensionSummary) => void
  onInstallOrUpdate: (pluginId: string, version: string) => void
  onUninstall: (item: ExtensionSummary) => void
}

export function PluginDetailSheet({
  open,
  onOpenChange,
  installed,
  market,
  updateVersion,
  busy,
  readOnly,
  storage,
  storageError,
  storageLoading,
  onLoadStorage,
  verifyReport,
  verifyError,
  verifying,
  onVerify,
  onOpen,
  onToggleEnabled,
  onInstallOrUpdate,
  onUninstall,
}: PluginDetailSheetProps) {
  const { t } = useTranslation()
  const locale = useResolvedLocale()
  const pluginId = installed?.id ?? market?.id

  useEffect(() => {
    if (open && installed && !storage && !storageLoading && !storageError) {
      onLoadStorage(installed.id)
    }
  }, [open, installed, storage, storageLoading, storageError, onLoadStorage])

  if (!pluginId) return null

  const displayName = selectMetadata(
    locale,
    {
      zh: installed?.displayZh ?? market?.displayZh,
      en: installed?.displayEn ?? market?.displayEn,
    },
    pluginId,
  )
  const description = selectMetadata(locale, {
    zh: installed?.descriptionZh ?? market?.descriptionZh,
    en: installed?.descriptionEn ?? market?.descriptionEn,
  })
  const latest = market ? latestInstallable(market) : undefined
  const platforms = installed?.platforms ?? market?.discovery?.platforms
  const enginesBench = installed?.enginesBench ?? latest?.enginesBench
  const aclCommands = installed?.aclCommands ?? []
  const aclGroups = groupAclCommands(aclCommands)

  const receiptLabel = !installed
    ? null
    : installed.distribution === "bundled"
      ? t("extensionCenter.detail.receiptBundled")
      : installed.receiptOfficial
        ? t("extensionCenter.detail.receiptOfficial")
        : installed.receiptChannel
          ? `${t("extensionCenter.detail.receiptThirdParty")} (${installed.receiptChannel})`
          : t("extensionCenter.detail.receiptUnclaimed")

  const storageSegments = storage
    ? [
        {
          key: "code",
          label: t("extensionCenter.storage.code"),
          bytes: storage.codeBytes,
          color: "bg-primary",
        },
        {
          key: "config",
          label: t("extensionCenter.storage.config"),
          bytes: storage.configBytes,
          color: "bg-sky-500",
        },
        {
          key: "userData",
          label: t("extensionCenter.storage.userData"),
          bytes: storage.userDataBytes,
          color: "bg-emerald-500",
        },
        {
          key: "cache",
          label: t("extensionCenter.storage.cache"),
          bytes: storage.cacheBytes,
          color: "bg-amber-500",
        },
        {
          key: "sharedRuntime",
          label: t("extensionCenter.storage.sharedRuntime"),
          bytes: storage.sharedRuntimeBytes,
          color: "bg-violet-500",
        },
      ]
    : []
  const storageTotal = storageSegments.reduce((sum, seg) => sum + seg.bytes, 0)

  const verifyChecks = verifyReport
    ? [
        {
          key: "manifest",
          label: t("extensionCenter.detail.checkManifest"),
          ok: verifyReport.manifestValid,
        },
        {
          key: "platform",
          label: t("extensionCenter.detail.checkPlatform"),
          ok: verifyReport.platformSupported,
        },
        {
          key: "engine",
          label: t("extensionCenter.detail.checkEngine"),
          ok: verifyReport.engineCompatible,
        },
        {
          key: "signature",
          label: t("extensionCenter.detail.checkSignature"),
          ok: verifyReport.signatureVerified,
        },
        {
          key: "files",
          label: t("extensionCenter.detail.checkFiles"),
          ok: verifyReport.filesVerified,
        },
        {
          key: "revoked",
          label: t("extensionCenter.detail.checkNotRevoked"),
          ok: !verifyReport.revoked,
        },
      ]
    : []

  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent className="w-[min(460px,calc(100vw-2rem))] gap-0 p-0">
        <div className="border-border shrink-0 space-y-2 border-b px-5 py-4 pr-12">
          <div className="flex flex-wrap items-center gap-2">
            <SheetTitle className="truncate text-base font-semibold" title={displayName}>
              {displayName}
            </SheetTitle>
            {installed?.revoked ? (
              <Badge variant="destructive">{t("extensionCenter.market.revoked")}</Badge>
            ) : installed ? (
              <Badge
                variant="outline"
                className={cn(
                  installed.enabled
                    ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
                    : "border-amber-500/35 bg-amber-500/10 text-amber-700 dark:text-amber-300",
                )}
              >
                {installed.enabled ? t("extensionCenter.enabled") : t("extensionCenter.disabled")}
              </Badge>
            ) : null}
            {installed && !installed.compatible && (
              <Badge variant="destructive">{t("extensionCenter.incompatible")}</Badge>
            )}
          </div>
          <SheetDescription className="font-mono text-xs">{pluginId}</SheetDescription>
          <p className="text-muted-foreground text-xs leading-relaxed break-words">
            {description || t("extensionCenter.detail.noDescription")}
          </p>

          <div className="flex flex-wrap items-center gap-1.5 pt-1">
            {installed && (
              <Button
                type="button"
                size="sm"
                variant="default"
                disabled={
                  busy || !installed.enabled || !installed.compatible || Boolean(installed.revoked)
                }
                onClick={() => {
                  onOpenChange(false)
                  onOpen(installed.id)
                }}
              >
                {t("extensionCenter.open")}
              </Button>
            )}
            {updateVersion && !readOnly && (
              <Button
                type="button"
                size="sm"
                variant={installed ? "secondary" : "default"}
                disabled={busy}
                onClick={() => {
                  onOpenChange(false)
                  onInstallOrUpdate(pluginId, updateVersion)
                }}
              >
                {installed
                  ? t("extensionCenter.market.update")
                  : t("extensionCenter.market.install")}
              </Button>
            )}
            {!installed &&
              latest?.compatible &&
              !latest.platformUnsupported &&
              !latest.runtimeUnavailable &&
              !readOnly && (
                <Button
                  type="button"
                  size="sm"
                  disabled={busy}
                  onClick={() => {
                    onOpenChange(false)
                    onInstallOrUpdate(pluginId, latest.version)
                  }}
                >
                  {t("extensionCenter.market.install")}
                </Button>
              )}
            {installed && (
              <>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={busy || Boolean(installed.revoked)}
                  onClick={() => onToggleEnabled(installed)}
                >
                  {installed.enabled ? t("extensionCenter.disable") : t("extensionCenter.enable")}
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                  disabled={busy}
                  onClick={() => {
                    onOpenChange(false)
                    onUninstall(installed)
                  }}
                >
                  {t("extensionCenter.uninstall")}
                </Button>
              </>
            )}
          </div>
        </div>

        <div className="min-h-0 flex-1 divide-y overflow-y-auto px-5">
          <section className="space-y-2 py-4">
            <h3 className="text-muted-foreground text-[11px] font-semibold tracking-wide uppercase">
              {t("extensionCenter.detail.overview")}
            </h3>
            <dl className="grid grid-cols-[7.5rem_minmax(0,1fr)] gap-x-3 gap-y-1.5 text-xs">
              <dt className="text-muted-foreground">{t("extensionCenter.detail.version")}</dt>
              <dd className="inline-flex items-center gap-1 font-mono">
                {installed ? installed.version : (latest?.version ?? "—")}
                {installed && updateVersion && (
                  <>
                    <ArrowRight size={11} className="text-muted-foreground" aria-hidden />
                    <span className="text-primary font-semibold">{updateVersion}</span>
                  </>
                )}
              </dd>

              <dt className="text-muted-foreground">{t("extensionCenter.detail.publisher")}</dt>
              <dd className="break-words">
                {market?.publisherName ?? t("extensionCenter.market.unknownPublisher")}
              </dd>

              {installed && (
                <>
                  <dt className="text-muted-foreground">
                    {t("extensionCenter.detail.distribution")}
                  </dt>
                  <dd>
                    {installed.distribution === "bundled"
                      ? t("extensionCenter.distribution.bundled")
                      : t("extensionCenter.distribution.market")}
                  </dd>
                </>
              )}

              {platforms && platforms.length > 0 && (
                <>
                  <dt className="text-muted-foreground">{t("extensionCenter.detail.platforms")}</dt>
                  <dd>{platformNames(platforms)}</dd>
                </>
              )}

              {enginesBench && (
                <>
                  <dt className="text-muted-foreground">
                    {t("extensionCenter.detail.hostRequirement")}
                  </dt>
                  <dd className="font-mono">{enginesBench}</dd>
                </>
              )}

              {installed?.expiresAt && (
                <>
                  <dt className="text-muted-foreground">{t("extensionCenter.detail.expiresAt")}</dt>
                  <dd className="font-mono">
                    {Number.isNaN(Date.parse(installed.expiresAt))
                      ? installed.expiresAt
                      : new Date(installed.expiresAt).toLocaleDateString(locale)}
                  </dd>
                </>
              )}
            </dl>
          </section>

          {installed && (
            <section className="space-y-3 py-4">
              <div className="flex items-center justify-between gap-2">
                <h3 className="text-muted-foreground text-[11px] font-semibold tracking-wide uppercase">
                  {t("extensionCenter.detail.trustSection")}
                </h3>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  className="h-7 px-2.5 text-xs"
                  disabled={verifying}
                  onClick={() => onVerify(installed.id)}
                >
                  {verifying ? (
                    <Loader2 size={12} className="animate-spin" />
                  ) : (
                    <ShieldCheck size={12} />
                  )}
                  {verifying
                    ? t("extensionCenter.detail.verifying")
                    : t("extensionCenter.detail.verifyBtn")}
                </Button>
              </div>

              <div className="flex flex-wrap items-center gap-1.5 text-xs">
                {receiptLabel && <Badge variant="secondary">{receiptLabel}</Badge>}
                <Badge
                  variant="outline"
                  className={cn(
                    installed.hasSigner
                      ? "border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
                      : "text-muted-foreground",
                  )}
                >
                  {installed.hasSigner
                    ? t("extensionCenter.detail.signerPresent")
                    : t("extensionCenter.detail.signerMissing")}
                </Badge>
                {typeof installed.fileCount === "number" && (
                  <Badge variant="outline" className="font-mono tabular-nums">
                    {t("extensionCenter.detail.fileCountBadge", { count: installed.fileCount })}
                  </Badge>
                )}
              </div>

              {verifyError && (
                <div
                  role="alert"
                  className="border-destructive/40 bg-destructive/10 text-destructive rounded-md border px-3 py-2 text-xs break-words"
                >
                  [{verifyError.code}]{" "}
                  {translateError(t, verifyError, t("extensionCenter.detail.verifyError"))}
                </div>
              )}

              {verifyReport && (
                <div
                  className={cn(
                    "space-y-2.5 rounded-lg border p-3 text-xs",
                    verifyReport.ok
                      ? "border-emerald-500/35 bg-emerald-500/5"
                      : "border-destructive/40 bg-destructive/5",
                  )}
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-1.5 font-medium">
                      {verifyReport.ok ? (
                        <CheckCircle2
                          size={14}
                          className="text-emerald-600 dark:text-emerald-400"
                        />
                      ) : (
                        <ShieldAlert size={14} className="text-destructive" />
                      )}
                      <span>
                        {verifyReport.ok
                          ? t("extensionCenter.detail.verifyPassed")
                          : t("extensionCenter.detail.verifyFailed")}
                      </span>
                    </div>
                    <span className="text-muted-foreground font-mono text-[10px] tabular-nums">
                      {t("extensionCenter.detail.checkedAt", {
                        time: new Date(verifyReport.checkedAtUnix * 1000).toLocaleTimeString(
                          locale,
                        ),
                      })}
                    </span>
                  </div>

                  <div className="grid grid-cols-2 gap-1.5">
                    {verifyChecks.map((check) => (
                      <div
                        key={check.key}
                        className="bg-background/70 flex items-center gap-1.5 rounded border px-2 py-1 text-[11px]"
                      >
                        {check.ok ? (
                          <CheckCircle2
                            size={12}
                            className="shrink-0 text-emerald-600 dark:text-emerald-400"
                          />
                        ) : (
                          <XCircle size={12} className="text-destructive shrink-0" />
                        )}
                        <span className="truncate">{check.label}</span>
                      </div>
                    ))}
                  </div>

                  <p className="text-muted-foreground font-mono text-[11px] tabular-nums">
                    {t("extensionCenter.detail.filesSummary", {
                      count: verifyReport.fileCount,
                      size: formatBytes(verifyReport.totalBytes, locale),
                    })}
                  </p>

                  {verifyReport.errorCode && (
                    <p className="text-destructive font-mono text-[11px] break-all">
                      [{verifyReport.errorCode}]{" "}
                      {translateError(t, {
                        code: verifyReport.errorCode,
                        message: verifyReport.errorMessage ?? verifyReport.errorCode,
                      })}
                    </p>
                  )}
                </div>
              )}
            </section>
          )}

          {installed && (
            <section className="space-y-2.5 py-4">
              <h3 className="text-muted-foreground text-[11px] font-semibold tracking-wide uppercase">
                {t("extensionCenter.detail.permissionsSection")}
              </h3>
              {aclCommands.length === 0 ? (
                <p className="text-muted-foreground rounded-md border border-dashed px-3 py-2 text-xs">
                  {t("extensionCenter.market.noPermissions")}
                </p>
              ) : (
                <div className="space-y-2">
                  <div className="flex flex-wrap gap-1.5">
                    {aclGroups.map((group) => (
                      <Badge key={group.key} variant="secondary" className="gap-1 text-xs">
                        <span>{t(`extensionCenter.aclGroups.${group.key}`)}</span>
                        <span className="text-muted-foreground font-mono text-[10px]">
                          ({group.commands.length})
                        </span>
                      </Badge>
                    ))}
                  </div>
                  <details className="text-xs">
                    <summary className="text-muted-foreground hover:text-foreground cursor-pointer">
                      {t("extensionCenter.aclGroups.rawCommands", { count: aclCommands.length })}
                    </summary>
                    <ul className="bg-muted/30 mt-1.5 max-h-36 space-y-0.5 overflow-auto rounded-md border p-2 font-mono text-[11px]">
                      {aclCommands.map((cmd) => (
                        <li key={cmd} className="break-all">
                          {cmd}
                        </li>
                      ))}
                    </ul>
                  </details>
                </div>
              )}
            </section>
          )}

          {installed && (
            <section className="space-y-2.5 py-4">
              <div className="flex items-center justify-between gap-2">
                <h3 className="text-muted-foreground flex items-center gap-1.5 text-[11px] font-semibold tracking-wide uppercase">
                  <HardDrive size={12} />
                  {t("extensionCenter.detail.storageSection")}
                </h3>
                {storage && (
                  <span className="font-mono text-xs font-medium tabular-nums">
                    {formatBytes(storageTotal, locale)}
                  </span>
                )}
              </div>

              {storageLoading ? (
                <div className="text-muted-foreground flex items-center gap-2 text-xs">
                  <Loader2 size={13} className="animate-spin" />
                  {t("extensionCenter.storage.loading")}
                </div>
              ) : storageError ? (
                <div className="text-destructive flex items-center justify-between gap-2 text-xs">
                  <span>
                    {translateError(t, storageError, t("extensionCenter.storage.failed"))}
                  </span>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    className="h-6 px-2 text-xs"
                    onClick={() => onLoadStorage(installed.id)}
                  >
                    {t("extensionCenter.retry")}
                  </Button>
                </div>
              ) : storage ? (
                <div className="space-y-2.5">
                  {storageTotal > 0 ? (
                    <div className="bg-muted flex h-2 w-full overflow-hidden rounded-full">
                      {storageSegments
                        .filter((seg) => seg.bytes > 0)
                        .map((seg) => (
                          <div
                            key={seg.key}
                            title={`${seg.label}: ${formatBytes(seg.bytes, locale)}`}
                            className={cn("h-full", seg.color)}
                            style={{ width: `${Math.max(2, (seg.bytes / storageTotal) * 100)}%` }}
                          />
                        ))}
                    </div>
                  ) : (
                    <p className="text-muted-foreground text-xs">
                      {t("extensionCenter.detail.storageEmpty")}
                    </p>
                  )}
                  <dl className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs">
                    {storageSegments.map((seg) => (
                      <div key={seg.key} className="flex items-center justify-between gap-2">
                        <dt className="text-muted-foreground flex items-center gap-1.5 truncate">
                          <span className={cn("size-2 shrink-0 rounded-full", seg.color)} />
                          <span className="truncate">{seg.label}</span>
                        </dt>
                        <dd className="font-mono tabular-nums">{formatBytes(seg.bytes, locale)}</dd>
                      </div>
                    ))}
                  </dl>
                </div>
              ) : null}
            </section>
          )}
        </div>
      </SheetContent>
    </Sheet>
  )
}

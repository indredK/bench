import { FloatingNotice } from "@/components/common/FloatingNotice"
/**
 * Native Apps Section / 自用原生应用: 只做渲染.
 *
 * 私有仓库 indredK/bench-native-apps 的 macOS CI Artifact，由宿主校验后安装；
 * 不依赖付费开发者账号（ad-hoc 签名），因此不属于插件体系，也不进插件市场。
 */
import { useState } from "react"
import { useTranslation } from "react-i18next"
import { ExternalLink, Loader2, Package, RefreshCw, Trash2 } from "lucide-react"

import { DestructiveConfirmDialog } from "@/components/common/DestructiveConfirmDialog"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import type { useNativeAppsController } from "@/features/integrations/hooks/useNativeAppsController"
import type { NativeAppMarketItem } from "@/lib/tauri/types/extension-center"

const appLabelKeys = {
  "local-toolbox": "localToolbox",
  "abb-dev-toolbox": "abbDevToolbox",
} satisfies Record<NativeAppMarketItem["id"], string>

export function NativeAppsSection({
  apps,
  loading,
  error,
  checked,
  checking,
  checkVersions,
  busy,
  refresh,
  runAction,
}: ReturnType<typeof useNativeAppsController>) {
  const blocked = loading || !!busy
  const supported = apps.some((app) => app.supported)
  const { t } = useTranslation()
  const [uninstallTarget, setUninstallTarget] = useState<NativeAppMarketItem | null>(null)
  const uninstallTargetName = uninstallTarget
    ? t(`integrations.nativeApps.apps.${appLabelKeys[uninstallTarget.id]}.name`)
    : ""

  return (
    <section
      className="flex min-h-0 min-w-0 flex-col gap-2 rounded-lg border p-4"
      aria-labelledby="native-apps-heading"
    >
      <div className="flex flex-wrap items-center gap-2">
        <h2 id="native-apps-heading" className="mr-auto text-sm font-semibold">
          {t("integrations.nativeApps.title")}
        </h2>
        {supported && (
          <Button
            size="sm"
            variant="outline"
            disabled={blocked}
            onClick={checkVersions}
            aria-describedby="native-check-hint"
          >
            {checking && <Loader2 className="animate-spin" />}
            {checking
              ? t("integrations.nativeApps.checking")
              : t("integrations.nativeApps.checkVersions")}
          </Button>
        )}
        <Button
          size="icon-sm"
          variant="ghost"
          disabled={blocked}
          onClick={refresh}
          aria-label={t("integrations.refresh")}
          title={t("integrations.refresh")}
        >
          {loading && !checking ? (
            <Loader2 size={14} className="animate-spin" />
          ) : (
            <RefreshCw size={14} />
          )}
        </Button>
      </div>
      {supported && (
        <p id="native-check-hint" className="text-muted-foreground text-xs leading-relaxed">
          {t("integrations.nativeApps.checkHint")}
        </p>
      )}
      <details className="text-muted-foreground text-xs leading-relaxed">
        <summary className="cursor-pointer">{t("integrations.nativeApps.source")}</summary>
        <p className="mt-1">{t("integrations.nativeApps.sourceDisclosure")}</p>
      </details>

      {error && (
        <FloatingNotice>
          {" "}
          <div
            role="alert"
            className="border-destructive/30 bg-destructive/5 text-destructive rounded border p-3 text-sm"
          >
            <p>
              {error.remote
                ? t("integrations.nativeApps.checkFailed")
                : t("integrations.nativeApps.loadFailed")}
            </p>
            <p className="mt-1 font-mono text-xs break-all opacity-80">
              [{error.code}] {error.message}
            </p>
            <Button
              variant="outline"
              size="sm"
              className="mt-2"
              disabled={blocked}
              onClick={error.remote ? checkVersions : refresh}
            >
              {t("integrations.retry")}
            </Button>
          </div>
        </FloatingNotice>
      )}

      {loading && apps.length === 0 && !error ? (
        <div className="text-muted-foreground flex items-center gap-2 py-4 text-sm">
          <Loader2 size={14} className="animate-spin" />
          {t("integrations.loading")}
        </div>
      ) : apps.length === 0 && !error ? (
        <div className="text-muted-foreground rounded border border-dashed p-4 text-center text-sm">
          {t("integrations.nativeApps.empty")}
        </div>
      ) : (
        <div className="divide-y rounded-lg border">
          {apps.map((app) => {
            const action = busy?.id === app.id ? busy.action : null
            const contentKey = appLabelKeys[app.id]
            return (
              <article key={app.id} className="flex min-w-0 flex-col gap-1 px-3 py-2">
                <div className="flex min-w-0 flex-wrap items-center gap-2">
                  <div className="bg-muted flex size-8 shrink-0 items-center justify-center rounded-md">
                    <Package size={16} aria-hidden="true" />
                  </div>
                  <div className="min-w-32 flex-1">
                    <h3 className="text-sm font-medium break-words">
                      {t(`integrations.nativeApps.apps.${contentKey}.name`)}
                    </h3>
                    <p className="text-muted-foreground text-xs break-words">
                      {t(`integrations.nativeApps.apps.${contentKey}.description`)}
                    </p>
                  </div>
                  {!app.supported ? (
                    <Badge variant="outline">{t("integrations.nativeApps.unsupported")}</Badge>
                  ) : app.conflict ? (
                    <Badge variant="destructive">{t("integrations.nativeApps.pathConflict")}</Badge>
                  ) : checked && app.updateAvailable ? (
                    <Badge>{t("integrations.nativeApps.upgrade")}</Badge>
                  ) : app.installed ? (
                    <Badge variant="secondary">{t("integrations.nativeApps.installed")}</Badge>
                  ) : null}
                  <div className="flex shrink-0 items-center gap-1.5">
                    {app.installed && (
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={blocked}
                        onClick={() => runAction(app.id, "open")}
                      >
                        <ExternalLink size={14} />
                        {action === "open"
                          ? t("integrations.nativeApps.opening")
                          : t("integrations.nativeApps.open")}
                      </Button>
                    )}
                    {!app.installed && app.supported && !app.conflict && (
                      <Button
                        size="sm"
                        disabled={blocked}
                        onClick={() => runAction(app.id, "install")}
                      >
                        {action === "install"
                          ? t("integrations.nativeApps.installing")
                          : t("integrations.nativeApps.install")}
                      </Button>
                    )}
                    {app.installed && (
                      <Button
                        size="icon-sm"
                        variant="ghost"
                        className="text-destructive hover:bg-destructive/10 hover:text-destructive"
                        disabled={blocked}
                        onClick={() => setUninstallTarget(app)}
                        aria-label={t("integrations.nativeApps.uninstall")}
                        title={t("integrations.nativeApps.uninstall")}
                      >
                        <Trash2 size={14} />
                      </Button>
                    )}
                  </div>
                </div>
                {app.supported && !app.conflict && (
                  <div
                    className="text-muted-foreground flex h-9 flex-wrap gap-x-3 overflow-y-auto text-xs [overflow-wrap:anywhere] tabular-nums"
                    role="status"
                  >
                    {app.installed && (
                      <span>
                        {t("integrations.nativeApps.localVersion", {
                          version: app.installedVersion ?? t("common.unknown"),
                        })}
                      </span>
                    )}
                    {checked && (
                      <span>
                        {t("integrations.nativeApps.ciVersion", {
                          version: app.availableVersion ?? t("common.unknown"),
                        })}
                      </span>
                    )}
                    {checked && app.installed && app.updateAvailable === null && (
                      <span>{t("integrations.nativeApps.incomparable")}</span>
                    )}
                  </div>
                )}
                {app.conflict && (
                  <p className="text-destructive text-xs">
                    {t("integrations.nativeApps.pathConflictDescription")}
                  </p>
                )}
                {!app.supported && (
                  <p className="text-muted-foreground text-xs">
                    {t("integrations.nativeApps.unsupportedDescription")}
                  </p>
                )}
              </article>
            )
          })}
        </div>
      )}

      <DestructiveConfirmDialog
        open={uninstallTarget !== null}
        onOpenChange={(open) => {
          if (!open) setUninstallTarget(null)
        }}
        title={t("integrations.nativeApps.uninstallConfirmTitle")}
        description={t("integrations.nativeApps.uninstallConfirmDescription", {
          name: uninstallTargetName,
        })}
        consequence={t("integrations.nativeApps.uninstallConsequence")}
        confirmLabel={t("integrations.nativeApps.uninstall")}
        cancelLabel={t("integrations.cancel")}
        loading={!!uninstallTarget && busy?.id === uninstallTarget.id}
        onConfirm={() => {
          if (!uninstallTarget) return
          return runAction(uninstallTarget.id, "uninstall")
        }}
      />
    </section>
  )
}

import { useRef, useState, type FormEvent } from "react"
import { useTranslation } from "react-i18next"
import { AlertTriangle, KeyRound, Lock, ShieldAlert, ShieldCheck } from "lucide-react"

import { DestructiveConfirmDialog } from "@/components/common/DestructiveConfirmDialog"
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
import { Input } from "@/components/ui/input"
import type {
  PrivateVaultStatus,
  SourceProbe,
  SourceRemoval,
  SourceSummary,
} from "@/lib/tauri/types/extension-center"
import { cn } from "@/lib/utils"

/** Safely format a registry base URL to its `registry.json` index URL without throwing on malformed input. */
export function formatRegistryIndexUrl(url: string): string {
  const trimmed = url.trim()
  if (
    trimmed.replace(/\/$/, "") ===
    "https://raw.githubusercontent.com/kindred-plugin-market/bench-registry-encrypted/main"
  )
    return trimmed.replace(/\/$/, "") + "/channel.json"
  if (!trimmed) return trimmed
  try {
    return new URL("registry.json", trimmed.endsWith("/") ? trimmed : `${trimmed}/`).href
  } catch {
    return trimmed
  }
}

interface PrivateVaultLockScreenProps {
  busy: boolean
  onUnlock: (pin: string) => Promise<boolean>
}

export function PrivateVaultLockScreen({ busy, onUnlock }: PrivateVaultLockScreenProps) {
  const { t } = useTranslation()
  const [pin, setPin] = useState("")
  const submittingRef = useRef(false)

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault()
    if (!pin.trim() || busy || submittingRef.current) return
    submittingRef.current = true
    try {
      const ok = await onUnlock(pin)
      if (ok) setPin("")
    } finally {
      submittingRef.current = false
    }
  }

  return (
    <div className="flex h-full items-center justify-center p-6">
      <form
        onSubmit={(event) => void handleSubmit(event)}
        className="bg-card/90 border-border w-full max-w-sm space-y-5 rounded-xl border p-6 shadow-sm"
      >
        <div className="flex items-start gap-3">
          <div className="bg-primary/10 text-primary ring-primary/20 flex size-10 shrink-0 items-center justify-center rounded-lg ring-1">
            <Lock size={18} />
          </div>
          <div className="min-w-0 space-y-1">
            <h2 className="text-base font-semibold tracking-tight">
              {t("extensionCenter.vault.lockedTitle")}
            </h2>
            <p className="text-muted-foreground text-xs leading-relaxed">
              {t("extensionCenter.vault.lockedDescription")}
            </p>
          </div>
        </div>
        <div className="space-y-2.5">
          <Input
            type="password"
            aria-label={t("extensionCenter.vault.pinPlaceholder")}
            value={pin}
            onChange={(event) => setPin(event.target.value)}
            placeholder={t("extensionCenter.vault.pinPlaceholder")}
            autoFocus
            disabled={busy}
          />
          <Button type="submit" className="w-full" disabled={busy || !pin.trim()}>
            {busy ? t("extensionCenter.vault.unlocking") : t("extensionCenter.vault.unlock")}
          </Button>
        </div>
      </form>
    </div>
  )
}

interface ClearTokenTarget {
  label: string
  clear: { clearTokenFlag?: boolean; clearUpdateToken?: boolean }
  reset: () => void
}

interface PrivateVaultSettingsDialogProps {
  open: boolean
  status: PrivateVaultStatus
  busy: boolean
  onOpenChange: (open: boolean) => void
  onSaveConfig: (params: {
    registryUrl?: string
    sourceReview?: string
    token?: string
    clearTokenFlag?: boolean
    updateToken?: string
    clearUpdateToken?: boolean
  }) => Promise<boolean>
  onProbe?: (location: string) => Promise<SourceProbe | null>
  onReviewRemoval?: (location: string) => Promise<SourceRemoval | null>
  onConfirmRemoval?: (reviewed: SourceRemoval, clearCredential?: boolean) => Promise<boolean>
  onChangePin: (currentPin: string, newPin: string) => Promise<boolean>
}

export function PrivateVaultSettingsDialog({
  open,
  status,
  busy,
  onOpenChange,
  onSaveConfig,
  onChangePin,
  onProbe,
  onReviewRemoval,
  onConfirmRemoval,
}: PrivateVaultSettingsDialogProps) {
  const { t } = useTranslation()
  const [removal, setRemoval] = useState<SourceRemoval | null>(null)
  const [clearCredOnRemove, setClearCredOnRemove] = useState(false)
  const [clearTokenTarget, setClearTokenTarget] = useState<ClearTokenTarget | null>(null)
  const probeRequest = useRef(0)
  const actionLock = useRef(false)
  const [probe, setProbe] = useState<SourceProbe | null>(null)
  const [registryUrl, setRegistryUrl] = useState(status.registryUrl ?? "")
  const [updateToken, setUpdateToken] = useState("")
  const [currentPin, setCurrentPin] = useState("")
  const [newPin, setNewPin] = useState("")

  const candidate = registryUrl.trim()
  const needsProbe =
    !!candidate && candidate !== status.registryUrl && !status.registryUrls?.includes(candidate)
  const newPinTrimmed = newPin.trim()
  const pinLengthInvalid =
    newPinTrimmed.length > 0 && (newPinTrimmed.length < 4 || newPinTrimmed.length > 32)
  const canUpdatePin =
    !busy && currentPin.trim().length > 0 && newPinTrimmed.length >= 4 && newPinTrimmed.length <= 32

  const sourceByLocation = new Map<string, SourceSummary>()
  for (const src of status.sources ?? []) {
    sourceByLocation.set(src.location, src)
  }

  const handleSave = async () => {
    if (busy || actionLock.current || (needsProbe && !probe)) return
    actionLock.current = true
    try {
      const ok = await onSaveConfig({
        registryUrl: needsProbe && probe ? probe.location : registryUrl,
        ...(needsProbe && probe ? { sourceReview: probe.reviewId } : {}),
        updateToken: updateToken.trim() || undefined,
      })
      setProbe(null)
      if (ok) {
        setUpdateToken("")
        onOpenChange(false)
      }
    } finally {
      actionLock.current = false
    }
  }

  const handlePinChange = async () => {
    if (!canUpdatePin || actionLock.current) return
    actionLock.current = true
    try {
      const ok = await onChangePin(currentPin, newPin)
      if (ok) {
        setCurrentPin("")
        setNewPin("")
      }
    } finally {
      actionLock.current = false
    }
  }

  return (
    <>
      <Dialog open={open} onOpenChange={onOpenChange}>
        <DialogContent className="max-h-[90vh] max-w-lg overflow-y-auto">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <KeyRound size={16} />
              {t("extensionCenter.vault.settingsTitle")}
            </DialogTitle>
            <DialogDescription>{t("extensionCenter.vault.settingsDescription")}</DialogDescription>
          </DialogHeader>

          <div className="space-y-4 py-2">
            <div className="bg-muted/50 max-h-56 space-y-2.5 overflow-y-auto rounded-md border p-3 text-xs">
              {(
                [
                  ["default", t("extensionCenter.vault.sourceDefault"), status.defaultRegistry],
                  ["custom", t("extensionCenter.vault.sourceCustom"), status.registryUrl],
                  ...(status.registryUrls ?? [])
                    .filter((url) => url !== status.registryUrl)
                    .map((url) => [url, t("extensionCenter.vault.sourceCustom"), url] as const),
                ] as const
              ).map(([id, title, url]) => {
                if (!url) return null
                const summary = sourceByLocation.get(url)
                const isActive = status.registrySource === id
                return (
                  <div key={id} className="space-y-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <strong className={cn(isActive && "text-primary")}>
                        {isActive ? "✓ " : ""}
                        {title}
                      </strong>
                      {summary && (
                        <Badge variant="outline" className="h-4 px-1.5 text-[10px]">
                          {t(`extensionCenter.vault.adapter.${summary.adapterKind}`)}
                        </Badge>
                      )}
                    </div>
                    <code className="block break-all select-text">
                      {formatRegistryIndexUrl(url)}
                    </code>
                    {summary?.trustAnchorRef && (
                      <p className="text-muted-foreground font-mono text-[11px] break-all">
                        {t("extensionCenter.vault.sourceTrustAnchor", {
                          anchor: summary.trustAnchorRef,
                        })}
                      </p>
                    )}
                    {summary?.lastError && (
                      <p className="text-destructive flex items-center gap-1 text-[11px] break-words">
                        <AlertTriangle size={12} className="shrink-0" />
                        <span>
                          {t("extensionCenter.vault.sourceLastError", {
                            error: summary.lastError,
                          })}
                        </span>
                      </p>
                    )}
                    {id !== "default" && onReviewRemoval && onConfirmRemoval && (
                      <Button
                        type="button"
                        variant="ghost"
                        size="sm"
                        disabled={busy}
                        aria-label={t("extensionCenter.vault.removeSource") + " " + url}
                        onClick={async () => {
                          setClearCredOnRemove(false)
                          setRemoval(await onReviewRemoval(url))
                        }}
                      >
                        {t("extensionCenter.vault.removeSource")}
                      </Button>
                    )}
                  </div>
                )
              })}
              <p className="text-muted-foreground">{t("extensionCenter.vault.sourceHint")}</p>
            </div>
            <div className="space-y-1.5">
              <label htmlFor="vault-registry-url" className="text-xs font-medium">
                {t("extensionCenter.vault.registryUrlLabel")}
              </label>
              <Input
                id="vault-registry-url"
                aria-label={t("extensionCenter.vault.registryUrlLabel")}
                list="saved-registry-urls"
                value={registryUrl}
                onChange={(event) => {
                  probeRequest.current++
                  setProbe(null)
                  setRegistryUrl(event.target.value)
                }}
                placeholder={t("extensionCenter.vault.registryUrlPlaceholder")}
                disabled={busy}
              />
            </div>

            {needsProbe && onProbe && (
              <div className="space-y-2 text-xs">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={busy}
                  onClick={async () => {
                    setProbe(null)
                    const request = ++probeRequest.current
                    const result = await onProbe(candidate)
                    if (probeRequest.current === request) setProbe(result)
                  }}
                >
                  {t("extensionCenter.vault.checkSource")}
                </Button>
                {probe && (
                  <div role="status" className="space-y-1 rounded-md border p-3 break-all">
                    <code>{probe.location}</code>
                    <p>
                      {t("extensionCenter.vault.probeResult", {
                        schema: probe.schemaVersion,
                        total: probe.pluginCount,
                      })}
                    </p>
                    <p>{t("extensionCenter.vault.probeDigest")}</p>
                    <code>{probe.catalogRevision}</code>
                    <p>
                      {t("extensionCenter.vault.probePublishers", {
                        total: probe.publisherCount,
                        missing: probe.unattributedCount,
                      })}
                    </p>
                    <ul>
                      {probe.publisherSample.map((name, index) => (
                        <li key={index}>
                          <bdi>{name}</bdi>
                        </li>
                      ))}
                    </ul>
                    <p>
                      {probe.configuredKeyDigest
                        ? t("extensionCenter.vault.probeKey")
                        : t("extensionCenter.vault.noProbeKey")}
                    </p>
                    {probe.configuredKeyDigest && <code>{probe.configuredKeyDigest}</code>}
                    <p>{t("extensionCenter.vault.probeNote")}</p>
                  </div>
                )}
              </div>
            )}
            <datalist id="saved-registry-urls">
              {status.registryUrls?.map((url) => (
                <option key={url} value={url} />
              ))}
            </datalist>
            {[
              {
                id: "market",
                label: t("extensionCenter.vault.tokenLabel"),
                saved: status.hasToken,
                value: "",
                set: undefined,
                clear: { clearTokenFlag: true },
              },
              {
                id: "app",
                label: t("extensionCenter.vault.updateTokenLabel"),
                saved: status.hasUpdateToken,
                value: updateToken,
                set: setUpdateToken,
                clear: { clearUpdateToken: true },
              },
            ]
              .filter((field) => field.id !== "market" || field.saved)
              .map((field) => (
                <div key={field.id} className="space-y-1.5">
                  <div className="flex flex-wrap items-center justify-between gap-1">
                    <label htmlFor={field.id + "-token"} className="text-xs font-medium">
                      {field.label}
                    </label>
                    <span className="text-muted-foreground flex items-center gap-1 text-xs">
                      {field.saved ? (
                        <ShieldCheck size={12} className="text-emerald-500" />
                      ) : (
                        <ShieldAlert size={12} />
                      )}
                      {field.saved
                        ? t("extensionCenter.vault.tokenSaved")
                        : t("extensionCenter.vault.tokenMissing")}
                    </span>
                  </div>
                  <div className="flex gap-2">
                    <Input
                      id={field.id + "-token"}
                      type="password"
                      autoComplete="new-password"
                      value={field.value}
                      onChange={(e) => field.set?.(e.target.value)}
                      placeholder={
                        field.id === "market" ? "" : t("extensionCenter.vault.tokenPlaceholder")
                      }
                      disabled={busy || field.id === "market"}
                    />
                    {field.saved && (
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        disabled={busy}
                        onClick={() =>
                          setClearTokenTarget({
                            label: field.label,
                            clear: field.clear,
                            reset: () => field.set?.(""),
                          })
                        }
                      >
                        {t("extensionCenter.vault.clearToken")}
                      </Button>
                    )}
                  </div>
                </div>
              ))}

            <div className="border-border space-y-2 border-t pt-3">
              <div className="text-xs font-medium">
                {t("extensionCenter.vault.pinSectionTitle")}
              </div>
              <div className="grid grid-cols-2 gap-2">
                <Input
                  type="password"
                  aria-label={t("extensionCenter.vault.currentPin")}
                  value={currentPin}
                  onChange={(event) => setCurrentPin(event.target.value)}
                  placeholder={t("extensionCenter.vault.currentPin")}
                  disabled={busy}
                />
                <Input
                  type="password"
                  aria-label={t("extensionCenter.vault.newPin")}
                  value={newPin}
                  onChange={(event) => setNewPin(event.target.value)}
                  placeholder={t("extensionCenter.vault.newPin")}
                  disabled={busy}
                />
              </div>
              {pinLengthInvalid && (
                <p role="alert" className="text-destructive text-xs">
                  {t("extensionCenter.vault.pinLengthHint")}
                </p>
              )}
              <Button
                type="button"
                variant="secondary"
                size="sm"
                disabled={!canUpdatePin}
                onClick={() => void handlePinChange()}
              >
                {t("extensionCenter.vault.updatePin")}
              </Button>
            </div>
          </div>

          <DialogFooter>
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>
              {t("extensionCenter.cancel")}
            </Button>
            <Button
              type="button"
              disabled={busy || (needsProbe && !probe)}
              onClick={() => void handleSave()}
            >
              {t("extensionCenter.vault.saveSettings")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      {onConfirmRemoval && (
        <DestructiveConfirmDialog
          open={removal !== null}
          onOpenChange={(visible) => {
            if (!visible && !busy) {
              setRemoval(null)
              setClearCredOnRemove(false)
            }
          }}
          title={t("extensionCenter.vault.removeSource")}
          description={t("extensionCenter.vault.removalImpact")}
          confirmLabel={t("extensionCenter.vault.confirmRemoval")}
          cancelLabel={t("extensionCenter.cancel")}
          loading={busy}
          onConfirm={async () => {
            if (!removal) return
            const removed = await onConfirmRemoval(removal, clearCredOnRemove ? true : undefined)
            if (removed && registryUrl === removal.location) setRegistryUrl("")
          }}
        >
          {removal && (
            <div className="space-y-2 text-xs">
              <code className="text-foreground block break-all">{removal.location}</code>
              {removal.plugins.length ? (
                <ul className="list-disc pl-5">
                  {removal.plugins.map((id) => (
                    <li className="break-all" key={id}>
                      {id}
                    </li>
                  ))}
                </ul>
              ) : (
                <p>{t("extensionCenter.vault.noBindings")}</p>
              )}
              <label className="text-foreground flex items-start gap-2 pt-1">
                <input
                  type="checkbox"
                  className="mt-0.5 shrink-0"
                  disabled={busy}
                  checked={clearCredOnRemove}
                  onChange={(event) => setClearCredOnRemove(event.target.checked)}
                />
                <span>{t("extensionCenter.vault.clearCredentialOption")}</span>
              </label>
            </div>
          )}
        </DestructiveConfirmDialog>
      )}

      <DestructiveConfirmDialog
        open={clearTokenTarget !== null}
        onOpenChange={(visible) => {
          if (!visible && !busy) setClearTokenTarget(null)
        }}
        title={t("extensionCenter.vault.clearTokenConfirmTitle")}
        description={
          clearTokenTarget
            ? t("extensionCenter.vault.clearTokenConfirmDesc", { label: clearTokenTarget.label })
            : ""
        }
        consequence={t("extensionCenter.vault.clearTokenConfirmConsequence")}
        confirmLabel={t("extensionCenter.vault.clearToken")}
        cancelLabel={t("extensionCenter.cancel")}
        loading={busy}
        onConfirm={async () => {
          if (!clearTokenTarget) return
          if (await onSaveConfig(clearTokenTarget.clear)) clearTokenTarget.reset()
        }}
      />
    </>
  )
}

import { useState, type FormEvent } from "react"
import { useTranslation } from "react-i18next"
import { KeyRound, Lock, ShieldCheck, ShieldAlert } from "lucide-react"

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
import type { PrivateVaultStatus } from "@/lib/tauri/types/extension-center"

interface PrivateVaultLockScreenProps {
  busy: boolean
  onUnlock: (pin: string) => Promise<boolean>
}

export function PrivateVaultLockScreen({ busy, onUnlock }: PrivateVaultLockScreenProps) {
  const { t } = useTranslation()
  const [pin, setPin] = useState("")

  const handleSubmit = async (event: FormEvent) => {
    event.preventDefault()
    if (!pin.trim() || busy) return
    const ok = await onUnlock(pin)
    if (ok) setPin("")
  }

  return (
    <div className="flex h-full items-center justify-center p-6">
      <form
        onSubmit={(event) => void handleSubmit(event)}
        className="bg-card border-border w-full max-w-sm space-y-4 rounded-xl border p-6 shadow-sm"
      >
        <div className="flex items-center gap-3">
          <div className="bg-primary/10 text-primary flex h-10 w-10 items-center justify-center rounded-lg">
            <Lock size={20} />
          </div>
          <div>
            <h2 className="text-base font-semibold">{t("extensionCenter.vault.lockedTitle")}</h2>
            <p className="text-muted-foreground text-xs">
              {t("extensionCenter.vault.lockedDescription")}
            </p>
          </div>
        </div>
        <Input
          type="password"
          value={pin}
          onChange={(event) => setPin(event.target.value)}
          placeholder={t("extensionCenter.vault.pinPlaceholder")}
          autoFocus
          disabled={busy}
        />
        <Button type="submit" className="w-full" disabled={busy || !pin.trim()}>
          {busy ? t("extensionCenter.vault.unlocking") : t("extensionCenter.vault.unlock")}
        </Button>
      </form>
    </div>
  )
}

interface PrivateVaultSettingsDialogProps {
  open: boolean
  status: PrivateVaultStatus
  busy: boolean
  onOpenChange: (open: boolean) => void
  onSaveConfig: (params: {
    registryUrl?: string
    token?: string
    clearTokenFlag?: boolean
    updateToken?: string
    clearUpdateToken?: boolean
  }) => Promise<boolean>
  onChangePin: (currentPin: string, newPin: string) => Promise<boolean>
}

export function PrivateVaultSettingsDialog({
  open,
  status,
  busy,
  onOpenChange,
  onSaveConfig,
  onChangePin,
}: PrivateVaultSettingsDialogProps) {
  const { t } = useTranslation()
  const [registryUrl, setRegistryUrl] = useState(status.registryUrl ?? "")
  const [updateToken, setUpdateToken] = useState("")
  const [token, setToken] = useState("")
  const [currentPin, setCurrentPin] = useState("")
  const [newPin, setNewPin] = useState("")

  const handleSave = async () => {
    const ok = await onSaveConfig({
      registryUrl,
      updateToken: updateToken.trim() || undefined,
      token: token.trim() ? token : undefined,
    })
    if (ok) {
      setUpdateToken("")
      setToken("")
      onOpenChange(false)
    }
  }

  const handlePinChange = async () => {
    if (!currentPin.trim() || !newPin.trim()) return
    const ok = await onChangePin(currentPin, newPin)
    if (ok) {
      setCurrentPin("")
      setNewPin("")
    }
  }

  return (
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
          <div className="bg-muted/50 max-h-52 space-y-2 overflow-y-auto rounded-md border p-3 text-xs">
            {(
              [
                ["default", t("extensionCenter.vault.sourceDefault"), status.defaultRegistry],
                ["private", t("extensionCenter.vault.sourcePrivate"), status.privateRegistry],
                ["custom", t("extensionCenter.vault.sourceCustom"), status.registryUrl],
                ...(status.registryUrls ?? [])
                  .filter((url) => url !== status.registryUrl)
                  .map((url) => [url, t("extensionCenter.vault.sourceCustom"), url] as const),
              ] as const
            ).map(
              ([id, title, url]) =>
                url && (
                  <div key={id}>
                    <strong className={status.registrySource === id ? "text-primary" : ""}>
                      {status.registrySource === id ? "✓ " : ""}
                      {title}
                    </strong>
                    <code className="block break-all select-text">
                      {new URL("registry.json", url + "/").href}
                    </code>
                  </div>
                ),
            )}
            <p className="text-muted-foreground">{t("extensionCenter.vault.sourceHint")}</p>
          </div>
          <div className="space-y-1.5">
            <label className="text-xs font-medium">
              {t("extensionCenter.vault.registryUrlLabel")}
            </label>
            <Input
              aria-label={t("extensionCenter.vault.registryUrlLabel")}
              list="saved-registry-urls"
              value={registryUrl}
              onChange={(event) => setRegistryUrl(event.target.value)}
              placeholder={t("extensionCenter.vault.registryUrlPlaceholder")}
              disabled={busy}
            />
          </div>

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
              value: token,
              set: setToken,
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
          ].map((field) => (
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
                  onChange={(e) => field.set(e.target.value)}
                  placeholder={t("extensionCenter.vault.tokenPlaceholder")}
                  disabled={busy}
                />
                {field.saved && (
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={busy}
                    onClick={async () => {
                      if (await onSaveConfig(field.clear)) field.set("")
                    }}
                  >
                    {t("extensionCenter.vault.clearToken")}
                  </Button>
                )}
              </div>
            </div>
          ))}

          <div className="border-border space-y-2 border-t pt-3">
            <div className="text-xs font-medium">{t("extensionCenter.vault.pinSectionTitle")}</div>
            <div className="grid grid-cols-2 gap-2">
              <Input
                type="password"
                value={currentPin}
                onChange={(event) => setCurrentPin(event.target.value)}
                placeholder={t("extensionCenter.vault.currentPin")}
                disabled={busy}
              />
              <Input
                type="password"
                value={newPin}
                onChange={(event) => setNewPin(event.target.value)}
                placeholder={t("extensionCenter.vault.newPin")}
                disabled={busy}
              />
            </div>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              disabled={busy || !currentPin.trim() || newPin.trim().length < 4}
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
          <Button type="button" disabled={busy} onClick={() => void handleSave()}>
            {t("extensionCenter.vault.saveSettings")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

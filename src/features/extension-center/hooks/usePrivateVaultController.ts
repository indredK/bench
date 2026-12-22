/**
 * Private Vault Controller / 私有源与 PIN 锁控制器.
 */
import { useCallback, useEffect, useState } from "react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import {
  changePrivateVaultPin,
  configurePrivateVault,
  getPrivateVaultStatus,
  lockPrivateVault,
  unlockPrivateVault,
  type PrivateVaultStatus,
} from "@/lib/tauri/commands/extension-center"
import { translateError } from "@/lib/tauri/errors"

export function usePrivateVaultController() {
  const { t } = useTranslation()
  const [status, setStatus] = useState<PrivateVaultStatus | null>(null)
  const [loading, setLoading] = useState(true)
  const [busy, setBusy] = useState(false)

  const refreshStatus = useCallback(async () => {
    setLoading(true)
    try {
      const next = await getPrivateVaultStatus()
      setStatus(next)
    } catch {
      // 保持状态为空时 UI 仍显示锁屏保护
      setStatus({
        unlocked: false,
        hasToken: false,
        hasUpdateToken: false,
        registryUrl: null,
        hasCustomPin: false,
      })
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    void refreshStatus()
  }, [refreshStatus])

  const unlock = useCallback(
    async (pin: string) => {
      if (busy) return false
      setBusy(true)
      try {
        const next = await unlockPrivateVault(pin)
        setStatus(next)
        return true
      } catch (rawError) {
        toast.error(translateError(t, rawError, t("extensionCenter.vault.unlockFailed")))
        return false
      } finally {
        setBusy(false)
      }
    },
    [busy, t],
  )

  const lock = useCallback(async () => {
    if (busy) return
    setBusy(true)
    try {
      const next = await lockPrivateVault()
      setStatus(next)
      toast.success(t("extensionCenter.vault.lockedToast"))
    } finally {
      setBusy(false)
    }
  }, [busy, t])

  const configure = useCallback(
    async (params: {
      registryUrl?: string
      registrySource?: PrivateVaultStatus["registrySource"]
      token?: string
      clearTokenFlag?: boolean
      updateToken?: string
      clearUpdateToken?: boolean
    }) => {
      if (busy) return false
      setBusy(true)
      try {
        const next = await configurePrivateVault(params)
        setStatus(next)
        toast.success(t("extensionCenter.vault.savedToast"))
        return true
      } catch (rawError) {
        toast.error(translateError(t, rawError, t("extensionCenter.vault.saveFailed")))
        return false
      } finally {
        setBusy(false)
      }
    },
    [busy, t],
  )

  const changePin = useCallback(
    async (currentPin: string, newPin: string) => {
      if (busy) return false
      setBusy(true)
      try {
        const next = await changePrivateVaultPin(currentPin, newPin)
        setStatus(next)
        toast.success(t("extensionCenter.vault.pinUpdatedToast"))
        return true
      } catch (rawError) {
        toast.error(translateError(t, rawError, t("extensionCenter.vault.pinUpdateFailed")))
        return false
      } finally {
        setBusy(false)
      }
    },
    [busy, t],
  )

  return { status, loading, busy, refreshStatus, unlock, lock, configure, changePin }
}

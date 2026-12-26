/**
 * Private Vault Controller / 私有源与 PIN 锁控制器.
 */
import { useCallback, useEffect, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import { toast } from "sonner"

import {
  changePrivateVaultPin,
  configurePrivateVault,
  previewSourceRemoval,
  probeSource,
  removeSource,
  type SourceRemoval,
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

  const reading = useRef(0)
  const writing = useRef(false)
  const begin = useCallback(() => {
    if (writing.current) return false
    writing.current = true
    reading.current++
    setLoading(false)
    setBusy(true)
    return true
  }, [])
  const finish = useCallback(() => {
    writing.current = false
    setBusy(false)
  }, [])

  const readStatus = useCallback(async () => {
    const request = ++reading.current
    setLoading(true)
    try {
      const next = await getPrivateVaultStatus()
      if (request === reading.current) setStatus(next)
    } catch (error) {
      if (request !== reading.current) return
      toast.error(translateError(t, error), { id: "private-vault-status" })
      // 保持状态为空时 UI 仍显示锁屏保护
      setStatus({
        unlocked: false,
        hasToken: false,
        hasUpdateToken: false,
        registryUrl: null,
        hasCustomPin: false,
      })
    } finally {
      if (request === reading.current) setLoading(false)
    }
  }, [t])

  const refreshStatus = useCallback(async () => {
    if (!writing.current) await readStatus()
  }, [readStatus])

  useEffect(() => {
    void refreshStatus()
  }, [refreshStatus])

  const unlock = useCallback(
    async (pin: string) => {
      if (!begin()) return false
      try {
        const next = await unlockPrivateVault(pin)
        setStatus(next)
        return true
      } catch (rawError) {
        toast.error(translateError(t, rawError, t("extensionCenter.vault.unlockFailed")))
        return false
      } finally {
        finish()
      }
    },
    [begin, finish, t],
  )

  const lock = useCallback(async () => {
    if (!begin()) return
    try {
      const next = await lockPrivateVault()
      setStatus(next)
      toast.success(t("extensionCenter.vault.lockedToast"))
    } catch (error) {
      setStatus(null)
      toast.error(translateError(t, error))
    } finally {
      finish()
    }
  }, [begin, finish, t])

  const configure = useCallback(
    async (params: {
      registryUrl?: string
      sourceReview?: string
      registrySource?: PrivateVaultStatus["registrySource"]
      token?: string
      clearTokenFlag?: boolean
      updateToken?: string
      clearUpdateToken?: boolean
    }) => {
      if (!begin()) return false
      try {
        const next = await configurePrivateVault(params)
        setStatus(next)
        toast.success(t("extensionCenter.vault.savedToast"))
        return true
      } catch (rawError) {
        toast.error(translateError(t, rawError, t("extensionCenter.vault.saveFailed")))
        // Storage may already have advanced the scope before a later operation failed.
        setStatus(null)
        await readStatus()
        return false
      } finally {
        finish()
      }
    },
    [begin, finish, readStatus, t],
  )

  const changePin = useCallback(
    async (currentPin: string, newPin: string) => {
      if (!begin()) return false
      try {
        const next = await changePrivateVaultPin(currentPin, newPin)
        setStatus(next)
        toast.success(t("extensionCenter.vault.pinUpdatedToast"))
        return true
      } catch (rawError) {
        toast.error(translateError(t, rawError, t("extensionCenter.vault.pinUpdateFailed")))
        return false
      } finally {
        finish()
      }
    },
    [begin, finish, t],
  )

  const checkSource = useCallback(
    async (location: string) => {
      if (!begin()) return null
      try {
        return await probeSource(location)
      } catch (error) {
        toast.error(translateError(t, error, t("extensionCenter.vault.probeFailed")))
        return null
      } finally {
        finish()
      }
    },
    [begin, finish, t],
  )
  const reviewRemoval = useCallback(
    async (location: string) => {
      if (!begin()) return null
      try {
        return await previewSourceRemoval(location)
      } catch (error) {
        toast.error(translateError(t, error))
        return null
      } finally {
        finish()
      }
    },
    [begin, finish, t],
  )
  const confirmRemoval = useCallback(
    async (reviewed: SourceRemoval, clearCredential?: boolean) => {
      if (!begin()) return false
      try {
        setStatus(await removeSource(reviewed, clearCredential))
        toast.success(t("extensionCenter.vault.removedSource"))
        return true
      } catch (error) {
        toast.error(translateError(t, error))
        // Storage may already have advanced the scope before a later operation failed.
        setStatus(null)
        await readStatus()
        return false
      } finally {
        finish()
      }
    },
    [begin, finish, readStatus, t],
  )
  return {
    status,
    loading,
    busy,
    refreshStatus,
    unlock,
    lock,
    configure,
    changePin,
    checkSource,
    reviewRemoval,
    confirmRemoval,
  }
}

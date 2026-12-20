import { fireEvent, render, screen, waitFor } from "@testing-library/react"
import { expect, it, vi } from "vitest"
import { PrivateVaultSettingsDialog } from "./PrivateVaultGate"

vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }))

it("keeps organization and app credentials independent when clearing and saving", async () => {
  const save = vi.fn().mockResolvedValue(true)
  const close = vi.fn()
  render(
    <PrivateVaultSettingsDialog
      open
      status={{
        unlocked: true,
        hasToken: true,
        hasUpdateToken: true,
        hasCustomPin: false,
        registryUrl: null,
      }}
      busy={false}
      onOpenChange={close}
      onSaveConfig={save}
      onChangePin={vi.fn()}
    />,
  )
  const clear = screen.getAllByText("extensionCenter.vault.clearToken")
  fireEvent.click(clear[1])
  expect(save).toHaveBeenCalledWith({ clearUpdateToken: true })
  fireEvent.click(clear[0])
  expect(save).toHaveBeenCalledWith({ clearTokenFlag: true })
  await waitFor(() => expect(save).toHaveBeenCalledTimes(2))
  fireEvent.change(screen.getByLabelText("extensionCenter.vault.tokenLabel"), {
    target: { value: "organization" },
  })
  fireEvent.change(screen.getByLabelText("extensionCenter.vault.updateTokenLabel"), {
    target: { value: "personal" },
  })
  fireEvent.click(screen.getByText("extensionCenter.vault.saveSettings"))
  expect(save).toHaveBeenLastCalledWith({
    registryUrl: "",
    token: "organization",
    updateToken: "personal",
  })
  await waitFor(() => expect(close).toHaveBeenCalledWith(false))
})

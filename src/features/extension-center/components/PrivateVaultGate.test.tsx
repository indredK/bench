import { fireEvent, render, screen, waitFor } from "@testing-library/react"
import { expect, it, vi } from "vitest"
import { formatRegistryIndexUrl, PrivateVaultSettingsDialog } from "./PrivateVaultGate"

vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }))

it("requires destructive confirmation before clearing credentials and keeps them independent", async () => {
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
  expect(save).not.toHaveBeenCalled()
  const confirmButtons1 = screen.getAllByRole("button", {
    name: "extensionCenter.vault.clearToken",
  })
  fireEvent.click(confirmButtons1[confirmButtons1.length - 1])
  await waitFor(() => expect(save).toHaveBeenCalledWith({ clearUpdateToken: true }))
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull())

  fireEvent.click(clear[0])
  const confirmButtons2 = screen.getAllByRole("button", {
    name: "extensionCenter.vault.clearToken",
  })
  fireEvent.click(confirmButtons2[confirmButtons2.length - 1])
  await waitFor(() => expect(save).toHaveBeenCalledWith({ clearTokenFlag: true }))
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull())
  expect(save).toHaveBeenCalledTimes(2)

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

it("shows full registry paths, source health metadata, and survives malformed URLs", () => {
  const active = "https://example.com/one"
  expect(formatRegistryIndexUrl("not a valid url")).toBe("not a valid url")
  render(
    <PrivateVaultSettingsDialog
      open
      status={{
        unlocked: true,
        hasToken: false,
        hasUpdateToken: false,
        hasCustomPin: false,
        registrySource: "custom",
        registryUrl: active,
        registryUrls: [active, "https://example.com/two", "://malformed-url"],
        privateRegistry: "https://example.com/private",
        sources: [
          {
            sourceId: "src-1",
            kind: "custom",
            adapterKind: "privateHttps",
            location: active,
            enabled: true,
            trustAnchorRef: "sha256:abcd1234",
            hasCredential: true,
            lastSuccessRevision: "rev-1",
            lastError: "timeout",
          },
        ],
      }}
      busy={false}
      onOpenChange={vi.fn()}
      onSaveConfig={vi.fn()}
      onChangePin={vi.fn()}
    />,
  )
  expect(screen.getByText(active + "/registry.json").parentElement?.textContent).toContain("✓")
  expect(
    screen.getByText("https://example.com/two/registry.json").parentElement?.textContent,
  ).not.toContain("✓")
  expect(screen.getByText("https://example.com/private/registry.json")).toBeTruthy()
  expect(screen.getByText("://malformed-url")).toBeTruthy()
  expect(screen.getByText("extensionCenter.vault.adapter.privateHttps")).toBeTruthy()
  expect(screen.getByText("extensionCenter.vault.sourceTrustAnchor")).toBeTruthy()
  expect(screen.getByText("extensionCenter.vault.sourceLastError")).toBeTruthy()
})

it("reviews bound plugins, allows cancellation, and passes optional clearCredential on removal", async () => {
  const location = "https://example.org/demo"
  const reviewed = { sourceId: "source", location, generation: 5, plugins: ["example-plugin"] }
  const preview = vi.fn().mockResolvedValue(reviewed)
  const remove = vi.fn().mockResolvedValue(true)
  const save = vi.fn()
  render(
    <PrivateVaultSettingsDialog
      open
      status={{
        unlocked: true,
        hasToken: true,
        hasUpdateToken: true,
        hasCustomPin: false,
        registrySource: "custom",
        registryUrl: location,
        registryUrls: [location],
        defaultRegistry: "https://example.org/default",
      }}
      busy={false}
      onOpenChange={vi.fn()}
      onSaveConfig={save}
      onReviewRemoval={preview}
      onConfirmRemoval={remove}
      onChangePin={vi.fn()}
    />,
  )
  const button = () => screen.getByRole("button", { name: /removeSource/ })
  fireEvent.click(button())
  expect(await screen.findByText("example-plugin")).toBeTruthy()
  expect(preview).toHaveBeenCalledWith(location)
  const cancelButtons = screen.getAllByText("extensionCenter.cancel")
  fireEvent.click(cancelButtons[cancelButtons.length - 1])
  expect(remove).not.toHaveBeenCalled()

  fireEvent.click(button())
  await screen.findByText("example-plugin")
  fireEvent.click(screen.getByRole("checkbox"))
  fireEvent.click(screen.getByText("extensionCenter.vault.confirmRemoval"))
  await waitFor(() => expect(remove).toHaveBeenCalledWith(reviewed, true))
  expect(save).not.toHaveBeenCalled()
  const field = await screen.findByLabelText("extensionCenter.vault.registryUrlLabel")
  expect((field as HTMLInputElement).value).toBe("")
})

it("checks only the new URL and discards the review on edit", async () => {
  const location = "https://example.org/market"
  const check = vi.fn().mockResolvedValue({
    reviewId: "checked",
    location,
    pluginCount: 2,
    schemaVersion: 1,
    catalogRevision: "d".repeat(64),
    publisherSample: ["Example Studio"],
    publisherCount: 1,
    unattributedCount: 1,
    configuredKeyDigest: null,
  })
  const save = vi.fn().mockResolvedValue(true)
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
      onOpenChange={vi.fn()}
      onSaveConfig={save}
      onProbe={check}
      onChangePin={vi.fn()}
    />,
  )
  const input = screen.getByLabelText("extensionCenter.vault.registryUrlLabel")
  const button = screen.getByText("extensionCenter.vault.saveSettings")
  fireEvent.change(input, { target: { value: location + "/registry.json" } })
  fireEvent.click(button)
  expect(save).not.toHaveBeenCalled()
  fireEvent.click(screen.getByText("extensionCenter.vault.checkSource"))
  expect(await screen.findByText("extensionCenter.vault.noProbeKey")).toBeTruthy()
  expect(screen.getByText("Example Studio")).toBeTruthy()
  expect(screen.getByText("d".repeat(64))).toBeTruthy()
  expect(check.mock.calls).toEqual([[location + "/registry.json"]])
  fireEvent.change(input, { target: { value: location } })
  expect(screen.queryByText("extensionCenter.vault.noProbeKey")).toBeNull()
  fireEvent.click(button)
  expect(save).not.toHaveBeenCalled()
  fireEvent.click(screen.getByText("extensionCenter.vault.checkSource"))
  await screen.findByText("extensionCenter.vault.noProbeKey")
  fireEvent.click(button)
  await waitFor(() =>
    expect(save).toHaveBeenCalledWith(
      expect.objectContaining({
        registryUrl: location,
        sourceReview: "checked",
      }),
    ),
  )
})

import { fireEvent, render, screen } from "@testing-library/react"
import { expect, it, vi } from "vitest"
import { InstallConfirmDialog } from "../InstallConfirmDialog"
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "zh" } }),
}))
const preview = {
  catalogRevision: "a".repeat(64),
  packageSha256: "b".repeat(64),
  platforms: ["macos", "windows"],
  hostRequirement: ">=1.0.0",
  payloadBytes: 2048,
  addedCommands: [] as string[],
  id: "sample",
  reviewId: "example",
  sourceLocation: "https://example.org",
  claimRequired: false,
  version: "1.0.0",
  displayEn: "Example",
  displayZh: null,
  publisherName: null,
  sizeBytes: 1024,
  aclCommands: [],
  requirements: { zh: "需要本地工具", en: "Local tools required", version: "1.0.0" },
}
it("requires fresh consent per preview and supports cancellation", () => {
  const onConfirm = vi.fn(),
    onCancel = vi.fn()
  const props = { preview, committing: false, onConfirm, onCancel }
  const { rerender } = render(<InstallConfirmDialog {...props} />)
  const install = () => screen.getByText("extensionCenter.market.trustAndInstall")
  fireEvent.click(install())
  expect(onConfirm).not.toHaveBeenCalled()
  fireEvent.click(screen.getByRole("checkbox"))
  fireEvent.click(install())
  expect(onConfirm).toHaveBeenCalledWith(preview, false)
  rerender(<InstallConfirmDialog {...props} preview={{ ...preview, id: "second" }} />)
  fireEvent.click(install())
  expect(onConfirm).toHaveBeenCalledTimes(1)
  fireEvent.click(screen.getByText("extensionCenter.cancel"))
  expect(onCancel).toHaveBeenCalledOnce()
})
it.each([
  null,
  { ...preview.requirements, version: "2.0.0" },
  { ...preview.requirements, en: " " },
])("blocks incomplete or stale disclosures", (requirements) => {
  const confirm = vi.fn()
  render(
    <InstallConfirmDialog
      preview={{ ...preview, requirements }}
      committing={false}
      onConfirm={confirm}
      onCancel={vi.fn()}
    />,
  )
  expect(screen.getByRole("alert")).toBeTruthy()
  fireEvent.click(screen.getByText("extensionCenter.market.trustAndInstall"))
  expect(confirm).not.toHaveBeenCalled()
})

it("requires separate consent to bind an existing installation", () => {
  const confirm = vi.fn()
  const legacy = { ...preview, claimRequired: true }
  render(
    <InstallConfirmDialog
      preview={legacy}
      committing={false}
      onConfirm={confirm}
      onCancel={vi.fn()}
    />,
  )
  fireEvent.click(screen.getByLabelText("extensionCenter.market.runtimeAccept"))
  fireEvent.click(screen.getByText("extensionCenter.market.trustAndInstall"))
  expect(confirm).not.toHaveBeenCalled()
  fireEvent.click(screen.getByLabelText("extensionCenter.market.claimLegacy"))
  fireEvent.click(screen.getByText("extensionCenter.market.trustAndInstall"))
  expect(confirm).toHaveBeenCalledWith(legacy, true)
})

it("keeps cancellation available when the catalog expires after consent", () => {
  const props = { preview, committing: false, onConfirm: vi.fn(), onCancel: vi.fn() }
  const { rerender } = render(<InstallConfirmDialog {...props} />)
  fireEvent.click(screen.getByRole("checkbox"))
  rerender(<InstallConfirmDialog {...props} readOnly />)
  expect(screen.getByRole("alert").textContent).toContain("snapshotOnly")
  fireEvent.click(screen.getByText("extensionCenter.market.trustAndInstall"))
  expect(props.onConfirm).not.toHaveBeenCalled()
  fireEvent.click(screen.getByText("extensionCenter.cancel"))
  expect(props.onCancel).toHaveBeenCalledOnce()
})

it("distinguishes added commands from an unverified prior manifest", () => {
  const item = { ...preview, aclCommands: ["existing", "new"], addedCommands: ["new"] }
  const props = {
    committing: false,
    onConfirm: vi.fn(),
    onCancel: vi.fn(),
    installedVersion: "0.9.0",
  }
  const view = render(<InstallConfirmDialog {...props} preview={item} />)
  expect(
    screen.getByText("extensionCenter.market.addedPermission").parentElement?.textContent,
  ).toContain("new")
  expect(screen.getByText(preview.catalogRevision)).toBeTruthy()
  expect(screen.getByText(preview.packageSha256)).toBeTruthy()
  view.rerender(<InstallConfirmDialog {...props} preview={{ ...item, addedCommands: null }} />)
  expect(screen.getByText("extensionCenter.market.unverifiedPrevious")).toBeTruthy()
  expect(screen.queryByText("extensionCenter.market.addedPermission")).toBeNull()
})

it.each([
  { catalogRevision: "bad" },
  { platforms: ["unknown"] },
  { hostRequirement: "" },
  { payloadBytes: -1 },
])("blocks invalid preflight evidence", (change) => {
  const confirm = vi.fn()
  render(
    <InstallConfirmDialog
      preview={{ ...preview, ...change }}
      committing={false}
      onCancel={vi.fn()}
      onConfirm={confirm}
    />,
  )
  fireEvent.click(screen.getByRole("checkbox"))
  fireEvent.click(screen.getByText("extensionCenter.market.trustAndInstall"))
  expect(confirm).not.toHaveBeenCalled()
  expect(screen.getByRole("alert").textContent).toContain("incompletePreview")
})

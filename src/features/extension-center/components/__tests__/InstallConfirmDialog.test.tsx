import { fireEvent, render, screen } from "@testing-library/react"
import { expect, it, vi } from "vitest"
import { InstallConfirmDialog } from "../InstallConfirmDialog"
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "zh" } }),
}))
const preview = {
  id: "sample",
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
  expect(onConfirm).toHaveBeenCalledWith(preview)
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

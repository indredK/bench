import { fireEvent, render, waitFor } from "@testing-library/react"
import { beforeEach, expect, it, vi } from "vitest"

import { Dialog, DialogContent, DialogTitle, DialogDescription } from "@/components/ui/dialog"
import {
  hideAllEmbeddedExtensions,
  openEmbeddedExtension,
} from "@/lib/tauri/commands/extension-center"
import { EmbeddedExtensionStage } from "../EmbeddedExtensionStage"

vi.mock("@/lib/tauri/commands/extension-center", () => ({
  hideAllEmbeddedExtensions: vi.fn(),
  openEmbeddedExtension: vi.fn(),
  setEmbeddedExtensionBounds: vi.fn(),
}))
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "zh" } }),
}))

function fixture(activeId: string, count: number, onOpened?: (id: string) => void) {
  return (
    <>
      {activeId && (
        <EmbeddedExtensionStage
          onOpened={onOpened}
          activeId={activeId}
          openTabs={[]}
          onBack={vi.fn()}
          onSelectTab={vi.fn()}
          onCloseTab={vi.fn()}
          onPopOut={vi.fn()}
        />
      )}
      {[0, 1].map((index) => (
        <Dialog key={index} open={index < count}>
          <DialogContent>
            <DialogTitle>Update</DialogTitle>
            <DialogDescription>Version</DialogDescription>
          </DialogContent>
        </Dialog>
      ))}
    </>
  )
}

beforeEach(() => {
  vi.clearAllMocks()
  vi.mocked(openEmbeddedExtension).mockResolvedValue("extension")
})

it("hides native content until the last host dialog leaves the DOM", async () => {
  const view = render(fixture("mijia", 0))
  await waitFor(() => expect(openEmbeddedExtension).toHaveBeenCalledTimes(1))
  view.rerender(fixture("mijia", 1))
  await waitFor(() => expect(hideAllEmbeddedExtensions).toHaveBeenCalledTimes(1))
  view.rerender(fixture("mijia", 2))
  view.rerender(fixture("mijia", 1))
  expect(openEmbeddedExtension).toHaveBeenCalledTimes(1)
  view.rerender(fixture("mijia", 0))
  await waitFor(() => expect(openEmbeddedExtension).toHaveBeenCalledTimes(2))
  expect(openEmbeddedExtension).toHaveBeenLastCalledWith("mijia", "zh", expect.any(Object))
})

it("restores only the current tab when mounted beneath a dialog", async () => {
  const view = render(fixture("mijia", 1))
  await waitFor(() => expect(hideAllEmbeddedExtensions).toHaveBeenCalled())
  view.rerender(fixture("hardware", 1))
  view.rerender(fixture("hardware", 0))
  await waitFor(() => expect(openEmbeddedExtension).toHaveBeenCalledTimes(1))
  expect(openEmbeddedExtension).toHaveBeenCalledWith("hardware", "zh", expect.any(Object))
})

it("reports invalid bundles and allows retrying the current extension", async () => {
  vi.mocked(openEmbeddedExtension).mockRejectedValueOnce({ message: "bundle file size mismatch" })
  const opened = vi.fn()
  const view = render(fixture("huawei-ai-life", 0, opened))
  await view.findByText("extensionCenter.embedded.integrityFailed")
  expect(opened).not.toHaveBeenCalled()
  fireEvent.click(view.getByText("extensionCenter.embedded.retry"))
  await waitFor(() => expect(openEmbeddedExtension).toHaveBeenCalledTimes(2))
  expect(view.queryByRole("alert")).toBeNull()
  expect(opened).toHaveBeenCalledTimes(1)
})

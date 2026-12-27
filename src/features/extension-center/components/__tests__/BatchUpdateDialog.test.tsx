import { fireEvent, render, screen, waitFor } from "@testing-library/react"
import { describe, expect, it, vi } from "vitest"

import type { MarketInstallPreview } from "@/lib/tauri/types/extension-center"
import { BatchUpdateDialog } from "../BatchUpdateDialog"

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string) => key,
    i18n: { language: "en", resolvedLanguage: "en" },
  }),
}))

const makePreview = (id: string, version: string): MarketInstallPreview => ({
  catalogRevision: "a".repeat(64),
  packageSha256: "b".repeat(64),
  platforms: ["macos", "windows"],
  hostRequirement: ">=1.50.0",
  payloadBytes: 2048,
  addedCommands: [],
  reviewId: `rev-${id}`,
  sourceLocation: "https://example.org",
  claimRequired: false,
  requirements: { version, zh: "无额外依赖", en: "No extra dependencies" },
  id,
  version,
  displayEn: id,
  displayZh: id,
  publisherName: "Bench",
  sizeBytes: 1024,
  aclCommands: ["ext_data_dir"],
})

describe("BatchUpdateDialog", () => {
  it("runs sequential prepare -> explicit consent -> commit and supports skipping", async () => {
    const onPrepare = vi
      .fn()
      .mockResolvedValueOnce(makePreview("ext-a", "2.0.0"))
      .mockResolvedValueOnce(makePreview("ext-b", "3.0.0"))
    const onCommit = vi.fn().mockResolvedValue(true)
    const onCancelPreview = vi.fn()
    const onComplete = vi.fn()

    render(
      <BatchUpdateDialog
        open
        items={[
          { id: "ext-a", displayName: "Ext A", currentVersion: "1.0.0", targetVersion: "2.0.0" },
          { id: "ext-b", displayName: "Ext B", currentVersion: "2.0.0", targetVersion: "3.0.0" },
        ]}
        onOpenChange={vi.fn()}
        onPrepare={onPrepare}
        onCommit={onCommit}
        onCancelPreview={onCancelPreview}
        onComplete={onComplete}
      />,
    )

    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.batchUpdate.start" }))
    await waitFor(() => expect(onPrepare).toHaveBeenCalledWith("ext-a", "2.0.0"))

    const approve = () =>
      screen.getByRole("button", { name: "extensionCenter.batchUpdate.approveAndInstall" })
    expect((approve() as HTMLButtonElement).disabled).toBe(true)

    fireEvent.click(screen.getByRole("checkbox"))
    fireEvent.click(approve())
    await waitFor(() => expect(onCommit).toHaveBeenCalledTimes(1))
    await waitFor(() => expect(onPrepare).toHaveBeenCalledWith("ext-b", "3.0.0"))

    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.batchUpdate.skip" }))
    expect(onCancelPreview).toHaveBeenCalledWith("rev-ext-b")
    expect(await screen.findByText("extensionCenter.batchUpdate.summary")).toBeTruthy()
  })

  it("preserves in-flight batch state when items prop shrinks after item #1 commits", async () => {
    const onPrepare = vi
      .fn()
      .mockResolvedValueOnce(makePreview("ext-a", "2.0.0"))
      .mockResolvedValueOnce(makePreview("ext-b", "3.0.0"))
    const onCommit = vi.fn().mockResolvedValue(true)
    const onCancelPreview = vi.fn()
    const onComplete = vi.fn()
    const onOpenChange = vi.fn()

    const initialItems = [
      { id: "ext-a", displayName: "Ext A", currentVersion: "1.0.0", targetVersion: "2.0.0" },
      { id: "ext-b", displayName: "Ext B", currentVersion: "2.0.0", targetVersion: "3.0.0" },
    ]

    const { rerender } = render(
      <BatchUpdateDialog
        open
        items={initialItems}
        onOpenChange={onOpenChange}
        onPrepare={onPrepare}
        onCommit={onCommit}
        onCancelPreview={onCancelPreview}
        onComplete={onComplete}
      />,
    )

    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.batchUpdate.start" }))
    await waitFor(() => expect(onPrepare).toHaveBeenCalledWith("ext-a", "2.0.0"))

    fireEvent.click(screen.getByRole("checkbox"))
    fireEvent.click(
      screen.getByRole("button", { name: "extensionCenter.batchUpdate.approveAndInstall" }),
    )
    await waitFor(() => expect(onCommit).toHaveBeenCalledTimes(1))

    // Simulate parent shrinking `items` once item #1 is installed
    rerender(
      <BatchUpdateDialog
        open
        items={[initialItems[1]]}
        onOpenChange={onOpenChange}
        onPrepare={onPrepare}
        onCommit={onCommit}
        onCancelPreview={onCancelPreview}
        onComplete={onComplete}
      />,
    )

    // Item #1 stays marked done, progress stays visible, and item #2 proceeds to review
    await waitFor(() => expect(onPrepare).toHaveBeenCalledWith("ext-b", "3.0.0"))
    expect(screen.getByText("Ext A")).toBeTruthy()
    expect(screen.getByText("extensionCenter.batchUpdate.status.done")).toBeTruthy()
    expect(screen.getByText("extensionCenter.batchUpdate.progress")).toBeTruthy()
    expect(screen.getByText("extensionCenter.batchUpdate.status.review")).toBeTruthy()

    // Approve item #2 and verify completion callback still fires on close
    fireEvent.click(screen.getByRole("checkbox"))
    fireEvent.click(
      screen.getByRole("button", { name: "extensionCenter.batchUpdate.approveAndInstall" }),
    )
    await waitFor(() => expect(onCommit).toHaveBeenCalledTimes(2))
    expect(await screen.findByText("extensionCenter.batchUpdate.summary")).toBeTruthy()

    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.batchUpdate.close" }))
    expect(onComplete).toHaveBeenCalledTimes(1)
  })

  it("does not overwrite cancelled statuses when an in-flight prepare rejects after cancel", async () => {
    let rejectPrepare!: (err: unknown) => void
    const onPrepare = vi.fn(
      () =>
        new Promise<MarketInstallPreview | null>((_resolve, reject) => {
          rejectPrepare = reject
        }),
    )

    render(
      <BatchUpdateDialog
        open
        items={[
          { id: "ext-a", displayName: "Ext A", currentVersion: "1.0.0", targetVersion: "2.0.0" },
          { id: "ext-b", displayName: "Ext B", currentVersion: "2.0.0", targetVersion: "3.0.0" },
        ]}
        onOpenChange={vi.fn()}
        onPrepare={onPrepare}
        onCommit={vi.fn()}
        onCancelPreview={vi.fn()}
        onComplete={vi.fn()}
      />,
    )

    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.batchUpdate.start" }))
    await waitFor(() => expect(onPrepare).toHaveBeenCalledTimes(1))

    fireEvent.click(
      screen.getByRole("button", { name: "extensionCenter.batchUpdate.cancelRemaining" }),
    )
    expect(screen.getAllByText("extensionCenter.batchUpdate.status.cancelled")).toHaveLength(2)

    // Late rejection after cancellation must not revert rows back to queued/failed
    rejectPrepare(new Error("network aborted"))
    await waitFor(() =>
      expect(screen.getAllByText("extensionCenter.batchUpdate.status.cancelled")).toHaveLength(2),
    )
    expect(screen.queryByText("extensionCenter.batchUpdate.status.failed")).toBeNull()
    expect(screen.queryByText("extensionCenter.batchUpdate.status.queued")).toBeNull()
  })
})

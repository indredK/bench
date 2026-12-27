import { fireEvent, render, screen } from "@testing-library/react"
import { describe, expect, it, vi } from "vitest"

import { SourceStatusBar } from "../SourceStatusBar"

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}))

describe("SourceStatusBar", () => {
  it("shows offline cache banner, hides Update All while read-only, and triggers retry", () => {
    const onRefresh = vi.fn()
    const onSelectChip = vi.fn()
    render(
      <SourceStatusBar
        chips={[
          { id: "all", label: "All", count: 3 },
          { id: "updates", label: "Updates", count: 1 },
        ]}
        activeChip="all"
        onSelectChip={onSelectChip}
        updateCount={1}
        onUpdateAll={vi.fn()}
        checkedAt={Date.now()}
        locale="en"
        fromCache={true}
        cachedAtUnix={1700000000}
        cacheStale={true}
        offlineErrorCode="EXTENSION_MARKET_TIMEOUT"
        readOnly={true}
        missingVerificationKey={false}
        refreshRecordFailed={false}
        marketError={null}
        marketLoading={false}
        onRefresh={onRefresh}
      />,
    )

    expect(screen.getByText("extensionCenter.sourceBar.offlineBannerTitle")).toBeTruthy()
    expect(screen.queryByText("extensionCenter.batchUpdate.button")).toBeNull()

    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.sourceBar.refreshNow" }))
    expect(onRefresh).toHaveBeenCalledOnce()

    fireEvent.click(screen.getByRole("button", { name: /Updates/ }))
    expect(onSelectChip).toHaveBeenCalledWith("updates")
  })
})

import { fireEvent, render, screen } from "@testing-library/react"
import { describe, expect, it, vi } from "vitest"

import { PluginDetailSheet } from "../PluginDetailSheet"

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string) => key,
    i18n: { language: "en", resolvedLanguage: "en" },
  }),
}))

describe("PluginDetailSheet", () => {
  it("shows grouped ACL permissions, triggers storage load and integrity verification", () => {
    const onLoadStorage = vi.fn()
    const onVerify = vi.fn()
    render(
      <PluginDetailSheet
        open
        onOpenChange={vi.fn()}
        installed={{
          id: "photo-triage",
          version: "1.2.0",
          displayEn: "Photo Triage",
          displayZh: "照片筛选",
          descriptionEn: "Fast photo culling tool",
          distribution: "market",
          enabled: true,
          compatible: true,
          platforms: ["macos", "windows"],
          enginesBench: ">=1.50.0",
          aclCommands: ["photo_triage_scan", "ext_data_dir"],
          fileCount: 4,
          receiptChannel: "market",
          receiptOfficial: true,
          hasSigner: true,
        }}
        updateVersion="1.3.0"
        busy={false}
        readOnly={false}
        storageLoading={false}
        onLoadStorage={onLoadStorage}
        verifying={false}
        verifyReport={{
          extensionId: "photo-triage",
          version: "1.2.0",
          ok: true,
          manifestValid: true,
          platformSupported: true,
          engineCompatible: true,
          signatureVerified: true,
          filesVerified: true,
          revoked: false,
          fileCount: 4,
          totalBytes: 8192,
          receiptChannel: "market",
          receiptOfficial: true,
          signerDigest: "abc",
          errorCode: null,
          errorMessage: null,
          checkedAtUnix: 1700000000,
        }}
        onVerify={onVerify}
        onOpen={vi.fn()}
        onToggleEnabled={vi.fn()}
        onInstallOrUpdate={vi.fn()}
        onUninstall={vi.fn()}
      />,
    )

    expect(onLoadStorage).toHaveBeenCalledWith("photo-triage")
    expect(screen.getByText("Photo Triage")).toBeTruthy()
    expect(screen.getByText("extensionCenter.detail.verifyPassed")).toBeTruthy()
    expect(screen.getByText("extensionCenter.aclGroups.photoTriage")).toBeTruthy()
    expect(screen.getByText("extensionCenter.aclGroups.hostData")).toBeTruthy()

    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.detail.verifyBtn" }))
    expect(onVerify).toHaveBeenCalledWith("photo-triage")
  })
})

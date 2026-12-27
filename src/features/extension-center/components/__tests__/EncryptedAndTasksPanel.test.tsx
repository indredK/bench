import { fireEvent, render, screen, waitFor } from "@testing-library/react"
import { beforeEach, describe, expect, it, vi } from "vitest"

import {
  cancelBackgroundTask,
  fetchV2EncryptedCatalog,
  getV2DeviceStatus,
  installV2EncryptedPlugin,
  listBackgroundTasks,
  previewWorkflowDag,
} from "@/lib/tauri/commands/extension-center"
import {
  DEFAULT_ENCRYPTED_ROOT_PUBKEY,
  isValidEd25519PubkeyB64,
  isValidHttpsRegistryUrl,
} from "../../hooks/useRoadmapPanelController"
import { EncryptedAndTasksPanel } from "../EncryptedAndTasksPanel"

vi.mock("@/lib/tauri/commands/extension-center", () => ({
  cancelBackgroundTask: vi.fn(),
  fetchV2EncryptedCatalog: vi.fn(),
  getV2DeviceStatus: vi.fn(),
  installV2EncryptedPlugin: vi.fn(),
  listBackgroundTasks: vi.fn(),
  previewWorkflowDag: vi.fn(),
  submitBackgroundTask: vi.fn(),
}))
vi.mock("sonner", () => ({ toast: { success: vi.fn(), error: vi.fn() } }))
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string) => key,
    i18n: { language: "en", resolvedLanguage: "en" },
  }),
}))

describe("v2 source validation helpers", () => {
  it("validates clean HTTPS base URLs and 32-byte Ed25519 Base64 keys", () => {
    expect(isValidHttpsRegistryUrl("https://example.org/registry")).toBe(true)
    expect(isValidHttpsRegistryUrl("http://example.org/registry")).toBe(false)
    expect(isValidHttpsRegistryUrl("https://user:pass@example.org")).toBe(false)
    expect(isValidHttpsRegistryUrl("https://localhost/reg")).toBe(false)
    expect(isValidHttpsRegistryUrl("https://example.org/reg?x=1")).toBe(false)

    expect(isValidEd25519PubkeyB64(DEFAULT_ENCRYPTED_ROOT_PUBKEY)).toBe(true)
    expect(isValidEd25519PubkeyB64("short")).toBe(false)
    expect(isValidEd25519PubkeyB64("not base64!!!")).toBe(false)
  })
})

describe("EncryptedAndTasksPanel", () => {
  beforeEach(() => {
    vi.clearAllMocks()
    vi.mocked(getV2DeviceStatus).mockResolvedValue({
      deviceId: "dev-01",
      publicKeyB64: DEFAULT_ENCRYPTED_ROOT_PUBKEY,
      fingerprintSha256: "a".repeat(64),
      enrollRequestJson: '{"deviceId":"dev-01"}',
    })
    vi.mocked(listBackgroundTasks).mockResolvedValue([
      {
        taskId: "task-1",
        owner: "media",
        idempotencyKey: "job-1",
        lane: "network",
        state: "running",
        progressPct: 50,
        checkpoint: null,
        outputRef: null,
        attempts: 1,
      },
    ])
    vi.mocked(previewWorkflowDag).mockResolvedValue({
      workflowId: "media-ingest",
      orderedSteps: ["fetch", "transcribe"],
      stepCount: 2,
    })
  })

  it("shows locale-matched metadata, revocation notice, and requires consent before v2 install", async () => {
    vi.mocked(fetchV2EncryptedCatalog).mockResolvedValue({
      sourceId: "enc-main",
      revision: 7,
      expiresAt: "2099-01-01T00:00:00Z",
      revokedCount: 1,
      plugins: [
        {
          id: "secret-tool",
          displayEn: "Secret Tool EN",
          displayZh: "私密工具 ZH",
          versions: [
            {
              version: "1.2.0",
              platforms: ["macos", "windows"],
              enginesBench: ">=1.50.0",
              plaintextSize: 4096,
              yanked: false,
            },
          ],
        },
      ],
    })
    vi.mocked(installV2EncryptedPlugin).mockResolvedValue({
      success: true,
      message: "ok",
      exitCode: null,
      errorCode: null,
      permissionIssue: false,
    })
    const onInstalled = vi.fn()

    render(<EncryptedAndTasksPanel onInstalled={onInstalled} />)

    expect(getV2DeviceStatus).not.toHaveBeenCalled()
    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.encrypted.loadDevice" }))
    fireEvent.change(screen.getByPlaceholderText("extensionCenter.encrypted.urlPlaceholder"), {
      target: { value: "https://example.org/custom" },
    })
    await waitFor(() => expect(getV2DeviceStatus).toHaveBeenCalled())
    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.encrypted.fetchBtn" }))
    expect(await screen.findByText("Secret Tool EN")).toBeTruthy()
    expect(screen.queryByText("私密工具 ZH")).toBeNull()
    expect(screen.getByText("extensionCenter.encrypted.revokedNotice")).toBeTruthy()

    // Clicking install opens trust confirmation dialog instead of installing immediately.
    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.encrypted.installBtn" }))
    expect(installV2EncryptedPlugin).not.toHaveBeenCalled()
    expect(screen.getByText("extensionCenter.encrypted.installConfirmTitle")).toBeTruthy()

    const confirmBtn = screen.getByRole("button", {
      name: "extensionCenter.encrypted.installConfirmBtn",
    })
    expect((confirmBtn as HTMLButtonElement).disabled).toBe(true)

    fireEvent.click(screen.getByRole("checkbox"))
    fireEvent.click(confirmBtn)
    await waitFor(() =>
      expect(installV2EncryptedPlugin).toHaveBeenCalledWith(
        expect.objectContaining({ pluginId: "secret-tool", version: "1.2.0" }),
      ),
    )
    expect(onInstalled).toHaveBeenCalledOnce()
  })

  it("warns when root public key is customized and requires confirmation to cancel tasks", async () => {
    vi.mocked(cancelBackgroundTask).mockResolvedValue(true)
    render(<EncryptedAndTasksPanel onInstalled={vi.fn()} />)

    // Wait for tasks to load and show localized state badge.
    expect(await screen.findByText("extensionCenter.encrypted.taskState.running")).toBeTruthy()

    // Editing root pubkey shows custom trust anchor warning.
    const pubkeyInput = screen.getByLabelText("extensionCenter.encrypted.pubkeyLabel")
    fireEvent.change(pubkeyInput, {
      target: { value: "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=" },
    })
    expect(screen.getByText("extensionCenter.encrypted.pubkeyModifiedWarning")).toBeTruthy()

    // Cancel task opens DestructiveConfirmDialog.
    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.encrypted.cancelTask" }))
    expect(cancelBackgroundTask).not.toHaveBeenCalled()
    const cancelBtns = screen.getAllByRole("button", {
      name: "extensionCenter.encrypted.cancelTask",
    })
    fireEvent.click(cancelBtns[cancelBtns.length - 1])
    await waitFor(() => expect(cancelBackgroundTask).toHaveBeenCalledWith("task-1"))
  })
})

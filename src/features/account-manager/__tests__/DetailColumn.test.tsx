import { deferred } from "@/test-support/deferred"
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react"
import { toast } from "sonner"
import { afterEach, describe, expect, it, vi } from "vitest"
import { DetailColumn } from "@/features/account-manager/components/DetailColumn"
import { DEFAULT_LOGIN_DETECTION } from "@/lib/tauri/types/account-manager"
import type { RelayStation, StationAccount } from "@/lib/tauri/types/account-manager"

vi.mock("sonner", () => ({ toast: { success: vi.fn(), error: vi.fn() } }))
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key }),
}))

const station: RelayStation = {
  id: "station-1",
  remark: "Example",
  website: "https://example.com",
  createdAt: "2026-07-14 08:00",
  loginDetection: DEFAULT_LOGIN_DETECTION,
  authProfile: null,
}

const account: StationAccount = {
  id: "account-1",
  stationId: station.id,
  username: "alice",
  notes: "",
  phone: null,
  tgAccount: null,
  linkedAccount: null,
  inviteLink: null,
  loginMethods: [],
  status: "ready",
  lastLoginAt: null,
  lastRefreshedAt: null,
  createdAt: "2026-07-14 08:00",
  hasPassword: true,
}

function renderDetail(
  onRevealPassword = vi.fn(async () => "secret-value"),
  selectedAccount = account,
  onCopyPassword = vi.fn(async () => {}),
) {
  render(
    <DetailColumn
      station={station}
      account={selectedAccount}
      onOpenWebsite={vi.fn()}
      onRedetectProfile={vi.fn()}
      onRevealPassword={onRevealPassword}
      onCopyPassword={onCopyPassword}
      onProbeStrategyChange={vi.fn()}
    />,
  )
  return onRevealPassword
}

describe("DetailColumn password lifecycle", () => {
  afterEach(() => {
    vi.useRealTimers()
    vi.clearAllMocks()
  })

  it("does not offer to show a missing password", () => {
    renderDetail(undefined, { ...account, hasPassword: false })
    expect(
      screen.queryByRole("button", { name: "accountManager.detail.revealPassword" }),
    ).not.toBeInTheDocument()
  })

  it("only announces the failure when the host cannot copy", async () => {
    const failedCopy = vi.fn(async () => {}).mockRejectedValue(new Error("Unavailable"))
    renderDetail(undefined, account, failedCopy)
    const control = screen.getByText("••••••••")
    expect(control).toHaveRole("button")
    fireEvent.click(control)
    await waitFor(() =>
      expect(toast.error).toHaveBeenCalledWith("accountManager.toasts.copyPasswordFailed"),
    )
    expect(toast.success).not.toHaveBeenCalled()
  })

  it("clears plaintext immediately when the password is hidden", async () => {
    renderDetail()

    fireEvent.click(screen.getByRole("button", { name: "accountManager.detail.revealPassword" }))
    expect(await screen.findByText("secret-value")).toBeInTheDocument()

    fireEvent.click(screen.getByRole("button", { name: "accountManager.detail.hidePassword" }))
    expect(screen.queryByText("secret-value")).not.toBeInTheDocument()
  })

  it("clears plaintext after the 30 second reveal TTL", async () => {
    vi.useFakeTimers()
    renderDetail()

    fireEvent.click(screen.getByRole("button", { name: "accountManager.detail.revealPassword" }))
    await act(async () => {
      await Promise.resolve()
    })
    expect(screen.getByText("secret-value")).toBeInTheDocument()

    act(() => {
      vi.advanceTimersByTime(30_000)
    })

    expect(screen.queryByText("secret-value")).not.toBeInTheDocument()
    expect(
      screen.getByRole("button", { name: "accountManager.detail.revealPassword" }),
    ).toBeInTheDocument()
  })
})

describe("detail navigation", () => {
  it("clears a pending reveal when moving to the station and back", async () => {
    const pending = deferred<string>()
    renderDetail(vi.fn(() => pending.promise))
    fireEvent.click(screen.getByRole("button", { name: "accountManager.detail.revealPassword" }))
    fireEvent.mouseDown(screen.getByRole("tab", { name: "accountManager.detail.stationSection" }), {
      button: 0,
    })
    expect(screen.getByText(station.website)).toBeInTheDocument()
    fireEvent.mouseDown(screen.getByRole("tab", { name: "accountManager.detail.accountSection" }), {
      button: 0,
    })
    await act(async () => pending.resolve("stale-secret"))
    expect(screen.queryByText("stale-secret")).not.toBeInTheDocument()
    expect(
      screen.getByRole("button", { name: "accountManager.detail.revealPassword" }),
    ).toBeEnabled()
  })
})

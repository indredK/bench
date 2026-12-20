import { describe, expect, it } from "vitest"
import { classifyUpdaterError } from "../error-classifier"

describe("classifyUpdaterError", () => {
  it("classifies invalid remote release metadata as release info unavailable", () => {
    const result = classifyUpdaterError(
      "failed to check for updates: Could not fetch a valid release JSON from the remote",
      "check",
      "check failed",
    )

    expect(result.kind).toBe("releaseInfoUnavailable")
    expect(result.retryAction).toBe("check")
  })

  it("classifies install-time no-update errors as state changed", () => {
    const result = classifyUpdaterError(
      "failed to re-check updates before install: No update is currently available",
      "install",
      "install failed",
    )

    expect(result.kind).toBe("updateStateChanged")
    expect(result.retryAction).toBe("check")
  })

  it("classifies network issues during check separately from service-side metadata issues", () => {
    const result = classifyUpdaterError(
      "failed to check for updates: dns error: failed to lookup address information",
      "check",
      "check failed",
    )

    expect(result.kind).toBe("networkUnavailable")
    expect(result.retryAction).toBe("check")
  })

  it("classifies updater package signature failures separately from download failures", () => {
    const result = classifyUpdaterError(
      "failed to download and install update: The signature verification failed",
      "install",
      "install failed",
    )

    expect(result.kind).toBe("signatureVerificationFailed")
    expect(result.retryAction).toBe("check")
  })

  it("classifies reqwest transport failures as network unavailable", () => {
    const result = classifyUpdaterError(
      "failed to check for updates: error sending request for url (https://github.com/indredK/bench/releases/latest/download/latest.json)",
      "check",
      "check failed",
    )

    expect(result.kind).toBe("networkUnavailable")
    expect(result.retryAction).toBe("check")
  })

  it("classifies proxy connect failures as proxy unavailable, not generic network", () => {
    // A3-4: 代理拒绝连接 / 407 必须显式区分于笼统网络错误。
    const refused = classifyUpdaterError(
      "error sending request for url (https://example.com): connection refused through proxy",
      "check",
      "check failed",
    )
    expect(refused.kind).toBe("proxyUnavailable")
    expect(refused.retryAction).toBe("check")

    const authRequired = classifyUpdaterError(
      "download failed: proxy authentication required (407)",
      "install",
      "install failed",
    )
    expect(authRequired.kind).toBe("proxyUnavailable")
    expect(authRequired.retryAction).toBe("install")
  })

  it("classifies missing platform entries as release info unavailable", () => {
    const result = classifyUpdaterError(
      "failed to check for updates: the platform `darwin-aarch64` was not found in the response `platforms` object",
      "check",
      "check failed",
    )

    expect(result.kind).toBe("releaseInfoUnavailable")
    expect(result.retryAction).toBe("check")
  })

  it.each([
    ["UPDATER_ACCESS_FAILED", "accessFailed"],
    ["UPDATER_MANIFEST_INVALID", "releaseInfoUnavailable"],
    ["UPDATER_PLATFORM_MISSING", "releaseInfoUnavailable"],
    ["UPDATER_MANIFEST_NOT_FOUND", "releaseInfoUnavailable"],
    ["UPDATER_NETWORK_UNAVAILABLE", "networkUnavailable"],
    ["UPDATER_RATE_LIMITED", "rateLimited"],
  ] as const)("classifies structured check error %s", (code, expectedKind) => {
    const result = classifyUpdaterError({ code, message: "safe message" }, "check", "check failed")
    expect(result.kind).toBe(expectedKind)
  })

  it.each([
    ["UPDATER_SIGNATURE_INVALID", "signatureVerificationFailed"],
    ["UPDATER_DISK_FULL", "installBlocked"],
    ["UPDATER_PERMISSION_DENIED", "installBlocked"],
    ["UPDATER_UPDATE_NOT_AVAILABLE", "updateStateChanged"],
  ] as const)("classifies structured install error %s", (code, expectedKind) => {
    const result = classifyUpdaterError(
      { code, message: "safe message" },
      "install",
      "install failed",
    )
    expect(result.kind).toBe(expectedKind)
  })
})

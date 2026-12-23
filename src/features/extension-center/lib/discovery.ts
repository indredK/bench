import type { MarketExtensionSummary } from "@/lib/tauri/types/extension-center"

export function platformNames(platforms?: readonly string[]) {
  return platforms
    ?.map((platform) =>
      platform === "macos" ? "macOS" : platform === "windows" ? "Windows" : platform,
    )
    .join(" · ")
}

export function discoveryFields(entry?: MarketExtensionSummary, installedVersion?: string) {
  const details = entry?.discovery
  if (
    !details ||
    (installedVersion && (entry.claimRequired || details.version !== installedVersion))
  )
    return []
  return [...details.aliases, ...details.tags, ...details.categories]
}

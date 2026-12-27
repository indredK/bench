/**
 * Human-readable grouping for extension ACL host commands (product-spec §2.2-2.3).
 */

export type AclGroupKey =
  | "hostData"
  | "sidecarPipe"
  | "photoTriage"
  | "cleanSpace"
  | "appManager"
  | "terminology"
  | "pricing"
  | "douyinAssets"
  | "system"
  | "other"

export interface AclCommandGroup {
  key: AclGroupKey
  commands: string[]
  addedCommands: string[]
}

const GROUP_ORDER: readonly AclGroupKey[] = [
  "hostData",
  "sidecarPipe",
  "photoTriage",
  "cleanSpace",
  "appManager",
  "terminology",
  "pricing",
  "douyinAssets",
  "system",
  "other",
]

export function classifyAclCommand(command: string): AclGroupKey {
  if (
    command === "ext_data_dir" ||
    command === "ext_capabilities" ||
    command === "ext_list_installed" ||
    command === "ext_open"
  ) {
    return "hostData"
  }
  if (command.startsWith("ext_service_") || command.startsWith("ext_pipe_")) {
    return "sidecarPipe"
  }
  if (command.startsWith("photo_triage_")) {
    return "photoTriage"
  }
  if (
    command.includes("storage") ||
    command.includes("cleanup") ||
    command.includes("clean_space") ||
    command.startsWith("scan_dev_") ||
    command.startsWith("scan_custom_") ||
    command.startsWith("execute_category_") ||
    command.startsWith("get_category_items") ||
    command.startsWith("get_custom_cleanup") ||
    command.startsWith("stop_scan") ||
    command.startsWith("stop_custom_cleanup")
  ) {
    return "cleanSpace"
  }
  if (
    command.includes("_app") ||
    command.includes("_apps") ||
    command.startsWith("launch_app") ||
    command.startsWith("reveal_app")
  ) {
    return "appManager"
  }
  if (
    command.includes("terminology") ||
    command.includes("_industry") ||
    command.includes("_category") ||
    command.includes("_subcategory") ||
    command.includes("_term")
  ) {
    return "terminology"
  }
  if (command.includes("pricing_standard")) {
    return "pricing"
  }
  if (command.startsWith("douyin_assets_")) {
    return "douyinAssets"
  }
  if (
    command.startsWith("get_system_") ||
    command.startsWith("detect_env_") ||
    command.startsWith("query_port_") ||
    command.startsWith("ping_") ||
    command.startsWith("port_check") ||
    command.startsWith("get_local_ip") ||
    command.startsWith("get_wifi_")
  ) {
    return "system"
  }
  return "other"
}

export function groupAclCommands(
  commands: readonly string[],
  addedCommands?: readonly string[] | null,
): AclCommandGroup[] {
  const addedSet = new Set(addedCommands ?? [])
  const buckets = new Map<AclGroupKey, { commands: string[]; addedCommands: string[] }>()

  for (const command of commands) {
    const key = classifyAclCommand(command)
    let bucket = buckets.get(key)
    if (!bucket) {
      bucket = { commands: [], addedCommands: [] }
      buckets.set(key, bucket)
    }
    bucket.commands.push(command)
    if (addedSet.has(command)) {
      bucket.addedCommands.push(command)
    }
  }

  return GROUP_ORDER.flatMap((key) => {
    const bucket = buckets.get(key)
    if (!bucket) return []
    return [{ key, ...bucket }]
  })
}

export function formatBytes(bytes: number, locale: string): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "0 B"
  if (bytes < 1024) return `${bytes.toLocaleString(locale)} B`
  if (bytes < 1048576) {
    return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(bytes / 1024)} KiB`
  }
  if (bytes < 1073741824) {
    return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(bytes / 1048576)} MiB`
  }
  return `${new Intl.NumberFormat(locale, { maximumFractionDigits: 2 }).format(bytes / 1073741824)} GiB`
}

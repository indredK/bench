/**
 * Extension Center DTO / 插件中心 DTO: mirror Rust side; 与 Rust 侧一一对应.
 * 对应 `src-tauri/src/extension_host/commands.rs::ExtensionSummary` 与
 * `src-tauri/src/extension_host/market.rs`（P4 market）。
 */

/** 分发形态（与 Rust `ExtensionDistribution` 一致）。 */
export type ExtensionDistribution = "bundled" | "market"

/** 已安装插件摘要（Rust `ext_list_installed` 返回项）。 */
export interface ExtensionSummary {
  revoked?: boolean
  platforms?: string[]
  descriptionEn?: string | null
  descriptionZh?: string | null
  enginesBench?: string
  aclCommands?: string[]
  fileCount?: number
  expiresAt?: string | null
  receiptChannel?: string | null
  receiptOfficial?: boolean | null
  hasSigner?: boolean
  id: string
  version: string
  displayZh: string
  displayEn: string
  distribution: ExtensionDistribution
  enabled: boolean
  /** 宿主版本是否满足 manifest.engines.bench（不兼容时禁止打开）。 */
  compatible: boolean
}

/** 按需完整性核验报告（Rust `ext_verify_installed` 返回）。 */
export interface ExtensionVerifyReport {
  extensionId: string
  version: string | null
  ok: boolean
  manifestValid: boolean
  platformSupported: boolean
  engineCompatible: boolean
  signatureVerified: boolean
  filesVerified: boolean
  revoked: boolean
  fileCount: number
  totalBytes: number
  receiptChannel: string | null
  receiptOfficial: boolean | null
  signerDigest: string | null
  errorCode: string | null
  errorMessage: string | null
  checkedAtUnix: number
}

/** market 单版本条目（Rust `MarketVersionDto`；**不含下载 URL** —— D-007 信任边界）。 */
export interface MarketVersionSummary {
  version: string
  enginesBench: string
  size: number
  publishedAt: string | null
  yanked: boolean
  runtimeUnavailable?: boolean
  platformUnsupported?: boolean
  /** 宿主版本是否满足 engines（不满足禁止安装）。 */
  compatible: boolean
  /** 已安装（版本一致）。 */
  installed: boolean
  /** 已装版本更低（可升级）。 */
  updateAvailable: boolean
}

/** market 插件条目（Rust `MarketExtensionDto`）。 */
export interface MarketExtensionSummary {
  discovery?: {
    version: string
    aliases: string[]
    tags: string[]
    categories: string[]
    platforms: string[]
  } | null
  claimRequired?: boolean
  id: string
  displayEn: string
  displayZh: string | null
  descriptionEn: string | null
  descriptionZh: string | null
  publisherName: string | null
  versions: MarketVersionSummary[]
}

/** 吊销命中（Rust `RevokedHitDto`；宿主已强制禁用，UI 显著警示）。 */
export interface RevokedHit {
  id: string
  version: string
  reason: string
}

/** 安装预览（Rust `MarketInstallPreview`；A4-1 信任披露数据源）。 */
export interface MarketInstallPreview {
  catalogRevision: string
  packageSha256: string
  platforms: string[]
  hostRequirement: string
  payloadBytes: number
  addedCommands: string[] | null
  reviewId: string
  sourceLocation: string
  claimRequired: boolean
  requirements: { version: string; zh: string; en: string } | null
  id: string
  version: string
  displayEn: string
  displayZh: string | null
  publisherName: string | null
  sizeBytes: number
  /** 产物 manifest 申请的宿主命令（ACL 披露）。 */
  aclCommands: string[]
}

/** market 列表（Rust `ext_market_list` 返回）。 */
export interface MarketListing {
  missingVerificationKey?: boolean
  refreshRecordFailed?: boolean
  fromCache?: boolean
  cachedAtUnix?: number | null
  cacheStale?: boolean
  offlineErrorCode?: string | null
  unreadPluginIds?: string[]
  updatedAt: string | null
  extensions: MarketExtensionSummary[]
  revokedHits: RevokedHit[]
}

/** Host-owned native app state, independent of the remote extension registry. */
export interface NativeAppMarketItem {
  id: "local-toolbox" | "abb-dev-toolbox"
  supported: boolean
  installed: boolean
  conflict: boolean
  installedVersion: string | null
  availableVersion: string | null
  updateAvailable: boolean | null
}

/** 插件诊断（Rust `ext_diagnostics` 返回；JSONL 尾部行）。 */
export interface ExtensionDiagnostics {
  audit: string[]
  runtime: string[]
}

/** 宿主开放给插件空间的 IPC 命令清单（Rust `ext_capabilities` 返回）。 */
export interface HostCapability {
  /** 允许 `ext-*` 窗口调用的全部命令名（deny-by-default 白名单）。 */
  commands: string[]
}

/** 主面板内嵌子 Webview 的逻辑坐标与尺寸。 */
export interface EmbeddedBounds {
  x: number
  y: number
  width: number
  height: number
}

/** 私有插件市场与本地 PIN 锁状态（绝不含 Token 明文）。 */
export interface SourceProbe {
  reviewId: string
  location: string
  schemaVersion: number
  pluginCount: number
  catalogRevision: string
  publisherSample: string[]
  publisherCount: number
  unattributedCount: number
  configuredKeyDigest: string | null
}

export interface SourceRemoval {
  sourceId: string
  location: string
  plugins: string[]
  generation: number
}

export type SourceAdapterKind = "officialPublic" | "publicEncrypted" | "privateHttps" | "localDev"

export interface SourceSummary {
  sourceId: string
  kind: "default" | "private" | "custom"
  adapterKind: SourceAdapterKind
  location: string
  enabled: boolean
  trustAnchorRef: string | null
  hasCredential: boolean
  lastSuccessRevision: string | null
  lastError: string | null
}

export interface PrivateVaultStatus {
  marketScope?: string | null
  unlocked: boolean
  hasToken: boolean
  hasUpdateToken: boolean
  registrySource?: "default" | "private" | "custom"
  registryUrls?: string[]
  defaultRegistry?: string | null
  privateRegistry?: string | null
  registryUrl: string | null
  hasCustomPin: boolean
  sources?: SourceSummary[]
}

/** 插件受控本地 Sidecar 服务状态。 */
export interface ExtensionServiceStatus {
  extensionId: string
  running: boolean
  port: number | null
  pid: number | null
  baseUrl: string | null
  healthPath: string | null
}

/** 宿主 Sidecar 资源监控快照。 */
export interface SidecarResourceSnapshot {
  extensionId: string
  pid: number
  port: number
  memoryKb: number
  cpuPercent: number
  uptimeSecs: number
  baseUrl: string
}

/** 插件间数据管道消息。 */
export interface ExtensionPipeMessage {
  fromExtensionId: string
  targetExtensionId: string
  action: string
  payload: unknown
  timestampMs: number
}

export type RuntimeAction = "status" | "install" | "repair" | "remove"
export interface RuntimeRow {
  previous: number
  asset: {
    id: string
    version: string
    bytes: number
    source: string
    license: string
    sha: string
  }
  ready: boolean
  installed: boolean
  size: number
  cached: boolean
  users: string[]
}
export interface RuntimeReport {
  history: { id: string; version: string; action: string; time: number }[]
  cacheBytes: number
  root: string
  rows: RuntimeRow[]
  plugins: Record<
    string,
    { version: string; required: string[]; optional: string[]; zh: string; en: string }
  >
}

export interface DeviceIdentityDto {
  deviceId: string
  publicKeyB64: string
  fingerprintSha256: string
  enrollRequestJson: string
}

export interface EncryptedVersionDto {
  version: string
  platforms: string[]
  enginesBench: string
  plaintextSize: number
  yanked: boolean
}

export interface EncryptedPluginDto {
  id: string
  displayEn: string
  displayZh: string | null
  versions: EncryptedVersionDto[]
}

export interface EncryptedCatalogViewDto {
  sourceId: string
  revision: number
  expiresAt: string
  plugins: EncryptedPluginDto[]
  revokedCount: number
}

export interface PluginDataAccounting {
  codeBytes: number
  configBytes: number
  userDataBytes: number
  cacheBytes: number
  sharedRuntimeBytes: number
}

export type TaskLane = "network" | "cpu" | "deviceStream"
export type TaskState = "queued" | "running" | "paused" | "cancelled" | "failed" | "completed"

export interface BackgroundTask {
  taskId: string
  owner: string
  idempotencyKey: string
  lane: TaskLane
  state: TaskState
  progressPct: number
  checkpoint: string | null
  outputRef: string | null
  attempts: number
}

export interface WorkflowPreviewDto {
  workflowId: string
  orderedSteps: string[]
  stepCount: number
}

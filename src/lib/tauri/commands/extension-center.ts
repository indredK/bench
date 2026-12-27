/**
 * Extension Center IPC / 插件中心命令封装.
 */
import { TAURI_COMMANDS } from "@/lib/tauri/contracts"
import { invokeTauriCommand } from "@/lib/tauri/invoke"
import type {
  EmbeddedBounds,
  ExtensionDiagnostics,
  ExtensionPipeMessage,
  ExtensionServiceStatus,
  ExtensionSummary,
  ExtensionVerifyReport,
  HostCapability,
  MarketInstallPreview,
  MarketListing,
  NativeAppMarketItem,
  SourceProbe,
  SourceRemoval,
  PrivateVaultStatus,
  SidecarResourceSnapshot,
} from "@/lib/tauri/types/extension-center"
import type { OperationResult } from "@/lib/tauri/types/app-manager"

export function listInstalledExtensions() {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.listInstalled)
}

export function openExtension(extensionId: string, locale: string) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.open, { extensionId, locale })
}

export function openEmbeddedExtension(extensionId: string, locale: string, bounds: EmbeddedBounds) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.openEmbedded, {
    extensionId,
    locale,
    bounds,
  })
}

export function setEmbeddedExtensionBounds(extensionId: string, bounds: EmbeddedBounds) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.embedSetBounds, { extensionId, bounds })
}

export function hideAllEmbeddedExtensions() {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.embedHideAll)
}

export function closeEmbeddedExtension(extensionId: string) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.embedClose, { extensionId })
}

export function getPrivateVaultStatus(): Promise<PrivateVaultStatus> {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.privateVaultStatus)
}

export function unlockPrivateVault(pin: string): Promise<PrivateVaultStatus> {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.privateVaultUnlock, { pin })
}

export function lockPrivateVault(): Promise<PrivateVaultStatus> {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.privateVaultLock)
}

export function probeSource(location: string): Promise<SourceProbe> {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.privateVaultProbeSource, { location })
}

export function previewSourceRemoval(location: string) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.privateVaultRemovalPreview, { location })
}

export function removeSource(reviewed: SourceRemoval, clearCredential?: boolean) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.privateVaultRemoveSource, {
    reviewed,
    ...(clearCredential !== undefined ? { clearCredential } : {}),
  })
}

export function configurePrivateVault(params: {
  registryUrl?: string
  sourceReview?: string
  registrySource?: PrivateVaultStatus["registrySource"]
  token?: string
  clearTokenFlag?: boolean
  updateToken?: string
  clearUpdateToken?: boolean
}): Promise<PrivateVaultStatus> {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.privateVaultConfigure, params)
}

export function changePrivateVaultPin(
  currentPin: string,
  newPin: string,
): Promise<PrivateVaultStatus> {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.privateVaultChangePin, {
    currentPin,
    newPin,
  })
}

export function listRunningExtensionServices(): Promise<SidecarResourceSnapshot[]> {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.servicesListAll)
}

export function stopHostExtensionService(extensionId: string): Promise<void> {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.serviceStopHost, { extensionId })
}

export function setExtensionEnabled(extensionId: string, enabled: boolean) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.setEnabled, { extensionId, enabled })
}

export function uninstallExtension(extensionId: string) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.uninstall, { extensionId })
}

/**
 * 获取调用方插件窗口的私有数据目录（`$APPDATA/extension-data/<id>/`，spec §9.3）。
 *
 * 仅供 `ext-` 前缀窗口调用：目录从窗口 label 推导，宿主拒绝非插件窗口。
 * 插件 SDK（P4.5 `@bench/ext-sdk`）将封装此命令。
 */
export function getExtensionDataDir() {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.dataDir)
}

/** 浏览 market（canonical registry 由后端配置；renderer 不提交下载地址）。 */
export function listMarketExtensions() {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.marketList)
}

/** The host-owned native app catalog does not depend on the extension registry. */
export function listNativeMarketApps(): Promise<NativeAppMarketItem[]> {
  return invokeTauriCommand(TAURI_COMMANDS.nativeApps.marketList)
}

export function checkNativeAppVersions(): Promise<NativeAppMarketItem[]> {
  return invokeTauriCommand(TAURI_COMMANDS.nativeApps.checkVersions)
}

export function installNativeMarketApp(appId: NativeAppMarketItem["id"]): Promise<OperationResult> {
  return invokeTauriCommand(TAURI_COMMANDS.nativeApps.install, { appId })
}

export function uninstallNativeMarketApp(
  appId: NativeAppMarketItem["id"],
): Promise<OperationResult> {
  return invokeTauriCommand(TAURI_COMMANDS.nativeApps.uninstall, { appId })
}

export function openNativeMarketApp(appId: NativeAppMarketItem["id"]): Promise<OperationResult> {
  return invokeTauriCommand(TAURI_COMMANDS.nativeApps.open, { appId })
}

/**
 * 安装第一步：下载 → 全量校验 → 解压到预览目录，返回 ACL 披露信息。
 * 用户在信任弹窗确认后调 `commitMarketInstall` 完成落位（spec §6.1 / A4-1）。
 */
export function prepareMarketInstall(extensionId: string, version: string) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.marketPrepare, { extensionId, version })
}

export function cancelMarketInstall(reviewId: string) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.marketCancel, { reviewId })
}

/** 安装第二步（信任确认后）：重校验 → 版本单调 → 原子落位。 */
export function commitMarketInstall(
  extensionId: string,
  version: string,
  requirementsAccepted: boolean,
  reviewId: string,
  claimAccepted: boolean,
) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.marketCommit, {
    extensionId,
    version,
    requirementsAccepted,
    reviewId,
    claimAccepted,
  })
}

/** 标记市场新上架插件为已读（跨重启持久化，仅宿主窗口）。 */
export function markMarketPluginsSeen(pluginIds: string[]) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.marketMarkSeen, { pluginIds })
}

/** 对已安装插件执行按需完整性核验（manifest / 平台 / 引擎 / 签名 / 逐文件 SHA-256）。 */
export function verifyInstalledExtension(extensionId: string): Promise<ExtensionVerifyReport> {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.verifyInstalled, { extensionId })
}

/** 读取插件子系统诊断（审计日志 + 运行时错误尾部）。 */
export function getExtensionDiagnostics() {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.diagnostics)
}

/**
 * 返回宿主开放给插件空间的 IPC 命令清单（能力面快照，spec §9.4）。
 *
 * 插件可在运行时拉取后校验自身 `acl.commands`，避免依赖仓库同目录或
 * 试错式调用。命令名集合即 `EXTENSION_ALLOWED_COMMANDS` 的只读视图。
 */
export function getExtensionCapabilities(): Promise<HostCapability> {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.capabilities)
}

export type {
  EmbeddedBounds,
  ExtensionSummary,
  ExtensionVerifyReport,
  ExtensionPipeMessage,
  ExtensionServiceStatus,
  MarketListing,
  MarketInstallPreview,
  ExtensionDiagnostics,
  HostCapability,
  NativeAppMarketItem,
  SourceProbe,
  SourceRemoval,
  PrivateVaultStatus,
  SidecarResourceSnapshot,
}

import type { RuntimeAction, TaskLane } from "@/lib/tauri/types/extension-center"
export function manageRuntime(action: RuntimeAction, ids: string[] = []) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.runtime, { action, ids })
}

export function getV2DeviceStatus() {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.v2DeviceStatus)
}

export function fetchV2EncryptedCatalog(baseUrl: string, rootPubkeyB64: string) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.v2FetchCatalog, {
    baseUrl,
    rootPubkeyB64,
  })
}

export function installV2EncryptedPlugin(params: {
  baseUrl: string
  rootPubkeyB64: string
  pluginId: string
  version: string
}) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.v2InstallPlugin, params)
}

export function getPluginDataAccounting(pluginId: string) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.dataAccounting, { pluginId })
}

export function listBackgroundTasks() {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.tasksList)
}

export function submitBackgroundTask(owner: string, idempotencyKey: string, lane: TaskLane) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.tasksSubmit, {
    owner,
    idempotencyKey,
    lane,
  })
}

export function cancelBackgroundTask(taskId: string) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.tasksCancel, { taskId })
}

export function previewWorkflowDag(workflowId: string) {
  return invokeTauriCommand(TAURI_COMMANDS.extensionHost.workflowsPreview, { workflowId })
}

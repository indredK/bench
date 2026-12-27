/**
 * IPC Contracts / 通信契约: define command/event contracts; 只定义命令与事件契约.
 */
import type {
  AppScanResult,
  AppIconBase64,
  BatchOperationResult,
  InstallFinishedEvent,
  InstallProgressEvent,
  InstallSource,
  OperationResult,
  UpdateScanReport,
} from "@/lib/tauri/types/app-manager"
import type {
  RuntimeReport,
  RuntimeAction,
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
  DeviceIdentityDto,
  EncryptedCatalogViewDto,
  PluginDataAccounting,
  BackgroundTask,
  TaskLane,
  WorkflowPreviewDto,
} from "@/lib/tauri/types/extension-center"
import type {
  BrowserExtensionExport,
  BrowserExtensionStatus,
  McpInstallResult,
  McpTargetStatus,
} from "@/lib/tauri/types/browser-ext"
import type { CommandCard, CommandMarketListing } from "@/lib/tauri/types/command-center"
import type {
  AccountManagerCapabilities,
  AccountLogsResponse,
  AuthProfile,
  AuthProxyDrainResult,
  AuthProxyInboxStatus,
  AuthProxyResult,
  BrowserCaptureOutcome,
  BrowserDailySyncOutcome,
  BrowserInjectStatus,
  BrowserOpenOutcome,
  BrowserOpenResult,
  BrowserOptionDto,
  BrowserProbeOutcome,
  BrowserSessionPreview,
  BrowserStationCaptureOutcome,
  BrowserStatusOutcome,
  ChromeStoreAvailability,
  DeletionReport,
  ExternalApp,
  ExternalAppBinding,
  LoginDetectionConfig,
  LoginMethod,
  LoginFingerprintCaptureResult,
  LoginFingerprintDetail,
  LoginRulesOverview,
  LoginRulesUpdateReport,
  LoginRulesUpdateScope,
  NetworkProxyConfig,
  PasswordAction,
  ProbeStrategy,
  RefreshReport,
  RefreshSchedule,
  RelayDataExportResult,
  RelayDataImportResult,
  RelayExportMode,
  RelayStation,
  StationAccount,
  StationUrlMatch,
} from "@/lib/tauri/types/account-manager"
import type {
  CleanupCommandDef,
  CleanupResult,
  CustomCleanupFinalResult,
  CustomCleanupProgress,
  ProjectInfo,
  ScanResult,
} from "@/lib/tauri/types/dev-cleaner"
import type { EnvScanDonePayload } from "@/lib/tauri/types/env-detector"
import type { KillPidResult, KillTarget, PortProcessDetail } from "@/lib/tauri/types/port-manager"
import type {
  CapabilityPackInfo,
  CapabilityPackInstallResult,
  DefaultRouteInfo,
  DefaultsOverride,
  DnsLookupResult,
  FirewallStatus,
  HostsOverride,
  LocalNetworkSummary,
  NetworkProbeCapabilities,
  NetworkProbeDefaultsCatalog,
  PingProbeResult,
  ProbeNode,
  ProbeTargetResult,
  SitesProbeResult,
  SpeedSource,
  SpeedTestResult,
  HealthCheckItem,
  HealthScanResult,
  FixResult,
  CaptivePortalResult,
  PublicIpInfo,
  ProxyVpnStatus,
  TracerouteHop,
  TracerouteResult,
  Ipv6StackResult,
  PathMtuResult,
  ScanSessionEvent,
  TcpConnectResult,
  PollutionReport,
  WhoisInfo,
  DnsSecCheckResult,
  PortScanResult,
  NatProbeResult,
  NtpProbeResult,
  LanDiscoveryResult,
  LanServicesResult,
  PcapDiagResult,
  MultiNodeDnsResult,
  GlobalpingMeasurementKind,
  GlobalpingMeasurementResult,
} from "@/lib/tauri/types/network-probe"
import type { CardKind, RunResult } from "@/lib/tauri/types/command-center"
import type {
  SleepConfig,
  SleepState,
  LoginItem,
  LaunchService,
  PingResult,
  PortCheckResult,
  IpInfo,
  WifiInfo,
  MenuBarAutoHideMode,
  LowPowerMode,
  SystemSettingsSnapshot,
} from "@/lib/tauri/types/system-settings"
import type { SystemInfoData } from "@/lib/tauri/types/system-info"
import type {
  DeleteEmptyDirsResult,
  EmptyDirsResult,
  ExportResult,
  MoveResult,
  PhotoTriageCapabilities,
  PruneResult,
  ProxyPath,
  RecentAlbum,
  RestoreResult,
  ScanStartResult,
  ScanStatus,
  TriageManifest,
  TrashResult,
} from "@/lib/tauri/types/photo-triage"
import type {
  Industry,
  Term,
  TermCategory,
  TermInput,
  TermSubcategory,
  TerminologyBundle,
} from "@/lib/tauri/types/terminology"
import type { ModelPricing, PricingStandard } from "@/lib/tauri/types/token-calculator"
import type {
  CapturedItemPage,
  DeleteOutcome,
  DouyinCapabilities,
  ImportFilesOutcome,
} from "@/lib/tauri/types/douyin-content-assets"
import type {
  AppUpdateDownloadEvent,
  AppUpdateInfo,
  AppUpdateInstallResult,
} from "@/lib/tauri/types/updater"
import type { StartupIssue } from "@/lib/tauri/types/bootstrap"
import type {
  StorageOverview,
  StorageItem,
  StorageCategory,
  ScanStartPayload,
  CleanupRecord,
  FolderScanResult,
  CategoryCleanupResult,
  CleanupItemInput,
} from "@/lib/tauri/types/clean-space"

type TauriCommandSpec<Name extends string, Args, Result> = {
  readonly name: Name
  readonly __args?: Args
  readonly __result?: Result
}

function defineTauriCommand<Args, Result>() {
  return <const Name extends string>(name: Name) =>
    ({ name }) as TauriCommandSpec<Name, Args, Result>
}

export const TAURI_COMMAND_CONTRACTS = {
  check_for_app_update: defineTauriCommand<undefined, AppUpdateInfo>()("check_for_app_update"),
  download_and_install_app_update: defineTauriCommand<undefined, AppUpdateInstallResult>()(
    "download_and_install_app_update",
  ),
  cancel_app_update_download: defineTauriCommand<undefined, void>()("cancel_app_update_download"),
  restart_after_update: defineTauriCommand<undefined, void>()("restart_after_update"),
  get_current_app_version: defineTauriCommand<undefined, string>()("get_current_app_version"),
  mark_main_ready: defineTauriCommand<undefined, void>()("mark_main_ready"),
  is_main_ready: defineTauriCommand<undefined, boolean>()("is_main_ready"),
  list_startup_issues: defineTauriCommand<undefined, StartupIssue[]>()("list_startup_issues"),
  was_launched_at_login: defineTauriCommand<undefined, boolean>()("was_launched_at_login"),
  scan_installed_apps: defineTauriCommand<undefined, AppScanResult>()("scan_installed_apps"),
  cancel_app_inventory_scan: defineTauriCommand<undefined, boolean>()("cancel_app_inventory_scan"),
  get_cached_app_inventory: defineTauriCommand<undefined, AppScanResult | null>()(
    "get_cached_app_inventory",
  ),
  get_app_icon_base64: defineTauriCommand<{ appId: string }, AppIconBase64>()(
    "get_app_icon_base64",
  ),
  launch_app: defineTauriCommand<{ appId: string }, void>()("launch_app"),
  reveal_app_in_finder: defineTauriCommand<{ appId: string }, void>()("reveal_app_in_finder"),
  authorize_mac_app: defineTauriCommand<{ appId: string }, OperationResult>()("authorize_mac_app"),
  check_managed_app_updates: defineTauriCommand<{ appIds: string[] }, string[]>()(
    "check_managed_app_updates",
  ),
  upgrade_app: defineTauriCommand<{ appId: string }, OperationResult>()("upgrade_app"),
  uninstall_app: defineTauriCommand<{ appId: string }, OperationResult>()("uninstall_app"),
  batch_upgrade_apps: defineTauriCommand<{ appIds: string[] }, BatchOperationResult>()(
    "batch_upgrade_apps",
  ),
  batch_uninstall_apps: defineTauriCommand<{ appIds: string[] }, BatchOperationResult>()(
    "batch_uninstall_apps",
  ),
  install_app: defineTauriCommand<
    { appId: string; installSource: InstallSource },
    OperationResult
  >()("install_app"),
  cancel_batch_operation: defineTauriCommand<undefined, boolean>()("cancel_batch_operation"),
  check_all_app_updates: defineTauriCommand<{ forceRefresh?: boolean }, UpdateScanReport>()(
    "check_all_app_updates",
  ),
  open_in_mac_app_store: defineTauriCommand<{ adamId: string }, void>()("open_in_mac_app_store"),
  open_in_mac_app_store_updates: defineTauriCommand<undefined, void>()(
    "open_in_mac_app_store_updates",
  ),
  install_app_update: defineTauriCommand<
    { request: { updateId: string; inventoryRevision: number } },
    void
  >()("install_app_update"),
  cancel_app_update: defineTauriCommand<{ appId: string }, void>()("cancel_app_update"),
  scan_dev_projects: defineTauriCommand<{ rootPath: string }, ScanResult>()("scan_dev_projects"),
  cleanup_projects: defineTauriCommand<{ projects: ProjectInfo[] }, CleanupResult>()(
    "cleanup_projects",
  ),
  stop_scan: defineTauriCommand<undefined, void>()("stop_scan"),
  get_custom_cleanup_commands: defineTauriCommand<undefined, CleanupCommandDef[]>()(
    "get_custom_cleanup_commands",
  ),
  execute_custom_cleanup: defineTauriCommand<{ commandIds: string[] }, CustomCleanupFinalResult>()(
    "execute_custom_cleanup",
  ),
  stop_custom_cleanup: defineTauriCommand<undefined, void>()("stop_custom_cleanup"),
  detect_env_tools: defineTauriCommand<undefined, void>()("detect_env_tools"),
  get_system_info: defineTauriCommand<undefined, SystemInfoData>()("get_system_info"),
  query_port_processes: defineTauriCommand<{ ports: number[] }, PortProcessDetail[]>()(
    "query_port_processes",
  ),
  kill_processes: defineTauriCommand<{ targets: KillTarget[] }, KillPidResult[]>()(
    "kill_processes",
  ),
  list_command_cards: defineTauriCommand<undefined, CommandCard[]>()("list_command_cards"),
  command_market_list: defineTauriCommand<undefined, CommandMarketListing>()("command_market_list"),
  command_market_install: defineTauriCommand<{ commandId: string }, void>()(
    "command_market_install",
  ),
  save_command_cards: defineTauriCommand<{ cards: CommandCard[] }, void>()("save_command_cards"),
  upsert_command_card: defineTauriCommand<{ card: CommandCard }, CommandCard[]>()(
    "upsert_command_card",
  ),
  delete_command_card: defineTauriCommand<{ id: string }, CommandCard[]>()("delete_command_card"),
  run_command_card: defineTauriCommand<{ kind: CardKind; command: string }, RunResult>()(
    "run_command_card",
  ),
  cancel_command_card: defineTauriCommand<undefined, void>()("cancel_command_card"),
  export_command_cards: defineTauriCommand<{ path: string; cards: CommandCard[] }, number>()(
    "export_command_cards",
  ),
  import_command_cards: defineTauriCommand<{ path: string }, CommandCard[]>()(
    "import_command_cards",
  ),
  set_window_theme: defineTauriCommand<
    { theme: "default" | "glass"; appearance: "light" | "dark" },
    void
  >()("set_window_theme"),
  get_account_manager_capabilities: defineTauriCommand<undefined, AccountManagerCapabilities>()(
    "get_account_manager_capabilities",
  ),
  retry_account_manager_init: defineTauriCommand<undefined, void>()("retry_account_manager_init"),
  unlock_account_manager: defineTauriCommand<undefined, void>()("unlock_account_manager"),
  list_stations: defineTauriCommand<undefined, RelayStation[]>()("list_stations"),
  create_station: defineTauriCommand<
    { remark: string; website: string; loginDetection?: LoginDetectionConfig | null },
    RelayStation
  >()("create_station"),
  update_station: defineTauriCommand<
    {
      id: string
      remark?: string | null
      website?: string | null
      loginDetection?: LoginDetectionConfig | null
      sessionTtlHours?: number | null
    },
    RelayStation
  >()("update_station"),
  delete_station: defineTauriCommand<{ id: string }, DeletionReport>()("delete_station"),
  list_all_accounts: defineTauriCommand<undefined, StationAccount[]>()("list_all_accounts"),
  create_account: defineTauriCommand<
    {
      stationId: string
      username: string
      password?: string | null
      notes: string
      phone?: string | null
      tgAccount?: string | null
      linkedAccount?: string | null
      inviteLink?: string | null
      loginMethods?: LoginMethod[]
    },
    StationAccount
  >()("create_account"),
  update_account: defineTauriCommand<
    {
      id: string
      username?: string | null
      notes?: string | null
      phone?: string | null
      tgAccount?: string | null
      linkedAccount?: string | null
      inviteLink?: string | null
      loginMethods?: LoginMethod[]
    },
    StationAccount
  >()("update_account"),
  delete_account: defineTauriCommand<{ id: string }, DeletionReport>()("delete_account"),
  reveal_password: defineTauriCommand<{ accountId: string }, string>()("reveal_password"),
  set_password: defineTauriCommand<{ accountId: string; password: string }, void>()("set_password"),
  copy_password_to_clipboard: defineTauriCommand<{ accountId: string }, void>()(
    "copy_password_to_clipboard",
  ),
  export_account_snapshot: defineTauriCommand<{ accountId: string }, string>()(
    "export_account_snapshot",
  ),
  open_login_window: defineTauriCommand<
    { accountId: string; returnUrl?: string | null; url?: string | null },
    void
  >()("open_login_window"),
  refresh_account: defineTauriCommand<{ accountId: string }, StationAccount>()("refresh_account"),
  refresh_station: defineTauriCommand<{ stationId: string }, RefreshReport>()("refresh_station"),
  refresh_all: defineTauriCommand<undefined, RefreshReport>()("refresh_all"),
  get_login_rules_overview: defineTauriCommand<{ website: string }, LoginRulesOverview>()(
    "get_login_rules_overview",
  ),
  update_login_rules: defineTauriCommand<
    { scope: LoginRulesUpdateScope; website?: string | null },
    LoginRulesUpdateReport
  >()("update_login_rules"),
  export_relay_data: defineTauriCommand<
    { path: string; mode?: RelayExportMode | null },
    RelayDataExportResult
  >()("export_relay_data"),
  import_relay_data: defineTauriCommand<{ path: string }, RelayDataImportResult>()(
    "import_relay_data",
  ),
  reorder_stations: defineTauriCommand<{ orderedIds: string[] }, RelayStation[]>()(
    "reorder_stations",
  ),
  reorder_accounts: defineTauriCommand<
    { stationId: string; orderedIds: string[] },
    StationAccount[]
  >()("reorder_accounts"),
  detect_station_auth_profile: defineTauriCommand<
    { stationId: string; accountId?: string | null },
    AuthProfile
  >()("detect_station_auth_profile"),
  set_probe_strategy: defineTauriCommand<
    { stationId: string; strategy: ProbeStrategy },
    RelayStation
  >()("set_probe_strategy"),
  reset_probe_strategy: defineTauriCommand<{ stationId: string }, RelayStation>()(
    "reset_probe_strategy",
  ),
  create_ephemeral_account: defineTauriCommand<
    { website: string; username: string; stationId?: string | null },
    StationAccount
  >()("create_ephemeral_account"),
  set_session_ttl: defineTauriCommand<{ stationId: string; ttlHours: number }, RelayStation>()(
    "set_session_ttl",
  ),
  set_station_network_proxy: defineTauriCommand<
    {
      stationId: string
      config: NetworkProxyConfig | null
      passwordAction: PasswordAction
    },
    RelayStation
  >()("set_station_network_proxy"),
  set_account_proxy_enabled: defineTauriCommand<
    { accountId: string; enabled: boolean },
    StationAccount
  >()("set_account_proxy_enabled"),
  set_account_refresh_schedule: defineTauriCommand<
    { accountId: string; schedule: RefreshSchedule | null },
    StationAccount
  >()("set_account_refresh_schedule"),
  list_account_logs: defineTauriCommand<{ accountId: string }, AccountLogsResponse>()(
    "list_account_logs",
  ),
  match_stations_by_url: defineTauriCommand<{ url: string }, StationUrlMatch[]>()(
    "match_stations_by_url",
  ),
  capture_login_fingerprint: defineTauriCommand<
    { stationId: string; accountId: string },
    LoginFingerprintCaptureResult
  >()("capture_login_fingerprint"),
  confirm_login_fingerprint: defineTauriCommand<
    { stationId: string; accountId: string },
    StationAccount
  >()("confirm_login_fingerprint"),
  get_login_fingerprint_detail: defineTauriCommand<
    { stationId: string },
    LoginFingerprintDetail | null
  >()("get_login_fingerprint_detail"),
  proxy_login: defineTauriCommand<{ accountId: string; ticketId: string }, AuthProxyResult>()(
    "proxy_login",
  ),
  handle_browser_open: defineTauriCommand<{ url: string }, BrowserOpenResult>()(
    "handle_browser_open",
  ),
  get_auth_proxy_inbox_status: defineTauriCommand<undefined, AuthProxyInboxStatus>()(
    "get_auth_proxy_inbox_status",
  ),
  drain_auth_proxy_request: defineTauriCommand<undefined, AuthProxyDrainResult>()(
    "drain_auth_proxy_request",
  ),
  proxy_login_new_account: defineTauriCommand<
    {
      ticketId: string
      username?: string | null
    },
    StationAccount
  >()("proxy_login_new_account"),
  list_external_apps: defineTauriCommand<
    { stationId?: string | null; accountId?: string | null },
    ExternalApp[]
  >()("list_external_apps"),
  remove_external_app: defineTauriCommand<{ appId: string }, void>()("remove_external_app"),
  list_external_app_bindings: defineTauriCommand<
    { accountId?: string | null },
    ExternalAppBinding[]
  >()("list_external_app_bindings"),
  // 互通 I1/I2 — 账号 ↔ 浏览器会话互操作
  browser_session_browsers: defineTauriCommand<undefined, BrowserOptionDto[]>()(
    "browser_session_browsers",
  ),
  browser_session_open: defineTauriCommand<
    {
      accountId: string
      browserId?: string | null
      injectSession: boolean
      resetProfile: boolean
    },
    BrowserOpenOutcome
  >()("browser_session_open"),
  browser_session_sync_daily: defineTauriCommand<
    { accountId: string; browserId?: string | null },
    BrowserDailySyncOutcome
  >()("browser_session_sync_daily"),
  browser_session_inject_status: defineTauriCommand<{ taskId: string }, BrowserInjectStatus>()(
    "browser_session_inject_status",
  ),
  browser_session_status: defineTauriCommand<{ accountId: string }, BrowserStatusOutcome>()(
    "browser_session_status",
  ),
  browser_session_close: defineTauriCommand<{ accountId: string }, boolean>()(
    "browser_session_close",
  ),
  browser_session_capture: defineTauriCommand<
    { accountId: string; force: boolean },
    BrowserCaptureOutcome
  >()("browser_session_capture"),
  browser_session_chrome_store_status: defineTauriCommand<undefined, ChromeStoreAvailability>()(
    "browser_session_chrome_store_status",
  ),
  browser_session_import_from_chrome: defineTauriCommand<
    { accountId: string; force: boolean },
    BrowserCaptureOutcome
  >()("browser_session_import_from_chrome"),
  browser_session_probe: defineTauriCommand<{ accountId: string }, BrowserProbeOutcome>()(
    "browser_session_probe",
  ),
  browser_session_clear_profile: defineTauriCommand<{ accountId: string }, boolean>()(
    "browser_session_clear_profile",
  ),
  // 站点维度互通（账号列表头部入口：手动登录 + 回采）
  browser_session_open_station: defineTauriCommand<
    {
      stationId: string
      browserId?: string | null
      resetProfile: boolean
    },
    BrowserOpenOutcome
  >()("browser_session_open_station"),
  browser_session_status_station: defineTauriCommand<{ stationId: string }, BrowserStatusOutcome>()(
    "browser_session_status_station",
  ),
  browser_session_close_station: defineTauriCommand<{ stationId: string }, boolean>()(
    "browser_session_close_station",
  ),
  browser_session_preview_station: defineTauriCommand<
    { stationId: string },
    BrowserSessionPreview
  >()("browser_session_preview_station"),
  browser_session_capture_station: defineTauriCommand<
    {
      stationId: string
      targetAccountId?: string | null
      newUsername?: string | null
      newPassword?: string | null
      force: boolean
    },
    BrowserStationCaptureOutcome
  >()("browser_session_capture_station"),
  list_pricing_standards: defineTauriCommand<undefined, PricingStandard[]>()(
    "list_pricing_standards",
  ),
  create_pricing_standard: defineTauriCommand<
    { name: string; models: ModelPricing[] },
    PricingStandard
  >()("create_pricing_standard"),
  update_pricing_standard: defineTauriCommand<
    { id: string; name?: string | null; models?: ModelPricing[] | null },
    PricingStandard
  >()("update_pricing_standard"),
  delete_pricing_standard: defineTauriCommand<{ id: string }, void>()("delete_pricing_standard"),
  // douyin-content-assets 能力面（DCA-01；与 acl.rs 白名单 / manifest acl 同步）
  douyin_assets_get_capabilities: defineTauriCommand<undefined, DouyinCapabilities>()(
    "douyin_assets_get_capabilities",
  ),
  douyin_assets_list_items: defineTauriCommand<
    {
      offset?: number
      limit?: number
      listType?: string
      search?: string
    },
    CapturedItemPage
  >()("douyin_assets_list_items"),
  douyin_assets_import_files: defineTauriCommand<undefined, ImportFilesOutcome>()(
    "douyin_assets_import_files",
  ),
  douyin_assets_delete_items: defineTauriCommand<
    { itemIds?: string[]; assetIds?: string[] },
    DeleteOutcome
  >()("douyin_assets_delete_items"),
  list_terminology_data: defineTauriCommand<undefined, TerminologyBundle>()(
    "list_terminology_data",
  ),
  create_industry: defineTauriCommand<{ label: string }, Industry>()("create_industry"),
  update_industry: defineTauriCommand<{ id: string; label: string }, Industry>()("update_industry"),
  delete_industry: defineTauriCommand<{ id: string }, void>()("delete_industry"),
  create_category: defineTauriCommand<{ industryId: string; label: string }, TermCategory>()(
    "create_category",
  ),
  update_category: defineTauriCommand<
    { industryId: string; categoryId: string; label: string },
    TermCategory
  >()("update_category"),
  delete_category: defineTauriCommand<{ industryId: string; categoryId: string }, void>()(
    "delete_category",
  ),
  create_subcategory: defineTauriCommand<
    { industryId: string; categoryId: string; label: string },
    TermSubcategory
  >()("create_subcategory"),
  update_subcategory: defineTauriCommand<
    { industryId: string; categoryId: string; subcategoryId: string; label: string },
    TermSubcategory
  >()("update_subcategory"),
  delete_subcategory: defineTauriCommand<
    { industryId: string; categoryId: string; subcategoryId: string },
    void
  >()("delete_subcategory"),
  create_term: defineTauriCommand<TermInput, Term>()("create_term"),
  update_term: defineTauriCommand<{ term: Term }, Term>()("update_term"),
  delete_term: defineTauriCommand<{ id: string }, void>()("delete_term"),
  set_term_pinned: defineTauriCommand<{ id: string; value: boolean }, void>()("set_term_pinned"),
  // sleep inhibitor
  toggle_sleep_inhibitor: defineTauriCommand<
    { config: SleepConfig; enabled: boolean },
    SleepState
  >()("toggle_sleep_inhibitor"),
  get_sleep_inhibitor_state: defineTauriCommand<undefined, SleepState>()(
    "get_sleep_inhibitor_state",
  ),
  // system settings - finder
  set_finder_show_hidden_files: defineTauriCommand<{ show: boolean }, void>()(
    "set_finder_show_hidden_files",
  ),
  set_finder_show_pathbar: defineTauriCommand<{ show: boolean }, void>()("set_finder_show_pathbar"),
  set_finder_show_statusbar: defineTauriCommand<{ show: boolean }, void>()(
    "set_finder_show_statusbar",
  ),
  set_finder_show_library_dir: defineTauriCommand<{ show: boolean }, void>()(
    "set_finder_show_library_dir",
  ),
  set_finder_show_file_extensions: defineTauriCommand<{ show: boolean }, void>()(
    "set_finder_show_file_extensions",
  ),
  set_finder_no_ds_store: defineTauriCommand<{ noDs: boolean }, void>()("set_finder_no_ds_store"),
  // system settings - dock
  get_dock_orientation: defineTauriCommand<undefined, string>()("get_dock_orientation"),
  set_dock_orientation: defineTauriCommand<{ pos: string }, void>()("set_dock_orientation"),
  get_minimize_scale_enabled: defineTauriCommand<undefined, boolean>()(
    "get_minimize_scale_enabled",
  ),
  set_minimize_scale_enabled: defineTauriCommand<{ enabled: boolean }, void>()(
    "set_minimize_scale_enabled",
  ),
  // system settings - keyboard
  get_keyboard_fn_key_state: defineTauriCommand<undefined, boolean>()("get_keyboard_fn_key_state"),
  set_keyboard_fn_key_state: defineTauriCommand<{ useFn: boolean }, void>()(
    "set_keyboard_fn_key_state",
  ),
  get_auto_correct_state: defineTauriCommand<undefined, boolean>()("get_auto_correct_state"),
  set_auto_correct_state: defineTauriCommand<{ enabled: boolean }, void>()(
    "set_auto_correct_state",
  ),
  get_smart_quotes_state: defineTauriCommand<undefined, boolean>()("get_smart_quotes_state"),
  set_smart_quotes_state: defineTauriCommand<{ enabled: boolean }, void>()(
    "set_smart_quotes_state",
  ),
  get_smart_dashes_state: defineTauriCommand<undefined, boolean>()("get_smart_dashes_state"),
  set_smart_dashes_state: defineTauriCommand<{ enabled: boolean }, void>()(
    "set_smart_dashes_state",
  ),
  get_auto_capitalize_state: defineTauriCommand<undefined, boolean>()("get_auto_capitalize_state"),
  set_auto_capitalize_state: defineTauriCommand<{ enabled: boolean }, void>()(
    "set_auto_capitalize_state",
  ),
  // system settings - display
  get_display_battery_percent: defineTauriCommand<undefined, boolean>()(
    "get_display_battery_percent",
  ),
  set_display_battery_percent: defineTauriCommand<{ show: boolean }, void>()(
    "set_display_battery_percent",
  ),
  // system settings - network
  set_network_firewall_state: defineTauriCommand<{ enable: boolean }, void>()(
    "set_network_firewall_state",
  ),
  set_network_ssh_state: defineTauriCommand<{ enable: boolean }, void>()("set_network_ssh_state"),
  set_network_screen_sharing_state: defineTauriCommand<{ enable: boolean }, void>()(
    "set_network_screen_sharing_state",
  ),
  set_network_airdrop_disabled: defineTauriCommand<{ disable: boolean }, void>()(
    "set_network_airdrop_disabled",
  ),
  // system settings - screenshot
  set_screenshot_format: defineTauriCommand<{ format: string }, void>()("set_screenshot_format"),
  set_screenshot_disable_shadow: defineTauriCommand<{ disable: boolean }, void>()(
    "set_screenshot_disable_shadow",
  ),
  set_screenshot_show_thumbnail: defineTauriCommand<{ show: boolean }, void>()(
    "set_screenshot_show_thumbnail",
  ),
  set_screenshot_save_location: defineTauriCommand<{ path: string }, void>()(
    "set_screenshot_save_location",
  ),
  get_system_settings_snapshot: defineTauriCommand<undefined, SystemSettingsSnapshot>()(
    "get_system_settings_snapshot",
  ),
  // system settings - quick actions
  lock_screen: defineTauriCommand<undefined, void>()("lock_screen"),
  empty_trash: defineTauriCommand<undefined, string>()("empty_trash"),
  sleep_now: defineTauriCommand<undefined, void>()("sleep_now"),
  reboot_now: defineTauriCommand<undefined, void>()("reboot_now"),
  shutdown_now: defineTauriCommand<undefined, void>()("shutdown_now"),
  get_lock_screen_password_enabled: defineTauriCommand<undefined, boolean>()(
    "get_lock_screen_password_enabled",
  ),
  set_lock_screen_password_enabled: defineTauriCommand<{ enabled: boolean }, void>()(
    "set_lock_screen_password_enabled",
  ),
  get_lock_screen_password_delay: defineTauriCommand<undefined, number>()(
    "get_lock_screen_password_delay",
  ),
  set_lock_screen_password_delay: defineTauriCommand<{ seconds: number }, void>()(
    "set_lock_screen_password_delay",
  ),
  // system settings - default browser
  get_default_browser: defineTauriCommand<undefined, string>()("get_default_browser"),
  set_default_browser: defineTauriCommand<{ bundleId: string }, string>()("set_default_browser"),
  // system settings - semantic pane registry
  open_battery_settings: defineTauriCommand<undefined, void>()("open_battery_settings"),
  open_control_center_settings: defineTauriCommand<undefined, void>()(
    "open_control_center_settings",
  ),
  open_desktop_settings: defineTauriCommand<undefined, void>()("open_desktop_settings"),
  open_keyboard_settings: defineTauriCommand<undefined, void>()("open_keyboard_settings"),
  open_localization_settings: defineTauriCommand<undefined, void>()("open_localization_settings"),
  open_lock_screen_settings: defineTauriCommand<undefined, void>()("open_lock_screen_settings"),
  open_login_items_settings: defineTauriCommand<undefined, void>()("open_login_items_settings"),
  open_network_settings: defineTauriCommand<undefined, void>()("open_network_settings"),
  open_sharing_settings: defineTauriCommand<undefined, void>()("open_sharing_settings"),
  open_airdrop_settings: defineTauriCommand<undefined, void>()("open_airdrop_settings"),
  open_screenshot_settings: defineTauriCommand<undefined, void>()("open_screenshot_settings"),
  open_privacy_security_settings: defineTauriCommand<undefined, void>()(
    "open_privacy_security_settings",
  ),
  reset_tcc_permission: defineTauriCommand<{ service: string; bundleId: string }, void>()(
    "reset_tcc_permission",
  ),
  // system settings - login items
  get_login_items: defineTauriCommand<undefined, LoginItem[]>()("get_login_items"),
  remove_login_item: defineTauriCommand<{ name: string }, void>()("remove_login_item"),
  get_launch_agents: defineTauriCommand<undefined, LaunchService[]>()("get_launch_agents"),
  get_launch_daemons: defineTauriCommand<undefined, LaunchService[]>()("get_launch_daemons"),
  get_autostart_status: defineTauriCommand<undefined, boolean>()("get_autostart_status"),
  set_autostart: defineTauriCommand<{ enabled: boolean }, void>()("set_autostart"),
  // system settings - dev tools
  json_format: defineTauriCommand<{ input: string; indent: boolean }, string>()("json_format"),
  base64_encode: defineTauriCommand<{ input: string }, string>()("base64_encode"),
  base64_decode: defineTauriCommand<{ input: string }, string>()("base64_decode"),
  generate_uuid: defineTauriCommand<undefined, string>()("generate_uuid"),
  calculate_hash: defineTauriCommand<{ input: string; algorithm: string }, string>()(
    "calculate_hash",
  ),
  timestamp_convert: defineTauriCommand<{ ts: number; format: string }, string>()(
    "timestamp_convert",
  ),
  // system settings - network diagnostics
  ping_host: defineTauriCommand<{ host: string; count: number }, PingResult>()("ping_host"),
  port_check: defineTauriCommand<{ host: string; port: number }, PortCheckResult>()("port_check"),
  get_local_ip: defineTauriCommand<undefined, IpInfo>()("get_local_ip"),
  get_wifi_info: defineTauriCommand<undefined, WifiInfo>()("get_wifi_info"),
  // system settings - system toggles
  set_autohide_dock_state: defineTauriCommand<{ enabled: boolean }, void>()(
    "set_autohide_dock_state",
  ),
  set_autohide_menu_bar_state: defineTauriCommand<{ mode: MenuBarAutoHideMode }, void>()(
    "set_autohide_menu_bar_state",
  ),
  set_dock_show_recents_state: defineTauriCommand<{ enabled: boolean }, void>()(
    "set_dock_show_recents_state",
  ),
  set_hide_desktop_icons_state: defineTauriCommand<{ hide: boolean }, void>()(
    "set_hide_desktop_icons_state",
  ),
  set_low_power_mode_state: defineTauriCommand<{ mode: LowPowerMode }, void>()(
    "set_low_power_mode_state",
  ),
  set_screen_saver_state: defineTauriCommand<{ enabled: boolean }, void>()(
    "set_screen_saver_state",
  ),
  // file operations
  write_text_file: defineTauriCommand<{ path: string; content: string }, void>()("write_text_file"),
  // tray
  set_tray_labels: defineTauriCommand<
    { show: string; sleep: string; autostart: string; quit: string },
    void
  >()("set_tray_labels"),
  // app preferences
  get_close_behavior: defineTauriCommand<undefined, string>()("get_close_behavior"),
  set_close_behavior: defineTauriCommand<{ behavior: string }, void>()("set_close_behavior"),
  quit_app: defineTauriCommand<undefined, void>()("quit_app"),
  hide_main_window: defineTauriCommand<undefined, void>()("hide_main_window"),
  // clean space
  scan_storage_overview: defineTauriCommand<undefined, StorageOverview>()("scan_storage_overview"),
  scan_storage_stream: defineTauriCommand<undefined, void>()("scan_storage_stream"),
  get_category_items: defineTauriCommand<{ categoryId: string }, StorageItem[]>()(
    "get_category_items",
  ),
  execute_category_cleanup: defineTauriCommand<
    { items: CleanupItemInput[] },
    CategoryCleanupResult
  >()("execute_category_cleanup"),
  scan_custom_folder: defineTauriCommand<
    { folder: string; mtimeDays?: number; includeSubfolders?: boolean },
    FolderScanResult
  >()("scan_custom_folder"),
  open_system_storage_settings: defineTauriCommand<undefined, void>()(
    "open_system_storage_settings",
  ),
  get_cleanup_records: defineTauriCommand<undefined, CleanupRecord[]>()("get_cleanup_records"),
  add_cleanup_record: defineTauriCommand<{ record: CleanupRecord }, void>()("add_cleanup_record"),
  // photo triage
  media_download: defineTauriCommand<{ links: string[]; quality: "best" | "compact" }, string[]>()(
    "media_download",
  ),
  media_transcribe: defineTauriCommand<{ language: "zh" | "en" | "auto" }, string>()(
    "media_transcribe",
  ),
  media_cancel: defineTauriCommand<undefined, void>()("media_cancel"),
  photo_triage_scan: defineTauriCommand<{ src: string }, ScanStartResult>()("photo_triage_scan"),
  photo_triage_scan_status: defineTauriCommand<undefined, ScanStatus>()("photo_triage_scan_status"),
  photo_triage_list_recent: defineTauriCommand<undefined, RecentAlbum[]>()(
    "photo_triage_list_recent",
  ),
  photo_triage_open: defineTauriCommand<{ src: string }, TriageManifest>()("photo_triage_open"),
  photo_triage_capabilities: defineTauriCommand<undefined, PhotoTriageCapabilities>()(
    "photo_triage_capabilities",
  ),
  photo_triage_ensure_proxy: defineTauriCommand<{ id: string; kind: string }, ProxyPath>()(
    "photo_triage_ensure_proxy",
  ),
  photo_triage_original_path: defineTauriCommand<{ id: string }, string>()(
    "photo_triage_original_path",
  ),
  photo_triage_trash: defineTauriCommand<{ ids: string[] }, TrashResult>()("photo_triage_trash"),
  photo_triage_restore: defineTauriCommand<{ ids: string[] }, RestoreResult>()(
    "photo_triage_restore",
  ),
  photo_triage_move: defineTauriCommand<{ ids: string[]; target: string }, MoveResult>()(
    "photo_triage_move",
  ),
  photo_triage_reveal: defineTauriCommand<{ path: string }, void>()("photo_triage_reveal"),
  photo_triage_prune: defineTauriCommand<undefined, PruneResult>()("photo_triage_prune"),
  photo_triage_empty_dirs: defineTauriCommand<undefined, EmptyDirsResult>()(
    "photo_triage_empty_dirs",
  ),
  photo_triage_delete_empty_dirs: defineTauriCommand<{ paths: string[] }, DeleteEmptyDirsResult>()(
    "photo_triage_delete_empty_dirs",
  ),
  photo_triage_export: defineTauriCommand<
    { ids: string[]; out: string; zip: boolean },
    ExportResult
  >()("photo_triage_export"),
  // network probe (MVP P0)
  get_network_probe_capabilities: defineTauriCommand<undefined, NetworkProbeCapabilities>()(
    "get_network_probe_capabilities",
  ),
  list_probe_nodes: defineTauriCommand<undefined, ProbeNode[]>()("list_probe_nodes"),
  get_network_probe_defaults: defineTauriCommand<undefined, NetworkProbeDefaultsCatalog>()(
    "get_network_probe_defaults",
  ),
  network_probe_save_defaults_override: defineTauriCommand<
    { overrideData: DefaultsOverride },
    void
  >()("network_probe_save_defaults_override"),
  network_probe_reset_defaults: defineTauriCommand<undefined, void>()(
    "network_probe_reset_defaults",
  ),
  network_probe_list_capability_packs: defineTauriCommand<undefined, CapabilityPackInfo[]>()(
    "network_probe_list_capability_packs",
  ),
  network_probe_install_capability_pack: defineTauriCommand<
    { packId: string },
    CapabilityPackInstallResult
  >()("network_probe_install_capability_pack"),
  network_probe_uninstall_capability_pack: defineTauriCommand<{ packId: string }, void>()(
    "network_probe_uninstall_capability_pack",
  ),
  network_probe_list_speed_sources: defineTauriCommand<undefined, SpeedSource[]>()(
    "network_probe_list_speed_sources",
  ),
  network_probe_run_speed_test: defineTauriCommand<{ sourceId: string }, SpeedTestResult>()(
    "network_probe_run_speed_test",
  ),
  network_probe_run_pollution_check: defineTauriCommand<{ domain: string }, PollutionReport>()(
    "network_probe_run_pollution_check",
  ),
  network_probe_whois: defineTauriCommand<{ query: string }, WhoisInfo>()("network_probe_whois"),
  network_probe_check_dnssec: defineTauriCommand<{ domain: string }, DnsSecCheckResult>()(
    "network_probe_check_dnssec",
  ),
  network_probe_scan_ports: defineTauriCommand<
    { target: string; ports: string; fingerprint: boolean; highRiskConfirmed: boolean },
    PortScanResult
  >()("network_probe_scan_ports"),
  network_probe_probe_nat: defineTauriCommand<undefined, NatProbeResult>()(
    "network_probe_probe_nat",
  ),
  network_probe_probe_ntp: defineTauriCommand<undefined, NtpProbeResult>()(
    "network_probe_probe_ntp",
  ),
  network_probe_discover_lan: defineTauriCommand<undefined, LanDiscoveryResult>()(
    "network_probe_discover_lan",
  ),
  network_probe_browse_lan_services: defineTauriCommand<undefined, LanServicesResult>()(
    "network_probe_browse_lan_services",
  ),
  network_probe_run_pcap_diag: defineTauriCommand<
    { durationSecs?: number | null },
    PcapDiagResult
  >()("network_probe_run_pcap_diag"),
  network_probe_compare_dns_multi: defineTauriCommand<
    { domain: string; locations?: string[] | null },
    MultiNodeDnsResult
  >()("network_probe_compare_dns_multi"),
  network_probe_globalping_token_configured: defineTauriCommand<undefined, boolean>()(
    "network_probe_globalping_token_configured",
  ),
  network_probe_save_globalping_token: defineTauriCommand<{ token: string }, void>()(
    "network_probe_save_globalping_token",
  ),
  network_probe_remove_globalping_token: defineTauriCommand<undefined, void>()(
    "network_probe_remove_globalping_token",
  ),
  network_probe_run_globalping_measurement: defineTauriCommand<
    { kind: GlobalpingMeasurementKind; target: string; method?: string | null },
    GlobalpingMeasurementResult
  >()("network_probe_run_globalping_measurement"),
  network_probe_add_agent: defineTauriCommand<{ label: string; endpoint: string }, ProbeNode>()(
    "network_probe_add_agent",
  ),
  network_probe_remove_agent: defineTauriCommand<{ agentId: string }, void>()(
    "network_probe_remove_agent",
  ),
  network_probe_reject_agent_action: defineTauriCommand<{ action: string }, void>()(
    "network_probe_reject_agent_action",
  ),
  network_probe_install_capability_pack_verify_fail: defineTauriCommand<
    { packId: string },
    CapabilityPackInstallResult
  >()("network_probe_install_capability_pack_verify_fail"),
  get_local_network_summary: defineTauriCommand<undefined, LocalNetworkSummary>()(
    "get_local_network_summary",
  ),
  get_default_route: defineTauriCommand<undefined, DefaultRouteInfo>()("get_default_route"),
  tcp_connect: defineTauriCommand<
    { host: string; port: number; timeoutMs?: number | null },
    TcpConnectResult
  >()("tcp_connect"),
  network_probe_ping_host: defineTauriCommand<
    { target: string; count?: number | null; intervalMs?: number | null },
    PingProbeResult
  >()("network_probe_ping_host"),
  network_probe_dns_lookup: defineTauriCommand<
    { domain: string; rrType?: string | null; resolver?: string | null },
    DnsLookupResult
  >()("network_probe_dns_lookup"),
  network_probe_probe_target: defineTauriCommand<{ input: string }, ProbeTargetResult>()(
    "network_probe_probe_target",
  ),
  network_probe_sites_probe: defineTauriCommand<{ packId: string }, SitesProbeResult>()(
    "network_probe_sites_probe",
  ),
  network_probe_sites_probe_custom: defineTauriCommand<{ targets: string[] }, SitesProbeResult>()(
    "network_probe_sites_probe_custom",
  ),
  network_probe_run_health_scan: defineTauriCommand<undefined, HealthScanResult>()(
    "network_probe_run_health_scan",
  ),
  network_probe_cancel_scan: defineTauriCommand<{ sessionId: string }, void>()(
    "network_probe_cancel_scan",
  ),
  network_probe_list_network_services: defineTauriCommand<undefined, string[]>()(
    "network_probe_list_network_services",
  ),
  network_probe_flush_dns: defineTauriCommand<undefined, FixResult>()("network_probe_flush_dns"),
  network_probe_switch_dns: defineTauriCommand<{ service: string; servers: string[] }, FixResult>()(
    "network_probe_switch_dns",
  ),
  network_probe_renew_dhcp: defineTauriCommand<{ service: string }, FixResult>()(
    "network_probe_renew_dhcp",
  ),
  network_probe_reset_network_stack: defineTauriCommand<{ service: string }, FixResult>()(
    "network_probe_reset_network_stack",
  ),
  network_probe_detect_captive_portal: defineTauriCommand<undefined, CaptivePortalResult>()(
    "network_probe_detect_captive_portal",
  ),
  network_probe_get_public_ip_info: defineTauriCommand<undefined, PublicIpInfo>()(
    "network_probe_get_public_ip_info",
  ),
  network_probe_get_proxy_vpn_status: defineTauriCommand<undefined, ProxyVpnStatus>()(
    "network_probe_get_proxy_vpn_status",
  ),
  network_probe_run_traceroute: defineTauriCommand<
    { target: string; maxTtl?: number | null; rounds?: number | null },
    TracerouteResult
  >()("network_probe_run_traceroute"),
  network_probe_check_ipv6_stack: defineTauriCommand<undefined, Ipv6StackResult>()(
    "network_probe_check_ipv6_stack",
  ),
  network_probe_probe_path_mtu: defineTauriCommand<{ target: string }, PathMtuResult>()(
    "network_probe_probe_path_mtu",
  ),
  check_hosts_overrides: defineTauriCommand<undefined, HostsOverride[]>()("check_hosts_overrides"),
  get_firewall_status: defineTauriCommand<undefined, FirewallStatus>()("get_firewall_status"),
  open_system_network_settings: defineTauriCommand<undefined, void>()(
    "open_system_network_settings",
  ),
  // extension host (P2: 插件中心 + photo-triage 能力面)
  ext_poc_open: defineTauriCommand<undefined, string>()("ext_poc_open"),
  ext_poc_report: defineTauriCommand<{ payload: unknown }, void>()("ext_poc_report"),
  ext_list_installed: defineTauriCommand<undefined, ExtensionSummary[]>()("ext_list_installed"),
  ext_open: defineTauriCommand<{ extensionId: string; locale?: string }, string>()("ext_open"),
  ext_open_embedded: defineTauriCommand<
    { extensionId: string; locale?: string; bounds: EmbeddedBounds },
    string
  >()("ext_open_embedded"),
  ext_embed_set_bounds: defineTauriCommand<{ extensionId: string; bounds: EmbeddedBounds }, void>()(
    "ext_embed_set_bounds",
  ),
  ext_embed_hide_all: defineTauriCommand<undefined, void>()("ext_embed_hide_all"),
  ext_embed_close: defineTauriCommand<{ extensionId: string }, void>()("ext_embed_close"),
  ext_set_enabled: defineTauriCommand<{ extensionId: string; enabled: boolean }, boolean>()(
    "ext_set_enabled",
  ),
  ext_uninstall: defineTauriCommand<{ extensionId: string }, void>()("ext_uninstall"),
  // P3.1：插件私有数据目录（仅 ext- 窗口可调用，路径由窗口 label 推导）
  ext_data_dir: defineTauriCommand<undefined, string>()("ext_data_dir"),
  // P5：能力面自助发现（返回 EXTENSION_ALLOWED_COMMANDS 快照，spec §9.4）
  ext_capabilities: defineTauriCommand<undefined, HostCapability>()("ext_capabilities"),
  // 受控插件本地 Sidecar 服务托管
  ext_service_start: defineTauriCommand<{ port?: number }, ExtensionServiceStatus>()(
    "ext_service_start",
  ),
  ext_service_stop: defineTauriCommand<undefined, ExtensionServiceStatus>()("ext_service_stop"),
  ext_service_status: defineTauriCommand<undefined, ExtensionServiceStatus>()("ext_service_status"),
  ext_services_list_all: defineTauriCommand<undefined, SidecarResourceSnapshot[]>()(
    "ext_services_list_all",
  ),
  ext_service_stop_host: defineTauriCommand<{ extensionId: string }, void>()(
    "ext_service_stop_host",
  ),
  ext_pipe_send: defineTauriCommand<
    { targetExtensionId: string; action: string; payload: unknown },
    void
  >()("ext_pipe_send"),
  ext_pipe_consume: defineTauriCommand<undefined, ExtensionPipeMessage | null>()(
    "ext_pipe_consume",
  ),
  // 私有插件市场源与本地 PIN 锁（宿主窗口专用）
  ext_private_vault_status: defineTauriCommand<undefined, PrivateVaultStatus>()(
    "ext_private_vault_status",
  ),
  ext_private_vault_unlock: defineTauriCommand<{ pin: string }, PrivateVaultStatus>()(
    "ext_private_vault_unlock",
  ),
  ext_private_vault_lock: defineTauriCommand<undefined, PrivateVaultStatus>()(
    "ext_private_vault_lock",
  ),
  ext_private_vault_probe_source: defineTauriCommand<{ location: string }, SourceProbe>()(
    "ext_private_vault_probe_source",
  ),
  ext_private_vault_removal_preview: defineTauriCommand<{ location: string }, SourceRemoval>()(
    "ext_private_vault_removal_preview",
  ),
  ext_private_vault_remove_source: defineTauriCommand<
    { reviewed: SourceRemoval; clearCredential?: boolean },
    PrivateVaultStatus
  >()("ext_private_vault_remove_source"),
  ext_private_vault_configure: defineTauriCommand<
    {
      registryUrl?: string
      sourceReview?: string
      registrySource?: PrivateVaultStatus["registrySource"]
      token?: string
      clearTokenFlag?: boolean
      updateToken?: string
      clearUpdateToken?: boolean
    },
    PrivateVaultStatus
  >()("ext_private_vault_configure"),
  ext_private_vault_change_pin: defineTauriCommand<
    { currentPin: string; newPin: string },
    PrivateVaultStatus
  >()("ext_private_vault_change_pin"),
  // P4 market（宿主窗口专用，未进 ext 网关白名单）
  ext_runtime: defineTauriCommand<{ action: RuntimeAction; ids: string[] }, RuntimeReport>()(
    "ext_runtime",
  ),
  ext_runtime_install: defineTauriCommand<
    { id: string },
    { ok: boolean; id: string; version: string }
  >()("ext_runtime_install"),
  ext_market_list: defineTauriCommand<undefined, MarketListing>()("ext_market_list"),
  ext_market_prepare: defineTauriCommand<
    { extensionId: string; version: string },
    MarketInstallPreview
  >()("ext_market_prepare"),
  ext_market_cancel: defineTauriCommand<{ reviewId: string }, void>()("ext_market_cancel"),
  ext_market_commit: defineTauriCommand<
    {
      extensionId: string
      version: string
      requirementsAccepted: boolean
      reviewId: string
      claimAccepted: boolean
    },
    void
  >()("ext_market_commit"),
  ext_market_mark_seen: defineTauriCommand<{ pluginIds: string[] }, void>()("ext_market_mark_seen"),
  ext_verify_installed: defineTauriCommand<{ extensionId: string }, ExtensionVerifyReport>()(
    "ext_verify_installed",
  ),
  ext_v2_device_status: defineTauriCommand<undefined, DeviceIdentityDto>()("ext_v2_device_status"),
  ext_v2_fetch_catalog: defineTauriCommand<
    { baseUrl: string; rootPubkeyB64: string },
    EncryptedCatalogViewDto
  >()("ext_v2_fetch_catalog"),
  ext_v2_install_plugin: defineTauriCommand<
    { baseUrl: string; rootPubkeyB64: string; pluginId: string; version: string },
    OperationResult
  >()("ext_v2_install_plugin"),
  ext_data_accounting: defineTauriCommand<{ pluginId: string }, PluginDataAccounting>()(
    "ext_data_accounting",
  ),
  ext_tasks_list: defineTauriCommand<undefined, BackgroundTask[]>()("ext_tasks_list"),
  ext_tasks_submit: defineTauriCommand<
    { owner: string; idempotencyKey: string; lane: TaskLane },
    BackgroundTask
  >()("ext_tasks_submit"),
  ext_tasks_cancel: defineTauriCommand<{ taskId: string }, boolean>()("ext_tasks_cancel"),
  ext_workflows_preview: defineTauriCommand<{ workflowId: string }, WorkflowPreviewDto>()(
    "ext_workflows_preview",
  ),
  ext_diagnostics: defineTauriCommand<undefined, ExtensionDiagnostics>()("ext_diagnostics"),
  native_app_market_list: defineTauriCommand<undefined, NativeAppMarketItem[]>()(
    "native_app_market_list",
  ),
  native_app_check_versions: defineTauriCommand<undefined, NativeAppMarketItem[]>()(
    "native_app_check_versions",
  ),
  native_app_install: defineTauriCommand<{ appId: string }, OperationResult>()(
    "native_app_install",
  ),
  native_app_uninstall: defineTauriCommand<{ appId: string }, OperationResult>()(
    "native_app_uninstall",
  ),
  native_app_open: defineTauriCommand<{ appId: string }, OperationResult>()("native_app_open"),
  // browser extension export / MCP one-click install（能力出口：bench-host）
  // 返回 null = 用户在原生目录选择器里点了取消（不是错误，调用方不得报失败）。
  browser_ext_export: defineTauriCommand<undefined, BrowserExtensionExport | null>()(
    "browser_ext_export",
  ),
  browser_ext_status: defineTauriCommand<undefined, BrowserExtensionStatus>()("browser_ext_status"),
  browser_ext_open_extensions_page: defineTauriCommand<{ browserId: string }, void>()(
    "browser_ext_open_extensions_page",
  ),
  mcp_targets_status: defineTauriCommand<undefined, McpTargetStatus[]>()("mcp_targets_status"),
  mcp_install_clients: defineTauriCommand<{ clientIds: string[] }, McpInstallResult[]>()(
    "mcp_install_clients",
  ),
} as const

export type TauriCommandName = keyof typeof TAURI_COMMAND_CONTRACTS

type CommandArgs<Spec> = Spec extends TauriCommandSpec<string, infer Args, unknown> ? Args : never

type CommandResult<Spec> =
  Spec extends TauriCommandSpec<string, unknown, infer Result> ? Result : never

export type TauriCommandContracts = {
  [Name in TauriCommandName]: {
    args: CommandArgs<(typeof TAURI_COMMAND_CONTRACTS)[Name]>
    result: CommandResult<(typeof TAURI_COMMAND_CONTRACTS)[Name]>
  }
}

type ContractNameMismatches = {
  [Name in TauriCommandName]: (typeof TAURI_COMMAND_CONTRACTS)[Name]["name"] extends Name
    ? Name extends (typeof TAURI_COMMAND_CONTRACTS)[Name]["name"]
      ? never
      : Name
    : Name
}[TauriCommandName]

const _tauriCommandContractNamesMatchKeys: ContractNameMismatches extends never ? true : never =
  true
void _tauriCommandContractNamesMatchKeys

function commandName<Name extends TauriCommandName>(name: Name): Name {
  return TAURI_COMMAND_CONTRACTS[name].name as Name
}

export const TAURI_COMMANDS = {
  updater: {
    checkForAppUpdate: commandName("check_for_app_update"),
    downloadAndInstallAppUpdate: commandName("download_and_install_app_update"),
    cancelAppUpdateDownload: commandName("cancel_app_update_download"),
    restartAfterUpdate: commandName("restart_after_update"),
    getCurrentAppVersion: commandName("get_current_app_version"),
  },
  bootstrap: {
    markMainReady: commandName("mark_main_ready"),
    isMainReady: commandName("is_main_ready"),
    listStartupIssues: commandName("list_startup_issues"),
    wasLaunchedAtLogin: commandName("was_launched_at_login"),
  },
  appManager: {
    scanInstalledApps: commandName("scan_installed_apps"),
    cancelAppInventoryScan: commandName("cancel_app_inventory_scan"),
    getCachedAppInventory: commandName("get_cached_app_inventory"),
    getAppIconBase64: commandName("get_app_icon_base64"),
    launchApp: commandName("launch_app"),
    revealAppInFinder: commandName("reveal_app_in_finder"),
    authorizeMacApp: commandName("authorize_mac_app"),
    checkManagedAppUpdates: commandName("check_managed_app_updates"),
    upgradeApp: commandName("upgrade_app"),
    uninstallApp: commandName("uninstall_app"),
    batchUpgradeApps: commandName("batch_upgrade_apps"),
    batchUninstallApps: commandName("batch_uninstall_apps"),
    installApp: commandName("install_app"),
    cancelBatchOperation: commandName("cancel_batch_operation"),
    checkAllAppUpdates: commandName("check_all_app_updates"),
    openInMacAppStore: commandName("open_in_mac_app_store"),
    openMacAppStoreUpdates: commandName("open_in_mac_app_store_updates"),
    installAppUpdate: commandName("install_app_update"),
    cancelAppUpdate: commandName("cancel_app_update"),
  },
  devCleaner: {
    scanDevProjects: commandName("scan_dev_projects"),
    cleanupProjects: commandName("cleanup_projects"),
    stopScan: commandName("stop_scan"),
    getCustomCleanupCommands: commandName("get_custom_cleanup_commands"),
    executeCustomCleanup: commandName("execute_custom_cleanup"),
    stopCustomCleanup: commandName("stop_custom_cleanup"),
  },
  envDetector: {
    detectEnvTools: commandName("detect_env_tools"),
  },
  portManager: {
    getSystemInfo: commandName("get_system_info"),
    queryPortProcesses: commandName("query_port_processes"),
    killProcesses: commandName("kill_processes"),
  },
  networkProbe: {
    getCapabilities: commandName("get_network_probe_capabilities"),
    listProbeNodes: commandName("list_probe_nodes"),
    getDefaults: commandName("get_network_probe_defaults"),
    saveDefaultsOverride: commandName("network_probe_save_defaults_override"),
    resetDefaults: commandName("network_probe_reset_defaults"),
    listCapabilityPacks: commandName("network_probe_list_capability_packs"),
    installCapabilityPack: commandName("network_probe_install_capability_pack"),
    installCapabilityPackVerifyFail: commandName(
      "network_probe_install_capability_pack_verify_fail",
    ),
    uninstallCapabilityPack: commandName("network_probe_uninstall_capability_pack"),
    listSpeedSources: commandName("network_probe_list_speed_sources"),
    runSpeedTest: commandName("network_probe_run_speed_test"),
    runPollutionCheck: commandName("network_probe_run_pollution_check"),
    whois: commandName("network_probe_whois"),
    checkDnssec: commandName("network_probe_check_dnssec"),
    scanPorts: commandName("network_probe_scan_ports"),
    probeNat: commandName("network_probe_probe_nat"),
    probeNtp: commandName("network_probe_probe_ntp"),
    discoverLan: commandName("network_probe_discover_lan"),
    browseLanServices: commandName("network_probe_browse_lan_services"),
    runPcapDiag: commandName("network_probe_run_pcap_diag"),
    compareDnsMulti: commandName("network_probe_compare_dns_multi"),
    globalpingTokenConfigured: commandName("network_probe_globalping_token_configured"),
    saveGlobalpingToken: commandName("network_probe_save_globalping_token"),
    removeGlobalpingToken: commandName("network_probe_remove_globalping_token"),
    runGlobalpingMeasurement: commandName("network_probe_run_globalping_measurement"),
    addAgent: commandName("network_probe_add_agent"),
    removeAgent: commandName("network_probe_remove_agent"),
    rejectAgentAction: commandName("network_probe_reject_agent_action"),
    getLocalNetworkSummary: commandName("get_local_network_summary"),
    getDefaultRoute: commandName("get_default_route"),
    tcpConnect: commandName("tcp_connect"),
    pingHost: commandName("network_probe_ping_host"),
    dnsLookup: commandName("network_probe_dns_lookup"),
    probeTarget: commandName("network_probe_probe_target"),
    sitesProbe: commandName("network_probe_sites_probe"),
    sitesProbeCustom: commandName("network_probe_sites_probe_custom"),
    runHealthScan: commandName("network_probe_run_health_scan"),
    cancelScan: commandName("network_probe_cancel_scan"),
    listNetworkServices: commandName("network_probe_list_network_services"),
    flushDns: commandName("network_probe_flush_dns"),
    switchDns: commandName("network_probe_switch_dns"),
    renewDhcp: commandName("network_probe_renew_dhcp"),
    resetNetworkStack: commandName("network_probe_reset_network_stack"),
    detectCaptivePortal: commandName("network_probe_detect_captive_portal"),
    getPublicIpInfo: commandName("network_probe_get_public_ip_info"),
    getProxyVpnStatus: commandName("network_probe_get_proxy_vpn_status"),
    runTraceroute: commandName("network_probe_run_traceroute"),
    checkIpv6Stack: commandName("network_probe_check_ipv6_stack"),
    probePathMtu: commandName("network_probe_probe_path_mtu"),
    checkHostsOverrides: commandName("check_hosts_overrides"),
    getFirewallStatus: commandName("get_firewall_status"),
    openSystemNetworkSettings: commandName("open_system_network_settings"),
  },
  commandCenter: {
    listCommandCards: commandName("list_command_cards"),
    saveCommandCards: commandName("save_command_cards"),
    upsertCommandCard: commandName("upsert_command_card"),
    deleteCommandCard: commandName("delete_command_card"),
    runCommandCard: commandName("run_command_card"),
    cancelCommandCard: commandName("cancel_command_card"),
    exportCommandCards: commandName("export_command_cards"),
    importCommandCards: commandName("import_command_cards"),
  },
  commandMarket: {
    listMarketCommands: commandName("command_market_list"),
    installMarketCommand: commandName("command_market_install"),
  },
  windowTheme: {
    setWindowTheme: commandName("set_window_theme"),
  },
  accountManager: {
    getCapabilities: commandName("get_account_manager_capabilities"),
    retryInit: commandName("retry_account_manager_init"),
    unlock: commandName("unlock_account_manager"),
    listStations: commandName("list_stations"),
    createStation: commandName("create_station"),
    updateStation: commandName("update_station"),
    deleteStation: commandName("delete_station"),
    listAllAccounts: commandName("list_all_accounts"),
    createAccount: commandName("create_account"),
    updateAccount: commandName("update_account"),
    deleteAccount: commandName("delete_account"),
    revealPassword: commandName("reveal_password"),
    setPassword: commandName("set_password"),
    copyPasswordToClipboard: commandName("copy_password_to_clipboard"),
    exportAccountSnapshot: commandName("export_account_snapshot"),
    openLoginWindow: commandName("open_login_window"),
    refreshAccount: commandName("refresh_account"),
    refreshStation: commandName("refresh_station"),
    refreshAll: commandName("refresh_all"),
    getLoginRulesOverview: commandName("get_login_rules_overview"),
    updateLoginRules: commandName("update_login_rules"),
    exportRelayData: commandName("export_relay_data"),
    importRelayData: commandName("import_relay_data"),
    reorderStations: commandName("reorder_stations"),
    reorderAccounts: commandName("reorder_accounts"),
    detectStationAuthProfile: commandName("detect_station_auth_profile"),
    setProbeStrategy: commandName("set_probe_strategy"),
    resetProbeStrategy: commandName("reset_probe_strategy"),
    createEphemeralAccount: commandName("create_ephemeral_account"),
    setSessionTtl: commandName("set_session_ttl"),
    setStationNetworkProxy: commandName("set_station_network_proxy"),
    setAccountProxyEnabled: commandName("set_account_proxy_enabled"),
    setAccountRefreshSchedule: commandName("set_account_refresh_schedule"),
    listAccountLogs: commandName("list_account_logs"),
    matchStationsByUrl: commandName("match_stations_by_url"),
    captureLoginFingerprint: commandName("capture_login_fingerprint"),
    confirmLoginFingerprint: commandName("confirm_login_fingerprint"),
    getLoginFingerprintDetail: commandName("get_login_fingerprint_detail"),
    proxyLogin: commandName("proxy_login"),
    handleBrowserOpen: commandName("handle_browser_open"),
    getAuthProxyInboxStatus: commandName("get_auth_proxy_inbox_status"),
    drainAuthProxyRequest: commandName("drain_auth_proxy_request"),
    proxyLoginNewAccount: commandName("proxy_login_new_account"),
    listExternalApps: commandName("list_external_apps"),
    removeExternalApp: commandName("remove_external_app"),
    listExternalAppBindings: commandName("list_external_app_bindings"),
    browserSessionBrowsers: commandName("browser_session_browsers"),
    browserSessionOpen: commandName("browser_session_open"),
    browserSessionSyncDaily: commandName("browser_session_sync_daily"),
    browserSessionInjectStatus: commandName("browser_session_inject_status"),
    browserSessionStatus: commandName("browser_session_status"),
    browserSessionClose: commandName("browser_session_close"),
    browserSessionCapture: commandName("browser_session_capture"),
    browserSessionChromeStoreStatus: commandName("browser_session_chrome_store_status"),
    browserSessionImportFromChrome: commandName("browser_session_import_from_chrome"),
    browserSessionProbe: commandName("browser_session_probe"),
    browserSessionClearProfile: commandName("browser_session_clear_profile"),
    browserSessionOpenStation: commandName("browser_session_open_station"),
    browserSessionStatusStation: commandName("browser_session_status_station"),
    browserSessionCloseStation: commandName("browser_session_close_station"),
    browserSessionPreviewStation: commandName("browser_session_preview_station"),
    browserSessionCaptureStation: commandName("browser_session_capture_station"),
  },
  tokenCalculator: {
    listPricingStandards: commandName("list_pricing_standards"),
    createPricingStandard: commandName("create_pricing_standard"),
    updatePricingStandard: commandName("update_pricing_standard"),
    deletePricingStandard: commandName("delete_pricing_standard"),
  },
  douyinContentAssets: {
    getCapabilities: commandName("douyin_assets_get_capabilities"),
    listItems: commandName("douyin_assets_list_items"),
    importFiles: commandName("douyin_assets_import_files"),
    deleteItems: commandName("douyin_assets_delete_items"),
  },
  terminology: {
    listTerminologyData: commandName("list_terminology_data"),
    createIndustry: commandName("create_industry"),
    updateIndustry: commandName("update_industry"),
    deleteIndustry: commandName("delete_industry"),
    createCategory: commandName("create_category"),
    updateCategory: commandName("update_category"),
    deleteCategory: commandName("delete_category"),
    createSubcategory: commandName("create_subcategory"),
    updateSubcategory: commandName("update_subcategory"),
    deleteSubcategory: commandName("delete_subcategory"),
    createTerm: commandName("create_term"),
    updateTerm: commandName("update_term"),
    deleteTerm: commandName("delete_term"),
    setTermPinned: commandName("set_term_pinned"),
  },
  systemSettings: {
    toggleSleepInhibitor: commandName("toggle_sleep_inhibitor"),
    getSleepInhibitorState: commandName("get_sleep_inhibitor_state"),
    setFinderShowHiddenFiles: commandName("set_finder_show_hidden_files"),
    setFinderShowPathbar: commandName("set_finder_show_pathbar"),
    setFinderShowStatusbar: commandName("set_finder_show_statusbar"),
    setFinderShowLibraryDir: commandName("set_finder_show_library_dir"),
    setFinderShowFileExtensions: commandName("set_finder_show_file_extensions"),
    setFinderNoDsStore: commandName("set_finder_no_ds_store"),
    getDockOrientation: commandName("get_dock_orientation"),
    setDockOrientation: commandName("set_dock_orientation"),
    getMinimizeScaleEnabled: commandName("get_minimize_scale_enabled"),
    setMinimizeScaleEnabled: commandName("set_minimize_scale_enabled"),
    getKeyboardFnKeyState: commandName("get_keyboard_fn_key_state"),
    setKeyboardFnKeyState: commandName("set_keyboard_fn_key_state"),
    getAutoCorrectState: commandName("get_auto_correct_state"),
    setAutoCorrectState: commandName("set_auto_correct_state"),
    getSmartQuotesState: commandName("get_smart_quotes_state"),
    setSmartQuotesState: commandName("set_smart_quotes_state"),
    getSmartDashesState: commandName("get_smart_dashes_state"),
    setSmartDashesState: commandName("set_smart_dashes_state"),
    getAutoCapitalizeState: commandName("get_auto_capitalize_state"),
    setAutoCapitalizeState: commandName("set_auto_capitalize_state"),
    getDisplayBatteryPercent: commandName("get_display_battery_percent"),
    setDisplayBatteryPercent: commandName("set_display_battery_percent"),
    setNetworkFirewallState: commandName("set_network_firewall_state"),
    setNetworkSshState: commandName("set_network_ssh_state"),
    setNetworkScreenSharingState: commandName("set_network_screen_sharing_state"),
    setNetworkAirdropDisabled: commandName("set_network_airdrop_disabled"),
    setScreenshotFormat: commandName("set_screenshot_format"),
    setScreenshotDisableShadow: commandName("set_screenshot_disable_shadow"),
    setScreenshotShowThumbnail: commandName("set_screenshot_show_thumbnail"),
    setScreenshotSaveLocation: commandName("set_screenshot_save_location"),
    getSystemSettingsSnapshot: commandName("get_system_settings_snapshot"),
    lockScreen: commandName("lock_screen"),
    emptyTrash: commandName("empty_trash"),
    sleepNow: commandName("sleep_now"),
    rebootNow: commandName("reboot_now"),
    shutdownNow: commandName("shutdown_now"),
    getLockScreenPasswordEnabled: commandName("get_lock_screen_password_enabled"),
    setLockScreenPasswordEnabled: commandName("set_lock_screen_password_enabled"),
    getLockScreenPasswordDelay: commandName("get_lock_screen_password_delay"),
    setLockScreenPasswordDelay: commandName("set_lock_screen_password_delay"),
    getDefaultBrowser: commandName("get_default_browser"),
    setDefaultBrowser: commandName("set_default_browser"),
    openBatterySettings: commandName("open_battery_settings"),
    openControlCenterSettings: commandName("open_control_center_settings"),
    openDesktopSettings: commandName("open_desktop_settings"),
    openKeyboardSettings: commandName("open_keyboard_settings"),
    openLocalizationSettings: commandName("open_localization_settings"),
    openLockScreenSettings: commandName("open_lock_screen_settings"),
    openLoginItemsSettings: commandName("open_login_items_settings"),
    openNetworkSettings: commandName("open_network_settings"),
    openSharingSettings: commandName("open_sharing_settings"),
    openAirdropSettings: commandName("open_airdrop_settings"),
    openScreenshotSettings: commandName("open_screenshot_settings"),
    openPrivacySecuritySettings: commandName("open_privacy_security_settings"),
    resetTccPermission: commandName("reset_tcc_permission"),
    getLoginItems: commandName("get_login_items"),
    removeLoginItem: commandName("remove_login_item"),
    getLaunchAgents: commandName("get_launch_agents"),
    getLaunchDaemons: commandName("get_launch_daemons"),
    getAutostartStatus: commandName("get_autostart_status"),
    setAutostart: commandName("set_autostart"),
    jsonFormat: commandName("json_format"),
    base64Encode: commandName("base64_encode"),
    base64Decode: commandName("base64_decode"),
    generateUuid: commandName("generate_uuid"),
    calculateHash: commandName("calculate_hash"),
    timestampConvert: commandName("timestamp_convert"),
    pingHost: commandName("ping_host"),
    portCheck: commandName("port_check"),
    getLocalIp: commandName("get_local_ip"),
    getWifiInfo: commandName("get_wifi_info"),
    setAutohideDockState: commandName("set_autohide_dock_state"),
    setAutohideMenuBarState: commandName("set_autohide_menu_bar_state"),
    setDockShowRecentsState: commandName("set_dock_show_recents_state"),
    setHideDesktopIconsState: commandName("set_hide_desktop_icons_state"),
    setLowPowerModeState: commandName("set_low_power_mode_state"),
    setScreenSaverState: commandName("set_screen_saver_state"),
  },
  fileOps: {
    writeTextFile: commandName("write_text_file"),
  },
  tray: {
    setTrayLabels: commandName("set_tray_labels"),
  },
  appPreferences: {
    getCloseBehavior: commandName("get_close_behavior"),
    setCloseBehavior: commandName("set_close_behavior"),
    quitApp: commandName("quit_app"),
    hideMainWindow: commandName("hide_main_window"),
  },
  cleanSpace: {
    scanStorageOverview: commandName("scan_storage_overview"),
    scanStorageStream: commandName("scan_storage_stream"),
    getCategoryItems: commandName("get_category_items"),
    executeCategoryCleanup: commandName("execute_category_cleanup"),
    scanCustomFolder: commandName("scan_custom_folder"),
    openSystemStorageSettings: commandName("open_system_storage_settings"),
    getCleanupRecords: commandName("get_cleanup_records"),
    addCleanupRecord: commandName("add_cleanup_record"),
  },
  media: {
    download: commandName("media_download"),
    transcribe: commandName("media_transcribe"),
    cancel: commandName("media_cancel"),
  },
  photoTriage: {
    scan: commandName("photo_triage_scan"),
    scanStatus: commandName("photo_triage_scan_status"),
    listRecent: commandName("photo_triage_list_recent"),
    open: commandName("photo_triage_open"),
    capabilities: commandName("photo_triage_capabilities"),
    ensureProxy: commandName("photo_triage_ensure_proxy"),
    originalPath: commandName("photo_triage_original_path"),
    trash: commandName("photo_triage_trash"),
    restore: commandName("photo_triage_restore"),
    move: commandName("photo_triage_move"),
    reveal: commandName("photo_triage_reveal"),
    prune: commandName("photo_triage_prune"),
    emptyDirs: commandName("photo_triage_empty_dirs"),
    deleteEmptyDirs: commandName("photo_triage_delete_empty_dirs"),
    export: commandName("photo_triage_export"),
  },
  // extension host (P2: 插件中心 + photo-triage 能力面)
  extensionHost: {
    openPoc: commandName("ext_poc_open"),
    reportPoc: commandName("ext_poc_report"),
    listInstalled: commandName("ext_list_installed"),
    open: commandName("ext_open"),
    openEmbedded: commandName("ext_open_embedded"),
    embedSetBounds: commandName("ext_embed_set_bounds"),
    embedHideAll: commandName("ext_embed_hide_all"),
    embedClose: commandName("ext_embed_close"),
    setEnabled: commandName("ext_set_enabled"),
    uninstall: commandName("ext_uninstall"),
    dataDir: commandName("ext_data_dir"),
    capabilities: commandName("ext_capabilities"),
    serviceStart: commandName("ext_service_start"),
    serviceStop: commandName("ext_service_stop"),
    serviceStatus: commandName("ext_service_status"),
    servicesListAll: commandName("ext_services_list_all"),
    serviceStopHost: commandName("ext_service_stop_host"),
    pipeSend: commandName("ext_pipe_send"),
    pipeConsume: commandName("ext_pipe_consume"),
    privateVaultStatus: commandName("ext_private_vault_status"),
    privateVaultUnlock: commandName("ext_private_vault_unlock"),
    privateVaultLock: commandName("ext_private_vault_lock"),
    privateVaultProbeSource: commandName("ext_private_vault_probe_source"),
    privateVaultRemovalPreview: commandName("ext_private_vault_removal_preview"),
    privateVaultRemoveSource: commandName("ext_private_vault_remove_source"),
    privateVaultConfigure: commandName("ext_private_vault_configure"),
    privateVaultChangePin: commandName("ext_private_vault_change_pin"),
    runtime: commandName("ext_runtime"),
    runtimeInstall: commandName("ext_runtime_install"),
    marketList: commandName("ext_market_list"),
    marketPrepare: commandName("ext_market_prepare"),
    marketCancel: commandName("ext_market_cancel"),
    marketCommit: commandName("ext_market_commit"),
    marketMarkSeen: commandName("ext_market_mark_seen"),
    verifyInstalled: commandName("ext_verify_installed"),
    v2DeviceStatus: commandName("ext_v2_device_status"),
    v2FetchCatalog: commandName("ext_v2_fetch_catalog"),
    v2InstallPlugin: commandName("ext_v2_install_plugin"),
    dataAccounting: commandName("ext_data_accounting"),
    tasksList: commandName("ext_tasks_list"),
    tasksSubmit: commandName("ext_tasks_submit"),
    tasksCancel: commandName("ext_tasks_cancel"),
    workflowsPreview: commandName("ext_workflows_preview"),
    diagnostics: commandName("ext_diagnostics"),
  },
  nativeApps: {
    marketList: commandName("native_app_market_list"),
    checkVersions: commandName("native_app_check_versions"),
    install: commandName("native_app_install"),
    uninstall: commandName("native_app_uninstall"),
    open: commandName("native_app_open"),
  },
  browserExt: {
    export: commandName("browser_ext_export"),
    status: commandName("browser_ext_status"),
    openExtensionsPage: commandName("browser_ext_open_extensions_page"),
    mcpTargetsStatus: commandName("mcp_targets_status"),
    mcpInstallClients: commandName("mcp_install_clients"),
  },
} as const

type FlattenCommandGroups<T> = {
  [Group in keyof T]: T[Group] extends Record<string, infer Name> ? Name : never
}[keyof T]

type TauriGroupedCommandName = FlattenCommandGroups<typeof TAURI_COMMANDS>
type MissingGroupedCommands = Exclude<TauriCommandName, TauriGroupedCommandName>
type ExtraGroupedCommands = Exclude<TauriGroupedCommandName, TauriCommandName>

const _tauriCommandGroupsCoverContracts: [MissingGroupedCommands, ExtraGroupedCommands] extends [
  never,
  never,
]
  ? true
  : never = true
void _tauriCommandGroupsCoverContracts

type TauriCommandArgKeys = {
  [Name in TauriCommandName]: TauriCommandContracts[Name]["args"] extends undefined
    ? readonly []
    : readonly Extract<keyof TauriCommandContracts[Name]["args"], string>[]
}

export const TAURI_COMMAND_ARG_KEYS = {
  check_for_app_update: [],
  download_and_install_app_update: [],
  cancel_app_update_download: [],
  restart_after_update: [],
  get_current_app_version: [],
  mark_main_ready: [],
  is_main_ready: [],
  list_startup_issues: [],
  was_launched_at_login: [],
  scan_installed_apps: [],
  cancel_app_inventory_scan: [],
  get_cached_app_inventory: [],
  get_app_icon_base64: ["appId"],
  launch_app: ["appId"],
  reveal_app_in_finder: ["appId"],
  authorize_mac_app: ["appId"],
  check_managed_app_updates: ["appIds"],
  upgrade_app: ["appId"],
  uninstall_app: ["appId"],
  batch_upgrade_apps: ["appIds"],
  batch_uninstall_apps: ["appIds"],
  install_app: ["appId", "installSource"],
  cancel_batch_operation: [],
  check_all_app_updates: ["forceRefresh"],
  open_in_mac_app_store: ["adamId"],
  open_in_mac_app_store_updates: [],
  install_app_update: ["request"],
  cancel_app_update: ["appId"],
  scan_dev_projects: ["rootPath"],
  cleanup_projects: ["projects"],
  stop_scan: [],
  get_custom_cleanup_commands: [],
  execute_custom_cleanup: ["commandIds"],
  stop_custom_cleanup: [],
  detect_env_tools: [],
  get_system_info: [],
  query_port_processes: ["ports"],
  kill_processes: ["targets"],
  list_command_cards: [],
  command_market_list: [],
  command_market_install: ["commandId"],
  save_command_cards: ["cards"],
  upsert_command_card: ["card"],
  delete_command_card: ["id"],
  run_command_card: ["kind", "command"],
  cancel_command_card: [],
  export_command_cards: ["path", "cards"],
  import_command_cards: ["path"],
  set_window_theme: ["theme", "appearance"],
  get_account_manager_capabilities: [],
  retry_account_manager_init: [],
  unlock_account_manager: [],
  list_stations: [],
  create_station: ["remark", "website", "loginDetection"],
  update_station: ["id", "remark", "website", "loginDetection", "sessionTtlHours"],
  delete_station: ["id"],
  list_all_accounts: [],
  create_account: [
    "stationId",
    "username",
    "password",
    "notes",
    "phone",
    "tgAccount",
    "linkedAccount",
    "inviteLink",
    "loginMethods",
  ],
  update_account: [
    "id",
    "username",
    "notes",
    "phone",
    "tgAccount",
    "linkedAccount",
    "inviteLink",
    "loginMethods",
  ],
  delete_account: ["id"],
  reveal_password: ["accountId"],
  set_password: ["accountId", "password"],
  copy_password_to_clipboard: ["accountId"],
  export_account_snapshot: ["accountId"],
  open_login_window: ["accountId", "returnUrl", "url"],
  refresh_account: ["accountId"],
  refresh_station: ["stationId"],
  refresh_all: [],
  get_login_rules_overview: ["website"],
  update_login_rules: ["scope", "website"],
  export_relay_data: ["path", "mode"],
  import_relay_data: ["path"],
  reorder_stations: ["orderedIds"],
  reorder_accounts: ["stationId", "orderedIds"],
  detect_station_auth_profile: ["stationId", "accountId"],
  set_probe_strategy: ["stationId", "strategy"],
  reset_probe_strategy: ["stationId"],
  create_ephemeral_account: ["website", "username", "stationId"],
  set_session_ttl: ["stationId", "ttlHours"],
  set_station_network_proxy: ["stationId", "config", "passwordAction"],
  set_account_proxy_enabled: ["accountId", "enabled"],
  set_account_refresh_schedule: ["accountId", "schedule"],
  list_account_logs: ["accountId"],
  match_stations_by_url: ["url"],
  capture_login_fingerprint: ["stationId", "accountId"],
  confirm_login_fingerprint: ["stationId", "accountId"],
  get_login_fingerprint_detail: ["stationId"],
  proxy_login: ["accountId", "ticketId"],
  handle_browser_open: ["url"],
  get_auth_proxy_inbox_status: [],
  drain_auth_proxy_request: [],
  proxy_login_new_account: ["ticketId", "username"],
  list_external_apps: ["stationId", "accountId"],
  remove_external_app: ["appId"],
  list_external_app_bindings: ["accountId"],
  browser_session_browsers: [],
  browser_session_open: ["accountId", "browserId", "injectSession", "resetProfile"],
  browser_session_sync_daily: ["accountId", "browserId"],
  browser_session_inject_status: ["taskId"],
  browser_session_status: ["accountId"],
  browser_session_close: ["accountId"],
  browser_session_capture: ["accountId", "force"],
  browser_session_chrome_store_status: [],
  browser_session_import_from_chrome: ["accountId", "force"],
  browser_session_probe: ["accountId"],
  browser_session_clear_profile: ["accountId"],
  browser_session_open_station: ["stationId", "browserId", "resetProfile"],
  browser_session_status_station: ["stationId"],
  browser_session_close_station: ["stationId"],
  browser_session_preview_station: ["stationId"],
  browser_session_capture_station: [
    "stationId",
    "targetAccountId",
    "newUsername",
    "newPassword",
    "force",
  ],
  list_pricing_standards: [],
  create_pricing_standard: ["name", "models"],
  update_pricing_standard: ["id", "name", "models"],
  delete_pricing_standard: ["id"],
  douyin_assets_get_capabilities: [],
  douyin_assets_list_items: ["offset", "limit", "listType", "search"],
  douyin_assets_import_files: [],
  douyin_assets_delete_items: ["itemIds", "assetIds"],
  list_terminology_data: [],
  create_industry: ["label"],
  update_industry: ["id", "label"],
  delete_industry: ["id"],
  create_category: ["industryId", "label"],
  update_category: ["industryId", "categoryId", "label"],
  delete_category: ["industryId", "categoryId"],
  create_subcategory: ["industryId", "categoryId", "label"],
  update_subcategory: ["industryId", "categoryId", "subcategoryId", "label"],
  delete_subcategory: ["industryId", "categoryId", "subcategoryId"],
  create_term: ["industryId", "categoryId", "subcategoryId", "title", "description", "websites"],
  update_term: ["term"],
  delete_term: ["id"],
  set_term_pinned: ["id", "value"],
  // sleep inhibitor
  toggle_sleep_inhibitor: ["config", "enabled"],
  get_sleep_inhibitor_state: [],
  // system settings - finder
  set_finder_show_hidden_files: ["show"],
  set_finder_show_pathbar: ["show"],
  set_finder_show_statusbar: ["show"],
  set_finder_show_library_dir: ["show"],
  set_finder_show_file_extensions: ["show"],
  set_finder_no_ds_store: ["noDs"],
  // system settings - dock
  get_dock_orientation: [],
  set_dock_orientation: ["pos"],
  get_minimize_scale_enabled: [],
  set_minimize_scale_enabled: ["enabled"],
  // system settings - keyboard
  get_keyboard_fn_key_state: [],
  set_keyboard_fn_key_state: ["useFn"],
  get_auto_correct_state: [],
  set_auto_correct_state: ["enabled"],
  get_smart_quotes_state: [],
  set_smart_quotes_state: ["enabled"],
  get_smart_dashes_state: [],
  set_smart_dashes_state: ["enabled"],
  get_auto_capitalize_state: [],
  set_auto_capitalize_state: ["enabled"],
  // system settings - display
  get_display_battery_percent: [],
  set_display_battery_percent: ["show"],
  // system settings - network
  set_network_firewall_state: ["enable"],
  set_network_ssh_state: ["enable"],
  set_network_screen_sharing_state: ["enable"],
  set_network_airdrop_disabled: ["disable"],
  // system settings - screenshot
  set_screenshot_format: ["format"],
  set_screenshot_disable_shadow: ["disable"],
  set_screenshot_show_thumbnail: ["show"],
  set_screenshot_save_location: ["path"],
  get_system_settings_snapshot: [],
  // system settings - quick actions
  lock_screen: [],
  empty_trash: [],
  sleep_now: [],
  reboot_now: [],
  shutdown_now: [],
  get_lock_screen_password_enabled: [],
  set_lock_screen_password_enabled: ["enabled"],
  get_lock_screen_password_delay: [],
  set_lock_screen_password_delay: ["seconds"],
  // system settings - default browser
  get_default_browser: [],
  set_default_browser: ["bundleId"],
  // system settings - semantic pane registry
  open_battery_settings: [],
  open_control_center_settings: [],
  open_desktop_settings: [],
  open_keyboard_settings: [],
  open_localization_settings: [],
  open_lock_screen_settings: [],
  open_login_items_settings: [],
  open_network_settings: [],
  open_sharing_settings: [],
  open_airdrop_settings: [],
  open_screenshot_settings: [],
  open_privacy_security_settings: [],
  reset_tcc_permission: ["service", "bundleId"],
  // system settings - login items
  get_login_items: [],
  remove_login_item: ["name"],
  get_launch_agents: [],
  get_launch_daemons: [],
  get_autostart_status: [],
  set_autostart: ["enabled"],
  // system settings - dev tools
  json_format: ["input", "indent"],
  base64_encode: ["input"],
  base64_decode: ["input"],
  generate_uuid: [],
  calculate_hash: ["input", "algorithm"],
  timestamp_convert: ["ts", "format"],
  // system settings - network diagnostics
  ping_host: ["host", "count"],
  port_check: ["host", "port"],
  get_local_ip: [],
  get_wifi_info: [],
  // system settings - system toggles
  set_autohide_dock_state: ["enabled"],
  set_autohide_menu_bar_state: ["mode"],
  set_dock_show_recents_state: ["enabled"],
  set_hide_desktop_icons_state: ["hide"],
  set_low_power_mode_state: ["mode"],
  set_screen_saver_state: ["enabled"],
  // file operations
  write_text_file: ["path", "content"],
  // tray
  set_tray_labels: ["show", "sleep", "autostart", "quit"],
  // app preferences
  get_close_behavior: [],
  set_close_behavior: ["behavior"],
  quit_app: [],
  hide_main_window: [],
  // clean space
  scan_storage_overview: [],
  scan_storage_stream: [],
  get_category_items: ["categoryId"],
  execute_category_cleanup: ["items"],
  scan_custom_folder: ["folder", "mtimeDays", "includeSubfolders"],
  open_system_storage_settings: [],
  get_cleanup_records: [],
  add_cleanup_record: ["record"],
  // photo triage
  media_download: ["links", "quality"],
  media_transcribe: ["language"],
  media_cancel: [],
  photo_triage_scan: ["src"],
  photo_triage_scan_status: [],
  photo_triage_list_recent: [],
  photo_triage_open: ["src"],
  photo_triage_capabilities: [],
  photo_triage_ensure_proxy: ["id", "kind"],
  photo_triage_original_path: ["id"],
  photo_triage_trash: ["ids"],
  photo_triage_restore: ["ids"],
  photo_triage_move: ["ids", "target"],
  photo_triage_reveal: ["path"],
  photo_triage_prune: [],
  photo_triage_empty_dirs: [],
  photo_triage_delete_empty_dirs: ["paths"],
  photo_triage_export: ["ids", "out", "zip"],
  // network probe (MVP P0)
  get_network_probe_capabilities: [],
  list_probe_nodes: [],
  get_network_probe_defaults: [],
  network_probe_save_defaults_override: ["overrideData"],
  network_probe_reset_defaults: [],
  network_probe_list_capability_packs: [],
  network_probe_install_capability_pack: ["packId"],
  network_probe_install_capability_pack_verify_fail: ["packId"],
  network_probe_uninstall_capability_pack: ["packId"],
  network_probe_list_speed_sources: [],
  network_probe_run_speed_test: ["sourceId"],
  network_probe_run_pollution_check: ["domain"],
  network_probe_whois: ["query"],
  network_probe_check_dnssec: ["domain"],
  network_probe_scan_ports: ["target", "ports", "fingerprint", "highRiskConfirmed"],
  network_probe_probe_nat: [],
  network_probe_probe_ntp: [],
  network_probe_discover_lan: [],
  network_probe_browse_lan_services: [],
  network_probe_run_pcap_diag: ["durationSecs"],
  network_probe_compare_dns_multi: ["domain", "locations"],
  network_probe_globalping_token_configured: [],
  network_probe_save_globalping_token: ["token"],
  network_probe_remove_globalping_token: [],
  network_probe_run_globalping_measurement: ["kind", "target", "method"],
  network_probe_add_agent: ["label", "endpoint"],
  network_probe_remove_agent: ["agentId"],
  network_probe_reject_agent_action: ["action"],
  get_local_network_summary: [],
  get_default_route: [],
  tcp_connect: ["host", "port", "timeoutMs"],
  network_probe_ping_host: ["target", "count", "intervalMs"],
  network_probe_dns_lookup: ["domain", "rrType", "resolver"],
  network_probe_probe_target: ["input"],
  network_probe_sites_probe: ["packId"],
  network_probe_sites_probe_custom: ["targets"],
  network_probe_run_health_scan: [],
  network_probe_cancel_scan: ["sessionId"],
  network_probe_list_network_services: [],
  network_probe_flush_dns: [],
  network_probe_switch_dns: ["service", "servers"],
  network_probe_renew_dhcp: ["service"],
  network_probe_reset_network_stack: ["service"],
  network_probe_detect_captive_portal: [],
  network_probe_get_public_ip_info: [],
  network_probe_get_proxy_vpn_status: [],
  network_probe_run_traceroute: ["target", "maxTtl", "rounds"],
  network_probe_check_ipv6_stack: [],
  network_probe_probe_path_mtu: ["target"],
  check_hosts_overrides: [],
  get_firewall_status: [],
  open_system_network_settings: [],
  // extension host (P2: 插件中心 + photo-triage 能力面)
  ext_poc_open: [],
  ext_poc_report: ["payload"],
  ext_list_installed: [],
  ext_open: ["extensionId", "locale"],
  ext_open_embedded: ["extensionId", "locale", "bounds"],
  ext_embed_set_bounds: ["extensionId", "bounds"],
  ext_embed_hide_all: [],
  ext_embed_close: ["extensionId"],
  ext_set_enabled: ["extensionId", "enabled"],
  ext_uninstall: ["extensionId"],
  ext_data_dir: [],
  ext_capabilities: [],
  ext_service_start: ["port"],
  ext_service_stop: [],
  ext_service_status: [],
  ext_services_list_all: [],
  ext_service_stop_host: ["extensionId"],
  ext_pipe_send: ["targetExtensionId", "action", "payload"],
  ext_pipe_consume: [],
  ext_private_vault_status: [],
  ext_private_vault_unlock: ["pin"],
  ext_private_vault_lock: [],
  ext_private_vault_probe_source: ["location"],
  ext_private_vault_removal_preview: ["location"],
  ext_private_vault_remove_source: ["reviewed", "clearCredential"],
  ext_private_vault_configure: [
    "registryUrl",
    "registrySource",
    "sourceReview",
    "token",
    "clearTokenFlag",
    "updateToken",
    "clearUpdateToken",
  ],
  ext_private_vault_change_pin: ["currentPin", "newPin"],
  ext_runtime: ["action", "ids"],
  ext_runtime_install: ["id"],
  ext_market_list: [],
  ext_market_prepare: ["extensionId", "version"],
  ext_market_cancel: ["reviewId"],
  ext_market_commit: [
    "extensionId",
    "version",
    "requirementsAccepted",
    "reviewId",
    "claimAccepted",
  ],
  ext_market_mark_seen: ["pluginIds"],
  ext_verify_installed: ["extensionId"],
  ext_v2_device_status: [],
  ext_v2_fetch_catalog: ["baseUrl", "rootPubkeyB64"],
  ext_v2_install_plugin: ["baseUrl", "rootPubkeyB64", "pluginId", "version"],
  ext_data_accounting: ["pluginId"],
  ext_tasks_list: [],
  ext_tasks_submit: ["owner", "idempotencyKey", "lane"],
  ext_tasks_cancel: ["taskId"],
  ext_workflows_preview: ["workflowId"],
  ext_diagnostics: [],
  native_app_market_list: [],
  native_app_check_versions: [],
  native_app_install: ["appId"],
  native_app_uninstall: ["appId"],
  native_app_open: ["appId"],
  browser_ext_export: [],
  browser_ext_status: [],
  browser_ext_open_extensions_page: ["browserId"],
  mcp_targets_status: [],
  mcp_install_clients: ["clientIds"],
} as const satisfies TauriCommandArgKeys

export const WINDOW_BOOTSTRAP_EVENTS = {
  mainReady: "app-bootstrap-main-ready",
} as const

export const TAURI_EVENTS = {
  updater: {
    download: "app-updater-download",
  },
  envDetector: {
    scanDone: "env-scan-done",
  },
  menu: {
    event: "menu-event",
  },
  appUpdateInstall: {
    progress: "app-update-install:progress",
    finished: "app-update-install:finished",
  },
  customCleanup: {
    progress: "custom-cleanup:progress",
    completed: "custom-cleanup:completed",
  },
  cleanSpace: {
    scanStart: "clean-space:scan-start",
    scanCategory: "clean-space:scan-category",
    scanComplete: "clean-space:scan-complete",
  },
  photoTriage: {
    scanProgress: "photo-triage:scan-progress",
    scanDone: "photo-triage:scan-done",
  },
  appPreferences: {
    showCloseBehaviorDialog: "show-close-behavior-dialog",
  },
  accountManager: {
    authProxyPending: "account-manager:auth-proxy-pending",
    storeChanged: "account-manager:store-changed",
  },
  networkProbe: {
    healthItem: "network-probe:health-item",
    tracerouteHop: "network-probe:traceroute-hop",
    scanSession: "network-probe:scan-session",
    siteSample: "network-probe:site-sample",
    pingSample: "network-probe:ping-sample",
    packProgress: "network-probe:pack-progress",
    speedSample: "network-probe:speed-sample",
    portSample: "network-probe:port-sample",
  },
} as const

export type TauriEventName =
  | (typeof TAURI_EVENTS)[keyof typeof TAURI_EVENTS][keyof (typeof TAURI_EVENTS)[keyof typeof TAURI_EVENTS]]
  | string

// keep payload map in sync below

/** 扩展桥写入后由后端下发的存储变更负载（`account-manager:store-changed`）。 */
export interface StoreChangedEventPayload {
  /** 被写入数据的站点/账号 id：前端重载后可把选中项跳过去。 */
  stationId: string
  accountId: string
  stationRemark: string
  cookieCount: number
  createdStation: boolean
  createdAccount: boolean
  saved: boolean
}

export interface TauriEventContracts {
  "app-updater-download": AppUpdateDownloadEvent
  "env-scan-done": EnvScanDonePayload
  "menu-event": string
  "app-update-install:progress": InstallProgressEvent
  "app-update-install:finished": InstallFinishedEvent
  "custom-cleanup:progress": CustomCleanupProgress
  "custom-cleanup:completed": CustomCleanupFinalResult
  "clean-space:scan-start": ScanStartPayload
  "clean-space:scan-category": StorageCategory
  "clean-space:scan-complete": void
  "photo-triage:scan-progress": ScanStatus
  "photo-triage:scan-done": ScanStatus
  "show-close-behavior-dialog": void
  "account-manager:auth-proxy-pending": AuthProxyInboxStatus
  "account-manager:store-changed": StoreChangedEventPayload
  "network-probe:health-item": HealthCheckItem
  "network-probe:traceroute-hop": TracerouteHop
  "network-probe:scan-session": ScanSessionEvent
}

# Bench 决策日志

本文件只记录仍影响当前实现的方向性取舍；“做什么”以 [DIRECTION.md](../roadmap/DIRECTION.md) 为准，当前风险以 [audit-report.md](./audit-report.md) 为准。已推翻和已完成历史由 Git 保留。

## D-046 · 插件目录与宿主分开更新

- Bench 内置插件中心，负责读取目录、版本兼容、安装确认和运行。插件在各自仓库发版，发布方同步所选市场的 `registry.json` 及所需运行时声明。符合现有接口的插件可在解锁或刷新时发现。插件中心自身的代码仍随宿主升级。
- 每次只启用一个目录。默认源沿用环境配置或 `plugin-market/main`，私有源指向 `plugin-market-private/main`，自定义源保留用户填写的 HTTPS 基址。两个预设都可能需要仓库权限。切换不会删除已安装插件，更新和吊销检查只针对当前目录，不跨源合并。新增同名插件前需核对来源。
- 新增宿主命令、权限或不兼容的运行时协议需要先更新 Bench。桌面自身更新凭据与插件仓库凭据保持分离。

## D-045 · 已安装软件的后台提醒由宿主负责

- 宿主运行期间复用共享清单和更新检查命令，插件关闭后仍能检查。设置与 Bench 自身更新开关独立，版本提醒按应用标识去重。
- 仅插件接受用户的安装操作。下载缺少校验材料时提供启动入口。App Store 只接受匹配 bundle 标识的桌面条目，查询失败不代表已是最新。
- macOS 本机只读复核可在 src-tauri 运行 `cargo test --lib live_application_updates -- --ignored --nocapture`。此命令联网检查 /Applications，会打印应用名和版本，勿在公共 CI 运行。

## D-044 · 显式检查原生应用版本，区分更新元数据与下载内容

- 2026-12-13 采纳。跨端接入打开时只读本地应用，手动检查时才下载私有 CI 包。两款应用共用一次归档校验，复用安装路径的来源和签名约束。比较 CFBundleShortVersionString，未知版本保持未知。版本提示不授权覆盖或卸载。
- Bench 自身更新保留现有 minisign 验签链。收起对话框允许继续，取消后重新下载。双语说明由发布者提供，客户端本地选取。若未来支持断点续传，先补齐缓存失效与整包签名验证的测试。
- 两项取舍分别见 [跨端接入](../modules/integrations/README.md) 和 [更新器规格](../reference/product-specs/updater.md)。

## D-040 · 新增「直读本机 Chrome 落盘登录态」作为 I3 兜底入向（修正一条基于错误事实的红线）

- **日期**：2026-09-19
- **状态**：采纳（**推翻 [browser-session-extension-plan.md](./browser-session-extension-plan.md) §6「显式不做：直读浏览器 Cookies SQLite」的技术前提**；扩展通道仍是 I3 主路径，本通道只做兜底）
- **背景**：该红线写的理由是「macOS Keychain Safe Storage + Chrome 130+ app-bound encryption」挡住直读。实测两处都不成立：
  1. App-Bound Encryption 是 Google 2024-07 公告里明确**只面向 Windows** 的（Chrome 127 起，密文前缀 `v20`）；macOS 至今仍是老的 Keychain 方案。
  2. 本机 Chrome 152.0.7977.84 / macOS：`Default/Cookies` 3678 条 `encrypted_value` 前缀**全部 `v10`**，明文列 0 行使用；密钥 = 钥匙串 `Chrome Safe Storage` → PBKDF2-HMAC-SHA1(salt `saltysalt`, 1003 轮, 16B) → AES-128-CBC，IV 为 16 个 `0x20`；解出并去填充后**前 32 字节恰为 `SHA256(host_key)`**（抽样 40/40 命中，剥后 40/40 可打印 ASCII）。
  3. Chrome **正在运行时**以 `mode=ro` 打开原库即可读（该库 `journal_mode` 非 WAL），**不需要退出 Chrome**，也不需要 Full Disk Access；唯一门槛是一次钥匙串授权弹窗。
  4. 外部先例：ZCode 的「导入 Chrome 登录状态」正是这条路（本机日志可见一次 3653→3617 的成功导入），零扩展、零 nativeMessaging。
     因此「唯一可行路径是扩展」不成立。
- **决议**：
  1. 新增第三条入向通道 `browser_session/chrome_store.rs` + 命令 `browser_session_import_from_chrome(accountId, force)`，来源标记 `SessionOrigin::ChromeStore`。**只读**（`SQLITE_OPEN_READ_ONLY`），不改、不复制用户浏览器数据。
  2. **只做兜底，不做替代**：cookie 库只有 cookie，拿不到 localStorage / sessionStorage / IndexedDB，对令牌存在本地存储的站点（trae 的 `Cloud-IDE-Token`、7242 端口 IDB-only 实测案例）仍然必须走扩展。扩展可用时一律优先扩展，UI 上本通道标注「不装扩展」的兜底定位。
  3. **粒度按当前站点**（用户选定）：只取该账号所属站点可注册域下的 cookie，不做全量搬运。ZCode 那种一次性全量（上限 1000 origins）会在 Bench 里批量造出站点与账号，与「账号管理」的产品定位冲突。
  4. 过滤口径**复用** `session::hosts_share_registrable_domain`，不新增第四份可注册域近似；调用前必须去掉 Chrome 域级 cookie 的**前导点**（`.trae.cn` 直接比对会判异，把整站 passport 会话丢光 —— 与 2026-09-10 wry 精确匹配漏域级 cookie 是同一类事故）。
  5. **剥摘要写成「算一遍比对、相等才剥」**，不无条件砍前 32 字节：Chrome 改格式时要得到显式的「解不出」，而不是每个值被静默截短后入库。非 UTF-8 / 非 `v10` / 长度不对齐一律丢弃并计数（fail-closed，与分区 cookie 的处置口径一致）。
  6. 落库完全复用 `finalize_capture`（新鲜度仲裁 + 互斥 + 加密 + 探针复验），`force = false` 时同样可能 `conflict` 且不覆盖；UI 不提供 force 入口（覆盖是危险操作）。
  7. 平台与浏览器范围：v1 **仅 macOS、仅 Chrome 系且仅 `Chrome Safe Storage` 这一把钥匙**。Edge/Brave 用各自钥匙串条目，未实现即报不可用，不猜。非 macOS 走 `unsupported("CHROME_IMPORT_PLATFORM_UNSUPPORTED")`。
  8. 钥匙串读取只发生在用户显式点「导入」时，不在启动路径（architecture.md §2 第 12 条）。
- **影响**：新增依赖 `rusqlite`(bundled) / `pbkdf2` / `aes` / `cbc`，全部挂在 `[target.'cfg(target_os = "macos")'.dependencies]`；`keyring`（已有）经 `Entry::get_secret` 取钥匙串，不 shell out `security`。契约新增两条命令（`browser_session_chrome_store_status` / `browser_session_import_from_chrome`）。互通弹窗新增兜底区块，仅在探测到可用 profile 时显示。
- **被漏掉的第四条路（记录，暂不采用）**：Chrome 144+（2025-12）在 `chrome://inspect/#remote-debugging` 提供官方开关，客户端可经 `--autoConnect` 直连**日常浏览器的已登录会话**（含 cookie），每次连接弹一次 Allow —— 它连「写回日常浏览器」都能覆盖，比扩展干净。暂不采用的原因是要求用户去翻一个 `chrome://` 开关，比装扩展更隐蔽、更难解释。
- **理由**：这条红线的唯一依据是技术不可行，而它可行。留下一个基于错误事实的「不做」，等于把产品能力永久锁死在一个错误结论上。
- **相关**：[D-029](#d-029--日常浏览器方向改用扩展--本地桥i3i5-提前为必须实现) · [D-039](#d-039--扩展采集作用域--可注册域泛到同站全部子域删除站点特例硬编码) · [browser-session-extension-plan.md §6/§8](./browser-session-extension-plan.md)

## D-039 · 扩展采集作用域 = 可注册域泛到同站全部子域（删除站点特例硬编码）

- **日期**：2026-09-19
- **状态**：采纳（supersede [D-033](#d-033--扩展通道升级cookie--web-storage--indexeddb全量注入版本号双端自证) 及此前实现里「Trae 的 `api.trae.cn` 作为明确的辅助认证域采集」这一条站点特例）
- **背景**：「同步登录态」在 trae 上好使、在别的站点上静默缺一半。根因是登录凭证常常**不在页面 host 上**：`www.x.com` 的页面把带凭据的请求发往 `api.x.com`，服务端下发的是 `api.x.com` 的 host-only cookie。`chrome.cookies.getAll({url: 页面origin})` 按定义拿不到它（host-only 不跨 host 发送），域级查询 `{domain: www.x.com}` 也拿不到（`api.x.com` 不是它的子域）。先前为此写了 `auxiliaryCookieHosts()` 硬编码 `api.trae.cn`（`background.js`）与 `permissionOrigins()` 里的同一份（`popup.js`）——等于把「一个站点的实测事实」固化成通用代码，其余站点对不上号就是漏采。
- **决议**：
  1. 作用域以**可注册域**为界：授权 `scheme://host/*` + `scheme://base/*` + `scheme://*.base/*`，查询追加 `{domain: base}`（Chromium 语义为「等于该域或其子域」，一次覆盖 api/accounts/auth/sso 等全部兄弟子域）。
  2. **授权与查询必须出自同一个函数**（`background.js` 的 `siteScope()`，popup 经 `bench:site:scope` 取回）。两边各算一套时，未授权的那批 cookie 会被 `chrome.cookies` 静默过滤（不报错、只是少几条）——这正是最难查的一类失败。
  3. **可注册域无法安全确定时退化为精确 host**：`x.co.uk` / `x.com.cn` 这类三段形态与 `www.x.com` 在纯标签计数下不可区分，泛域会向用户申请 `*.co.uk` 这种越界授权。判定为可疑即不泛（fail-closed 于授权面），代价只是这些站点不增益。
  4. 删除两处 `api.trae.cn` 硬编码。`cookieWriteUrl()` 的「host-only 按原 host 写回」保留（那是注入侧的另一件事，仍然必要）。
- **影响**：扩展 0.9.0 → **0.10.0**；用户需重新导出并在浏览器里重载扩展。已保存过的账号不必重采：`{domain: base}` 是原查询的超集。
- **理由**：漏采是静默的，而授权提示是显式的——宁可让用户在同站内多批一次泛域，也不要在通用代码里养一份「哪个站点的哪个子域特殊」的清单。
- **相关**：[workbuddy-trae-session-research](./workbuddy-trae-session-research.md)（域/host-only 关系实测） · [browser-session-extension-plan](./browser-session-extension-plan.md) §8 · [D-029](#d-029--日常浏览器方向改用扩展--本地桥i3i5-提前为必须实现)

## D-038 · 出向同步必须回报真实终态（注入任务回执 + CDP 等存储恢复落库）

- **日期**：2026-09-19
- **状态**：采纳（补全 [D-032](#d-032--同步到日常浏览器--自动注入--无条件全量同步不做登录判定闸门) 的自动注入闭环；解除 [browser-session-interop-plan](./browser-session-interop-plan.md) 里「CDP 出向不等 IndexedDB」这一已知时序边界）
- **背景**：两条出向链路都存在「对用户报成功，实际什么都没发生」。
  1. **日常浏览器（I5）**：`sync_to_daily_browser` 只做「备好会话 + 登记任务 + 打开站点」就返回 `outcome: "ready"` 并附 cookie 条数，前端据此弹「会话已就绪（N 条 Cookie）」。真实写入发生在扩展的 `tabs.onUpdated` 回调里，Bench 侧既叫不动扩展也没有回执通道——扩展没装、站点没授权、导出失败、注入到一半 Service Worker 被回收，用户读到的都是同一句成功。更糟的是扩展 `maybeAutoInject` 把 `injectSession` 的 `return`（导出失败）当成没出错，照样 `completed.push` → 任务被标记完成。
  2. **隔离实例（I1）**：`RESTORE_SCRIPT` 里 Web Storage 同步落、**IndexedDB 异步落**，而 CDP 路径注册完脚本 `navigate` 后立刻 `remove_init_script`，从不等待（`wait_for_restore` 签名要求 `&WebviewWindow`，CDP 结构上调不到）。页面自己的脚本抢在 IDB 落库前读到空库并据此判定未登录 —— 实测：登录凭证只在 IndexedDB 的本地 7242 端口 Cloud-IDE 类站点必然「报注入成功、打开还是未登录」。扩展链路是靠写完 IDB 后 `chrome.tabs.reload` 绕过的，CDP 链路缺这一步。
- **决议**：
  1. **注入任务升级为可回报的状态机**：`queued → claimed → injected | failed`，扩展经新增路由 `POST /v1/tasks/report` 显式回报**计数与枚举**（cookiesWritten/Failed、storageKeysWritten、idbRestored/Failed、reason），任务表仍只存内存、永不含凭据。命令改回 `outcome: "queued"` + `taskId`，新增 `browser_session_inject_status` 供前端按 taskId 轮询到终态才报成功。
  2. **桥侧记录最后一次已授权请求时刻作为扩展在线判据**，用于区分「扩展压根没联系 Bench」（该提示装/启用扩展）与「联系了但这单没走完」（该提示回浏览器看页面与授权）。两者的用户动作完全不同，不能共用一句。
  3. `claimed` 停留超过 90 秒视为 Service Worker 中途被回收，**重新变为可领取**（MV3 worker 几十秒即被终止，注入中途死掉是常态）；终态任务一律不再下发，避免页面每次加载都重复注入覆盖用户手挑的账号。
  4. **CDP 出向补上「等终态 + 二次导航」**：等待器从 `&WebviewWindow` 抽成运行时无关的 `wait_for_restore_terminal(evaluate, timeout)`，WebView 侧退化为薄封装（4 个既有调用点语义不变），CDP 侧用 `Runtime.evaluate` 复用同一个槽位常量。等待/重载失败**不让整条打开链路报错**（浏览器已开、cookie 已注入），而是经新字段 `storageRestoreStatus`（`complete|skipped|failed:<code>|timeout|null`）带给 UI 单独告警。
  5. UI 侧禁令：**「命令返回的那一刻还没发生的事，不许写成完成」**。原先 `browserDailyStorageSkipped` 在写成功时也提示「存储被跳过」（把对的说成错的），`staleSession` 因缺 i18n 映射被降级成「未登录」（把过期说成没登录），一并修正。
- **影响**：`browser_bridge.rs`（任务状态机 + `/v1/tasks/report`）、`browser_session/mod.rs`（`queued` + taskId + CDP 等待与重载）、`browser_storage.rs`（运行时无关等待器）、扩展 0.10.0（回报 + 不再误报完成）、`contracts.ts`/`commands.rs`/types/DTO 契约与 i18n 双语言。旧扩展（只会上报 origin）经 `/v1/tasks/complete` 兼容路径仍可结单。
- **理由**：这两个症状（假成功、真丢数据）都源于同一处结构性缺失——**没有终态可回报**，所以只能猜。补回执通道而不是补文案。
- **相关**：[D-030](#d-030--出向注入前自动补采-bench-内置登录态出向目标显式二选一) · [D-031](#d-031--扩展通道升级cookie--web-storage注入indexeddb-仍排除) · [D-033](#d-033--扩展通道升级cookie--web-storage--indexeddb全量注入版本号双端自证) · [浏览器互通三角流转（交互图）](../diagrams/account-manager-triangle.html)

## D-043 · 插件中心收窄为「只管 Bench 插件」，跨端接入独立成模块

- **日期**：2026-11-03
- **状态**：采纳（调整 D-042 中「原生应用在插件中心市场」的入口位置；CI 下载与校验方案不变）
- **背景**：插件中心同时承载插件、原生应用（关联私有仓库 bench-native-apps）、浏览器扩展导出与 MCP 写入，定位模糊；原生应用与浏览器扩展都不是 extension bundle，不走 registry、不沙箱。
- **决策**：
  1. 插件中心只保留：已安装 / 插件市场 / 诊断；已安装列表直接显示可更新版本并提供更新。
  2. 新增 `integrations`（跨端接入）模块，承载浏览器扩展、MCP 客户端、自用原生应用。后端命令与 IPC 契约不变，仅前端归属与 i18n 键（`integrations.*`）调整。
  3. 命令中心的命令市场从弹窗改为页内「命令市场」标签，展示每条命令的版本，支持安装 / 更新 / 卸载；本地命令库不可读时不再让市场目录整体失败。
  4. 所有模块页顶部统一使用 `PageHeader`（标题 + 副标题 | 页内导航 | 操作），主体用 `PageBody` 作为唯一滚动容器。
- **理由**：一个入口只回答一个问题。插件有 registry、版本、签名、ACL；原生应用有私有仓库与 CI Artifact；浏览器扩展与 MCP 是本机配置写入，三者生命周期完全不同。
- **影响**：侧栏新增「跨端接入」；`extensionCenter.bridge*` / `extensionCenter.nativeApps.*` 文案迁到 `integrations.*`；`commandCenter.market` 弹窗专用文案移除。
- **相关**：[D-042](#d-042--私有-swift-工具箱作为插件中心原生应用类型管理) · [integrations](../modules/integrations/README.md) · [ux-standards](../how-to/ux-standards.md)

## D-042 · 私有 Swift 工具箱作为插件中心原生应用类型管理

- **日期**：2026-10-29
- **状态**：采纳（推翻 D-041 的 App Manager 入口设计）
- **背景**：用户明确要求「本地工具箱」和「ABB 开发工具箱」在插件中心市场直接显示为两张卡片，可安装和卸载；App Manager 继续管理其他软件。
- **决策**：
  1. 市场类型新增「原生应用」；这两款 Swift `.app` 由宿主固定目录提供，不伪装成 extension bundle，也不依赖插件 registry。
  2. 原生应用命令仅允许主宿主窗口调用，不加入 extension ACL；App Manager 不提供这两款应用的推荐安装入口，也不枚举 Bench 管理的原生应用目录。
  3. 应用安装到 `~/Applications/Bench Apps/`，由插件中心卡片负责打开和卸载；卸载校验固定 Bundle ID 后将 `.app` 移入废纸篓，不删除应用数据。
  4. 继续使用私有 GitHub Actions Artifact、当前 main 成功 CI 与 digest / Bundle ID / ad-hoc 签名校验。个人本机使用不要求 Apple Developer Program 年费或公证；GitHub CLI 仍需登录并拥有私有仓库和 Actions 读取权限。
  5. Bench 主程序安装到内置磁盘；本机从 T7 工作区构建并验证后安装，应用数据仍保留在本机用户目录。
- **理由**：两款 App 的生命周期与普通软件 inventory、第三方 extension bundle 都不同。把它们做成宿主控制的原生应用市场卡片，既保留 Swift 原生实现，也提供清晰的独立安装与卸载边界。
- **影响**：插件中心市场增加原生应用类型筛选和独立状态；新增宿主专用 IPC 契约；App Manager 摘除专属推荐入口与 extension ACL 权限。
- **相关**：[extension-center product spec](../reference/product-specs/extension-center.md) · [extension-center roadmap](../modules/extension-center/roadmap.md) · [D-041](#d-041--私有-swift-工具箱通过-app-manager-安装)

## D-041 · 私有 Swift 工具箱通过 App Manager 安装

- **日期**：2026-10-29
- **状态**：撤销（由 D-042 推翻入口设计；CI 下载与校验方案继续有效）
- **背景**：用户希望将现有「本地工具箱」和「ABB 开发工具箱」纳入 Bench 插件中心，同时保留 Swift / SwiftUI 原生实现。
- **决策**：
  1. 两款程序继续作为 macOS 原生 `.app`，源码集中在 GitHub 私有仓库 `indredK/bench-native-apps`；不改写为 JavaScript / Rust，也不做独立“脚本中心”。
  2. 插件中心复用现有 App Manager 作为原生应用目录与安装入口。CI 构建两款预编译 `.app`，Bench Rust 宿主从 GitHub Actions Artifact 下载、校验与安装；用户本机不要求 Xcode / XcodeGen。
  3. 安装命令只接受固定 `nativeToolId`；后端固定 GitHub 私有仓库、Artifact 名、Bundle ID 和 `arm64` 架构，仅支持 Apple Silicon。只有当私有仓库 `main` 当前提交与成功的 macOS `verify.yml` push 或 workflow_dispatch run 的 SHA 完全一致，且 Artifact 的来源 run、分支、SHA、状态和 GitHub SHA-256 digest 均匹配时，才安装包内 `.app`。不得接收 renderer 提交的 URL / 路径或移除 quarantine。
  4. GitHub Actions 用 ad-hoc 签名生成 CI 包，Artifacts 保留 90 天；用户需要 GitHub CLI 登录并有私有仓库及 Actions 读取权限。过期后可在 `main` 上手动运行 `verify.yml` 更新产物。个人本机安装不要求 Apple Developer Program 年费，访问令牌不传给插件前端或 IPC。
  5. 本机编译产物不作为外部分发 Release。Bench 不调用 `spctl`、不自动清除 quarantine，也不自动批准 Gatekeeper；若系统仍拦截，由用户自行检查并在系统设置中决定是否打开。跨设备或公开分发仍需 Developer ID + notarization，或符合 Apple 条件的组织费用豁免。
- **理由**：Swift 工具需要访问 macOS 原生 API、辅助功能与本地环境；保留原生代码可继续复用现有投入。下载 CI 预编译包比要求每位安装者配置 Xcode 更直接，同时绕开个人开发者年费，并由宿主固定来源、CI 提交、GitHub Artifact digest 与应用身份。
- **影响**：个人本机安装依赖 GitHub CLI 登录、私有仓库 / Actions 读取权限和网络；Artifact 在 90 天后过期，可手动运行 `verify.yml` 重新生成。ad-hoc 签名可能使重装后的辅助功能权限需要重新授予。该方式不提供给没有私有仓库权限的其他用户，也不声称产物已公证或可直接外部分发。
- **相关**：[App Manager design](https://github.com/kindred-plugin-market/plugin-market/blob/main/extensions/app-manager/docs/design.md) · [extension-center roadmap](../modules/extension-center/roadmap.md) · [D-010](#d-010--默认使用-ad-hoc-macos-与-unsigned-windows-包)

## D-037 · 抖音内容资产插件：范围与预检结论

- **日期**：2026-09-18
- **状态**：采纳（DCA-00 预检产出；DCA-01 起据此实施）
- **背景**：KnowledgeBase《Bench插件版实施准备.md》提出新增 `douyin-content-assets` 插件，覆盖抖音条目采集 + 本地视频 ASR/OCR + 审核导出。源文档假设了若干仓库能力（SQLite、worker、Companion 采集 action 等），DCA-00 预检需核对实情后再进入 DCA-01。
- **预检核对结论（2026-09-18 快照，执行时以代码为准）**：
  1. manifest schema v2 / acl.commands / engines.bench / platforms：与源文档一致（`extension-spec.md` §3.1；现役 7 插件均此格式）。
  2. ACL：`extension_host/acl.rs` `EXTENSION_ALLOWED_COMMANDS` 全局 deny-by-default 白名单，`guarded()` 为 `ext-` 前缀窗口网关；新命令必须在 Rust `app_invoke_handler!` + `EXTENSION_ALLOWED_COMMANDS` + TS `contracts.ts`/`TAURI_COMMAND_ARG_KEYS` + 插件 `manifest.acl.commands` 四处同步登记，契约测试强校验。
  3. 私有数据目录：`ext_data_dir` 命令（`extension_host/commands.rs`）已返回 `$APPDATA/extension-data/<id>/`，卸载默认保留数据；复用，不新造约定。
  4. 持久化：**仓库无 rusqlite/sqlx/sqlite**；现行约定是 `tauri-plugin-store`（JSON）+ `persistence::atomic_write` + schema version + `MAX_STORE_FILE_BYTES` + `backup_file`（见 token_calculator/storage.rs 范式）。源文档 §7.2 的 SQLite 8 表仅作讨论起点；**默认沿用版本化 JSON 约定**，若 DCA-02 数据量确有需要，可在 ADR 补 SQLite 选型验证结论后再换。
  5. 任务事件：现状为全局 `app.emit`（如 `photo_triage SCAN_PROGRESS_EVENT`），`extension_host` 本身只写文件级 audit 无 emit；**复用全局 emit + 前端重开先查询兜底**，是否做限域事件由 DCA-01 按现状评估。
  6. 文件选择：`tauri-plugin-dialog` 已注册（`lib.rs:70`），但无任何 picker 命令进入插件白名单；**DCA-01 新增宿主侧 picker 命令**（宿主内部 `DialogExt` 弹框，插件只收资产 ID 与元数据，不接触任意路径）。
  7. Companion：预检时为 v0.8.1，本批随采集功能升级至 **v0.9.0**；已含 `activeTab,scripting,tabs`；`host_permissions` 仅 `127.0.0.1/localhost`，`optional_host_permissions` 为 `*/*`。**采集只经用户点击时 activeTab 授权**，不新增 douyin `host_permissions`、不加权限面；现有 `executeInPage`/`chrome.scripting.executeScript` 范式可复用。
  8. 桥接：`account_manager/browser_bridge.rs` 已是 127.0.0.1 随机端口 + 一次性 token（NM 下发，0600 描述文件）+ 固定扩展 Origin 白名单 + 全局 16 MiB/30s 上限；现有路由 `/v1/ping`、`/v1/site/resolve`、`/v1/session/import` 等。**新路由 `POST /v1/douyin/items/import-batch` 沿用同一 token/Origin/超时机制**，路由级独立校验 ≤100 条 / ≤1 MiB / 域名白名单 / 幂等去重；响应不含内部绝对路径。
  9. D-017 能力包：**仅有决策文字**，`extension-center roadmap` 未落地 capability-pack/sidecar/worker 实现；不得当作现成功能引用，DCA-00 不预设 worker 发行形态。
  10. 媒体基建：**无任何 ffmpeg/worker/ASR/OCR 基建**；仅 `photo_triage/ffmpeg.rs` 探测**外部** ffmpeg 二进制（PATH→homebrew）并 shell out 抽帧。印证源文档 §6.4 第 3 条「开发机工具路径」可作 PoC 过渡；发行形态由 DCA-00 ADR 决定。
  11. 插件真源：7 插件在 `kindred-plugin-market/plugin-market/extensions/`，宿主无旧 `extensions/` 副本；TS typed wrappers 在 `tauri-app/src/lib/tauri/commands/*.ts`（经 `contracts.ts` 类型化）。新插件建在插件市场仓，宿主只留 Rust/ACL/contracts/wrapper。
  12. 门禁：`audit:ext-i18n` / `check:i18n-parity` / `test:extensions` 三条命令确认（plugin-market README:92–95），需与 `.github/host-baseline.txt` 的 `HOST_BASELINE_SHA` 一致的 host checkout。
  13. roadmap：extension-center roadmap P0–P4 已完成，下一步 P4.5（作者交付/SDK）；DCA 不与 P4.5 冲突；**契约先行：改代码前先更新受影响规格/roadmap**。
- **决策**：
  1. 第一版闭环 = Companion 手动采集可见条目 + 用户导入本地视频 + 本机 ASR/OCR 识别与人工审核导出；不读 Cookie、不拦截 API、不自动翻页、不自动下载视频、插件 zip 不含模型或可执行文件。
  2. 默认沿用版本化 JSON 持久化（DCA-02 若确需 SQLite 再补选型 ADR）。
  3. 任务进度复用全局 `app.emit` + 前端重开先查询，不另建限域事件机制。
  4. worker 发行形态暂不定死；DCA-02 接入前需 DCA-00 PoC ADR 子项（bench-media-worker 随包 / D-017 签名能力包（未实现）/ 开发机工具路径仅试验）。
  5. 采集经用户点击授权的 activeTab/scripting 读当前可见 DOM，适配器失配返回 `unsupported_page`，不静默零条成功。
- **影响**：DCA-01 实现按本核对结论执行；源文档 §7.2 SQLite 表结构与 §6.4 worker 分发以本决策为准。
- **相关**：[extension-spec.md](../reference/extension-spec.md) · [extension-center roadmap](../modules/extension-center/roadmap.md) · [persistence-schema.md](../reference/persistence-schema.md) · D-017（能力包） · D-024（仓库组织）

## D-036 · 插件验证必须显式给出市场与宿主输入

- **日期**：2026-09-14
- **状态**：采纳（否定此前「空容错」实现）
- **背景**：插件源码迁往 plugin-market 仓库后，宿主 `extensions/` 目录不再存在，`pnpm run test:extensions` 的发现集恒为空——旧实现把「零发现」当成功返回（`no extensions directory; nothing to test` → exit 0），门禁形同虚设；同时 `--id <不存在>` 也静默通过。
- **决策**：
  1. `scripts/plugins/test-extensions.mjs` 要求显式输入：`--market <plugin-market/extensions>` 或 `BENCH_MARKET_DIR`，宿主根默认当前仓库（可 `--host` 覆盖）；Bench 入口只负责参数校验与转发，实际测试由 plugin-market 的 `scripts/test-extensions.mjs` 执行。
  2. 缺输入、目录不存在、零发现、`--id` 未命中、全部跳过（零实测）一律非零退出，并给出稳定错误码（`EXTENSION_MARKET_REQUIRED` / `EXTENSION_MARKET_MISSING` / `EXTENSION_ZERO_DISCOVERY` / `EXTENSION_NOT_FOUND` / `EXTENSION_ZERO_TESTED`）。
  3. plugin-market runner 将宿主源码和插件源码复制到宿主 `node_modules` 内唯一沙箱，使用宿主锁定的 Vitest 与依赖；报告 expected / discovered / tested / skipped / failed，`--json` 输出单份可解析 JSON（进度走 stderr）。
  4. 构建侧（`build-extensions` 等）保持空容错：空集不阻断构建链，但**验证侧不再宽容**。
- **理由**：审计确认宿主侧插件测试长期假绿；fail-closed 是唯一能恢复该门禁信用的方式，且 market 仓库成为真源后「验证什么」必须由调用者说清楚。
- **影响**：`pnpm run test:extensions` 现在需要 `--market`，并委托市场仓唯一 runner；不再从树外插件目录加载 `vitest.config.ts`，避免找不到宿主 Vitest 或落入不同 React 实例。
- **相关**：[test-extensions.mjs](../../scripts/plugins/test-extensions.mjs) · [extensions-contract.test.mjs](../../scripts/quality/__tests__/extensions-contract.test.mjs)

## D-035 · 运行时与工具链基线：Node 26.8.2 / 最低 24.15.0、pnpm 12.4.2、Rust 1.98.1

> 2026-12-13 更新。开发与主 CI 采用 Node 26.12.1、pnpm 12.29.0、TypeScript 7。最低 Node 24.15.0 和 Rust 1.98.1 保持不变。Node 类型使用 24.x，旧同步 AST API 使用官方 TypeScript 6 兼容包。当前安装与验证方式见[开发流程](../how-to/development-workflow.md)。下列版本为初始决策。

- **日期**：2026-09-14
- **状态**：采纳
- **背景**：`engines.node` 只声明 `>=24` 但没有任何地方验证最低线；CI 硬编码 `node-version: "24"`；`@types/node` 停在 26.x 而承诺的最低运行时是 24；pnpm 声明 11.8.0 且未验证 12；Rust 工具链在 CI 里跟随浮动的 `stable` 分支。
- **决策**：
  1. `engines.node = ">=24.15.0"`（jsdom 30 的下限），`.node-version = 26.8.2` 作为本机/开发/主 CI 运行时；CI 用 `node-version-file: .node-version` 读取。
  2. 新增 `node-compat` job 跑 Node 24.15.0（安装 + lint:fe + test:fe + build:fe），并纳入 `ci-ok` 聚合——最低支持是**实测**而非声明。
  3. `@types/node` 对齐到 `^24.13.4`：类型必须描述最老的受支持运行时，否则 Node 26 专属 API 会在本机类型检查通过、在 CI 失败。
  4. `packageManager: pnpm@12.4.2`（lockfileVersion 仍 9.0，无需锁迁移）；`pnpm-workspace.yaml` 的 `allowBuilds.lefthook: false` 保留——pnpm 12 在构建脚本既未批准也未拒绝时会让 install 直接失败。
  5. Rust 工具链在 `dtolnay/rust-toolchain` 上显式传 `toolchain: 1.98.1`，不再依赖 `stable` 浮动。
  6. `scripts/lib/node-contract.mjs` 是宿主侧契约单一来源，`setup.mjs` / `menu.mjs` 在导入依赖前校验并以 `NODE_VERSION_UNSUPPORTED` 退出。
- **影响**：本机需 `.node-version`（26.8.2）与 24.15.0 两条工具链用于对照；低版本运行 bootstrap 会得到明确诊断而不是模块报错。
- **相关**：[.node-version](../../.node-version) · [node-contract.mjs](../../scripts/lib/node-contract.mjs) · [ci-build.yml](../../.github/workflows/ci-build.yml)

## D-034 · 质量门禁由 bench-quality-cli 生成器接管（Hook 语义 + 部分暂存保护 + profile）

- **日期**：2026-09-14
- **状态**：采纳
- **背景**：审计（R1/R2/R4）确认三处风险：`scripts:` + `only:` 对嵌套路径**不触发**（门禁可能假绿）、`src-tauri/**/*.rs` **不匹配** `src-tauri/build.rs`、自动修复（prettier/whitespace/cargo fmt）在部分暂存时会重新暂存用户未审阅的改动。同时宿主自维护的守卫副本与生成器模板开始漂移。
- **决策**：
  1. 全部门禁改为 `commands:` + `glob:`（glob 形态按 lefthook 2.1.14 实测选取）；删除 `only:` / 错误的 `root:`。
  2. 新增无条件执行的 `changed-paths`：删除/重命名路径会被 lefthook 从所有文件列表剔除，只有自发现（NUL 分隔的 `git diff --cached --name-status`）才能触发对应 scope 的门禁。
  3. **部分暂存保护写在 `.husky/pre-commit` 本体**（先于 lefthook）：lefthook 跑 pre-commit 命令前会 `git stash create`，命令内部看不到未暂存改动；两个自动修复命令再各自链一次 `guard-partial-staging.mjs`。
  4. 守卫与 Hook 本体由 `bench-quality-cli` 生成（profile `tauri-host`），来源固定为 `CLI_SOURCE_SHA` + tarball sha256；`.bench-quality.json` 记录 profile/features/文件 hash/托管项。
  5. `scripts/quality/**` 从 prettier 排除：格式化由工具托管的文件会让每次 `update` 变成漂移冲突。
- **理由**：门禁必须「实际执行过」才算存在；生成器把三处风险固化为机制，且消费者侧仍保留自有条目（prettier / node-syntax / frontend / backend）。
- **影响**：`.husky/hooks.env`（本机 PATH 调优，已 gitignore）承接机器相关路径；`check:md-links` 改用生成器 runner（原 `find -exec` 会吞掉失败退出码且未传 config）。
- **相关**：[lefthook.yml](../../lefthook.yml) · [.bench-quality.json](../../.bench-quality.json) · [development-workflow.md §9](../how-to/development-workflow.md#9-质量门禁与工程化基线)

## D-033 · 扩展通道升级「Cookie + Web Storage + IndexedDB」全量注入；版本号双端自证

- **日期**：2026-09-11
- **状态**：采纳（**supersede [D-031](#d-031--扩展通道升级cookie--web-storage注入indexeddb-仍排除) 决议 4「IndexedDB 刻意不注入」**）
- **背景**：D-031 排除 IndexedDB 的前提是「无法廉价备份、误覆盖不可逆」。用户实测（2026-09-11，trae 的 7242 端口实例）推翻该产品约束：该站点登录凭证只存 IndexedDB、站点域 Cookie 为零 → `/v1/session/export` 按「cookie 为空即 `empty`」直接掐断注入链路；即便绕过 outcome 判定，扩展侧也没有任何 IndexedDB 写入能力。表现为「账号卡片已登录，同步到日常浏览器后仍未登录」，扩展通道对这类站点形同虚设。
- **决策**：
  1. **载荷补全**：`web_storage_restore_payload` → `storage_restore_payload`，per-origin 增发 `indexedDb` 快照，形状与 `RESTORE_SCRIPT_TEMPLATE` 的 origin 分支**完全同形**——schema 锚点仍是 `browser_storage` 的单一实现，扩展执行器与 Rust 采集 / 恢复模板三处同步。
  2. **export outcome 判定修复**：`ok` 的条件从「cookie 非空」放宽为「cookie 或存储载荷任一存在」，凭证不在 Cookie 里的站点不再被误判 `empty`。
  3. **扩展先备份后覆盖（fail-closed）**：注入前以与采集端同构的快照脚本备份站点现有 IndexedDB 进 `chrome.storage.local`（manifest 新增 `unlimitedStorage` 解除体积顾虑）；备份不完整（limited / failed / 不支持）**拒绝覆盖**；单库恢复失败（版本 / schema 不一致、被其他连接阻塞）只记入 failed 列表，不阻断整体注入。回滚链路同步恢复 IndexedDB。
  4. **版本号双端自证**：`browser_ext_status` / `browser_ext_export` 增发 `extensionVersion`（来自编译期内嵌 manifest）；Bench 导出面板显示版本徽章、导出 toast 带版本；扩展 popup / 完整面板头部显示 `chrome.runtime.getManifest().version`——用户可核对「浏览器已加载版本 = 本次导出版本」，避免旧扩展静默缺能力。
- **理由**：备份技术前提已不成立，「IndexedDB 站点走隔离实例」等于把扩展通道的正确性责任转嫁给用户手动选通道；自动注入（D-032）的目标是零操作闭环，用户没有判断「该用哪个通道」的信息位。
- **影响**：bench-companion 0.5.0（新增 `unlimitedStorage` 权限，重载扩展时 Chrome 一次确认）；`BrowserExtStatus` / `ExportResult` 新增字段（契约测试同步）；互通弹窗与 toast 文案改为「0.5.0+ 会写入 IndexedDB（先备份）」；Bench 侧既有会话**无需重新采集**（IndexedDB 快照本就在 S1 里，此前只是不下发）。
- **相关**：[浏览器互通三角流转（交互图）](../diagrams/account-manager-triangle.html) · [D-032](#d-032--同步到日常浏览器--自动注入--无条件全量同步不做登录判定闸门) · [D-031](#d-031--扩展通道升级cookie--web-storage注入indexeddb-仍排除) · [D-030](#d-030--出向注入前自动补采-bench-内置登录态出向目标显式二选一)

## D-032 · 同步到日常浏览器 = 自动注入 + 无条件全量同步（不做登录判定闸门）

- **日期**：2026-09-11
- **状态**：采纳（修订 [D-030](#d-030--出向注入前自动补采-bench-内置登录态出向目标显式二选一) 的「Ready 才捕获落盘」与 [D-029](#d-029--日常浏览器方向改用扩展--本地桥i3i5-提前为必须实现) 决议 3 的纯引导式注入）
- **背景**：D-030 的补采带「只有判定 Ready 才落盘」闸门、D-029 的日常浏览器通道是纯引导式（Bench 登记 + 用户手动点扩展）。用户实测暴露两个问题：① 点「同步登录态」后只打开了站点，还要手动点扩展图标才注入——闭环断裂；② 对 trae（登录态在域级 cookie + localStorage）这类站点，登录判定（loginCheck 看不到 localStorage、文本分类对 SPA 同构 shell 无区分度）会把真实登录误判成未登录——补采闸门反而拦截了有效数据。用户明确指示：「同步到浏览器的话，就没必要使用规则，直接同步全部数据过去」「点同步后自动帮我注入好」。
- **决策**：
  1. **补采无条件全量同步**：`webview_sync` 收敛为「S1 忠实镜像 S2 当前状态」——捕获到什么写什么（过仲裁），不做指纹/loginCheck/文本判定闸门；仅当捕获为空（档案里从没登录过）才返回 `noSessionData`。是否真的已登录由用户确认，probe / keeper 稍后用完整 S1 走 loginCheck 自然得出正确状态。
  2. **自动注入走「任务队列 + 扩展事件领取」**：桥新增 `POST /v1/tasks/pending`（列出未过期任务，10 分钟 TTL，只含 accountId + origin，**不含凭据**）与 `POST /v1/tasks/complete`（完成确认）；Bench 点同步时登记任务并打开站点页；扩展（0.4.0，manifest +`tabs`）监听 `tabs.onUpdated`——页面加载完成后领取匹配任务自动执行注入（Cookie + Web Storage），注入成功后确认完成。**扩展侧凭据获取仍走 /v1/session/export 双校验通道**，任务队列不承载会话数据。
  3. **手动注入路径保留且幂等**：popup 手动注入成功也确认完成同 origin 任务；自动注入若站点 host 权限未授予（首次）则保留任务，由用户在 popup 手势中授权注入。
- **理由**：判据完备性与数据完备性错位时，「先判定后搬运」会把错误结论固化进数据链路；而同步本质是数据搬运，判定应由持有完整数据的探针在事后完成。自动注入通过任务队列把「Bench 无法唤醒扩展」（D-029 决议 3 的模型约束）转化为「扩展在页面生命周期事件中主动领取」，不破坏信任模型。
- **影响**：扩展 0.4.0 新增 `tabs` 权限（重载时 Chrome 一次确认）；桥新增两个 tasks 端点（内存任务表，Bench 重启即清）；`WebviewSyncOutcome.status` 语义降级为恒 `Inactive`（DTO 形状不变）；daily 同步 toast 文案改为「扩展将自动完成注入」。
- **相关**：[浏览器互通三角流转（交互图）](../diagrams/account-manager-triangle.html) · [D-029](#d-029--日常浏览器方向改用扩展--本地桥i3i5-提前为必须实现) · [D-030](#d-030--出向注入前自动补采-bench-内置登录态出向目标显式二选一) · [D-031](#d-031--扩展通道升级cookie--web-storage注入indexeddb-仍排除)

## D-031 · 扩展通道升级「Cookie + Web Storage」注入，IndexedDB 仍排除

- **日期**：2026-09-10
- **状态**：采纳（**supersede [D-029](#d-029--日常浏览器方向改用扩展--本地桥i3i5-提前为必须实现) 决议 4「扩展通道 v1 只搬 Cookie」中的 Web Storage 部分**；IndexedDB 排除原维持，已被 [D-033](#d-033--扩展通道升级cookie--web-storage--indexeddb全量注入版本号双端自证) supersede）
- **背景**：D-029 把扩展通道定为「只搬 Cookie」，理由是避免在扩展里复制一份 `browser_storage` 采集载荷 schema。用户实测发现关键缺口：**trae 的登录凭证存在 localStorage（`Cloud-IDE-Token` / `__tea_session_id_*`），cookie 只是风控辅助**——对这类站点，cookie-only 通道即使全部写入也无法登录，扩展通道形同虚设。
- **决策**：
  1. **桥 `/v1/session/export` 增发 `webStorage` 载荷**：`browser_storage::web_storage_restore_payload` 解密出 `{origin, localStorage, sessionStorage}` 数组，形状与 `RESTORE_SCRIPT_TEMPLATE` 的 origin 分支**完全一致**——扩展执行器是模板的 JS 等价物，双端以载荷 JSON 为唯一 schema 锚点，不产生 D-029 当初担心的 schema 漂移。
  2. **扩展侧注入流程**（bench-companion 0.3.0，manifest +`scripting`）：预检（`bench:session:storagePreview`，只回计数）→ **host 权限在 popup 用户手势中按站点申请**（`chrome.permissions.request`，background 深处调用会被 Chrome 拒绝）→ 打开站点后台标签页 → `chrome.scripting.executeScript`（isolated world 与页面**共享** localStorage/sessionStorage，无需 MAIN world）覆盖写入 → 重载页面。
  3. **写前备份 + 回滚对齐 cookie 纪律**（D-029 决议 6）：注入前把站点现有 localStorage/sessionStorage 全量读回，与 cookie 合并存入同一备份键；回滚时一并恢复。`localStorage.clear()` 级别的破坏由此兜底。
  4. **IndexedDB 刻意不注入**：无法廉价备份、误覆盖不可逆，且扩展侧重建需要复制整套 capture/restore 逻辑。依赖 IndexedDB 的站点走隔离实例通道（完整恢复）。UI 文案显式交代这一边界。
- **理由**：把扩展通道从「对 trae 类站点无效」修复为可用，而 schema 单一实现的关键约束没有破。安全边界不变：明文 token 经 loopback 桥只回给通过 token + Origin 双校验的扩展，与 cookie 载荷同级。
- **影响**：扩展 manifest 权限变更（`scripting`）→ 用户需重载扩展并确认 Chrome「待确认」提示；桥 export 响应新增 `webStorage` 字段（旧扩展忽略，向后兼容）；Bench 侧 daily 同步提示文案改为「0.3.0+ 可写本地存储」。
- **相关**：[浏览器互通三角流转（交互图）](../diagrams/account-manager-triangle.html) · [D-029](#d-029--日常浏览器方向改用扩展--本地桥i3i5-提前为必须实现) · [D-030](#d-030--出向注入前自动补采-bench-内置登录态出向目标显式二选一)

## D-030 · 出向注入前自动补采 Bench 内置登录态；出向目标显式二选一

- **日期**：2026-09-10
- **状态**：采纳
- **背景**：canonical store（S1）历史上没有「用户在 Bench 内置登录窗口手动登录」这条落盘路径——登录态只留在账号专属 WebView 档案（S2）里。probe / keeper 读 S2 判定登录态，账号状态可以是 `Ready`，但出向注入读 S1 却报「该账号在 Bench 中还没有已保存的登录态，本次没有可注入的内容」，并引导用户去浏览器里重新登录再回采。用户实测推翻了这条产品语义：**点击账号 → 浏览器互通，就该把当前账号在 Bench 里已有的登录态同步出去**，而不是被要求再做一次登录。2026-09-10 取证：18 个账号中 16 个处于「状态 Ready 但 S1 无会话」的错位。
- **决策**：
  1. **补齐缺失的落盘路径（`webview_sync` 模块）**：出向注入且 S1 无会话时，自动从该账号的 S2 档案补采——登录窗口开着直接复用，否则建隐藏窗口（`relay-sync-{accountId}`，同 data dir + `data_store_identifier`）→ 与 keeper 完全同一条证据链判定登录态（指纹全缺失确定性短路；分类无结论判 `FetchFailed`）→ **只有判定 Ready 才捕获**（不退化为「cookie 非空」，避免把匿名 cookie 固化成会话）→ 过仲裁（D-028 决议 5 的纪律不松动）→ 加密写入 S1 并同步账号状态。判定本身就是一次 webview 层探测，因此不再二次开 probe 窗口复验。
  2. **DTO 自证来源**：`BrowserOpenOutcome` 新增 `sessionRecovered`（本次会话是否来自当场补采）与 `recoveryReason`（`notLoggedIn` / `noSessionData` / `syncFailed` / `conflict`），前端据此把「已补采并同步」与「真的没有登录态」区分开——后者才引导用户先登录。
  3. **出向目标在 UI 上显式二选一**：**Bench 隔离实例**（默认，CDP，点一次即可用）与**日常浏览器**（`browser_session_sync_daily`：确保 S1 会话就绪 + 在所选浏览器的日常实例打开站点；写入由 Bench Companion 扩展完成）。理由与边界见 D-029 决议 3/7——Bench 无法主动给扩展下指令，因此「日常浏览器」入口必须向用户交代「写入这一步在扩展里完成」，不得伪装成一键写入。
- **理由**：S2 → S1 的补采把「状态与数据错位」的根因修掉，而不是在 UI 上换一种说法继续要求用户重复登录；这与 probe / keeper 共用证据链，三条路径对同一账号给出一致结论。
- **影响**：新增 `webview_sync` 模块与 `browser_session_sync_daily` 命令（四写同步）；`BrowserOpenOutcome` 两个字段（契约测试数组同步）；互通弹窗新增「同步到」选择与对应文案（zh/en）；删账号清理列表纳入 `relay-sync-*` 窗口。
- **相关**：[浏览器互通三角流转（交互图）](../diagrams/account-manager-triangle.html) · [D-028](#d-028--账号会话互通采用cdp--新鲜度仲裁浏览器作为第二端点) · [D-029](#d-029--日常浏览器方向改用扩展--本地桥i3i5-提前为必须实现)

## D-029 · 日常浏览器方向改用「扩展 + 本地桥」，I3/I5 提前为必须实现

- **日期**：2026-09-10
- **状态**：采纳（**supersede [D-028](#d-028--账号会话互通采用cdp--新鲜度仲裁浏览器作为第二端点) 决议 1 中「不引入浏览器扩展作为前置条件」**；扩展通道已实现，商店分发待定）
- **背景**：D-028 把扩展方案（I3）列为后续里程碑，理由是「要处理 manifest/permission/商店分发，收益不足以阻塞主链路」，并据此把浏览器端点的语义定为「Bench 以账号专属 profile 拉起一个隔离实例」。用户真机实测后推翻了这条产品语义：**采样的价值在于读取我日常浏览器里已经登录好的登录态**，若仍需在一个隔离窗口里重新登录一次，那它与「新增账号 + 在新实例里登录」没有区别，采样入口失去存在意义。而「读写日常浏览器」这一诉求，CDP 与直读数据库两条路都被堵死，扩展成为唯一可行路径。
- **决策**：
  1. **浏览器端点分两类，语义必须在 UI 上区分**：**A 隔离实例**（Bench 拉起，CDP 读写，强隔离）与 **B 日常浏览器**（用户自己开着，扩展 + Native Messaging，弱隔离）。把 B 的日常登录态误认成 A 的账号会话是最危险的误用，因此文案与入口必须标明「这是哪个端点」。
  2. **数据面走 app 侧本地桥**：`127.0.0.1:0` 随机端口 + 每次启动重新生成的一次性 token（`0600` 描述文件）+ `Origin` 白名单（= 固定扩展 ID `dmcfgfpfilhgcoddmciglpjdggkpinje`）。**控制面**（下发端口与 token）经 Native Messaging —— NM host manifest 的 `allowed_origins` 由 Chromium 保证只有该扩展能取到它。**排除** bench-host 直读 store：那会引入第二个 writer，并违反 design.md §5「解密只发生在 Rust app 内」。
  3. **扩展主动发起，不做「app 推送任务」模型**：外部进程无法唤醒扩展（NM 拉起的是 host 进程而非扩展），因此读/写都由用户在扩展 popup 里以用户手势触发；Bench 侧只提供引导与状态。
  4. **扩展通道 v1 只搬 Cookie**（明确的能力边界）：`localStorage` / `IndexedDB` 在扩展侧没有直读 API，只能 `scripting` 注入脚本，而采集载荷 schema 目前是 `browser_storage` 里的**单一实现**（WebView 与 CDP 共用）。若在扩展里再抄一份，两处 schema 必然漂移。因此扩展通道先只覆盖 cookie 承载的登录态；`storageOrigins > 0` 时**必须**提示用户改用实例通道，不得静默给一个半截会话。
  5. **权限最小化**：扩展声明 `cookies` + `activeTab` + 仅 loopback 的 `host_permissions`；任意站点走 `optional_host_permissions` 运行时按站点申请（须由扩展自身 UI 的用户手势触发）。不声明 `<all_urls>`。
  6. **I5 覆盖前必须先备份**：注入日常浏览器会顶掉用户同站点的日常登录态（这是既有多账号隔离定位下的反向操作），因此写入前把该站点现有 cookie 备份到 `chrome.storage.local` 并提供一键回滚。**备份留在浏览器侧，不进 Bench 加密 store**——避免为「别人的会话」新增一个凭据存放点。
  7. **无法自动安装，只能手动一次**：Chrome 137 已从 branded 构建移除 `--load-extension`；官方替代（`--remote-debugging-pipe` + CDP `Extensions.loadUnpacked`）会把 `navigator.webdriver` 置为 `true`，且只对 Bench **新起的、独立 user-data-dir 的**实例生效——对用户正在使用的日常浏览器无解。故流程为「一键导出扩展目录 + 打开扩展管理页 + 引导『加载已解压的扩展程序』」；彻底消除「停用开发者模式扩展程序」提示的唯一路径是商店上架。
- **理由**：把「读日常浏览器」这件事从「再开一个窗口让你登录」纠正为「读你已经登录好的那份」，是产品语义层面的修正，不是实现细节的取舍。技术上的关键判断有三条：CDP 对默认 profile 已被 Chrome 主动封禁（安全策略）、直读 Cookies DB 被 OS 凭据体系挡住（技术+安全）、外部进程无法唤醒扩展（模型约束）——三条共同把扩展 + 本地桥定为唯一形态。
- **影响**：新增 `browser_bridge` 模块（loopback HTTP 服务端，含 token/Origin 双校验）与 3 条桥路由；`bench-host` 新增 `--bridge-descriptor` 与 `browser_bridge_descriptor` 命令（wrapper 同步带上该参数）；`AccountManagerCapabilities` 从 9 项变 10 项（`browserSessionExtension`，**不**受「本机是否装有 Chromium」约束）；扩展权限由 2 项增至 4 项 + 1 组可选 host 权限，**扩展版本升级会触发 Chrome「扩展已禁用，待用户确认」**，属已知一次性成本；`docs/explanation/browser-session-extension-plan.md` 为实现现状的权威文档。
- **相关**：[browser-session-extension-plan.md](./browser-session-extension-plan.md) · [browser-session-interop-plan.md](./browser-session-interop-plan.md) · [browser-session-injection-research.md](./browser-session-injection-research.md) · [浏览器互通三角流转（交互图）](../diagrams/account-manager-triangle.html)

## D-028 · 账号会话互通采用「CDP + 新鲜度仲裁」，浏览器作为第二端点

- **日期**：2026-09-10
- **状态**：采纳
- **背景**：账号管理的会话此前只有两个存放点——S1 加密 store（canonical）与 S2 隔离 WebView data dir（登录窗口 / 会话保活），二者均由 Bench 自己掌管。用户诉求是把浏览器接入这条链路：既要用 Bench 里保存的账号直接以登录态打开站点，也要把在真实浏览器里登录好的会话搬回 Bench。引入第三个存放点后，最大风险变成**用陈旧的浏览态覆盖更新的 canonical 会话**，且浏览器不是 Bench 的子进程，控制手段有限。规划全文见 [browser-session-interop-plan.md](./browser-session-interop-plan.md)。
- **决策**：
  1. **协议走 CDP（Chrome DevTools Protocol）直连浏览器调试 WebSocket**，不引入浏览器扩展作为前置条件。I1（出向注入）与 I2（入向回采）共用同一条通道；扩展方案（I3，从用户日常浏览器回采）保留为后续里程碑，`SessionOrigin::BrowserExtension` 先占位。理由：CDP 无需用户装扩展、覆盖路径短；扩展方案要处理 manifest/permission/商店分发，收益不足以阻塞主链路。
  2. **只支持 Chromium 系**（Chrome / Edge / Brave / Chromium）。Arc / Safari / Firefox 明确排除：前二者不提供 CDP，Safari 需私有协议且合规风险高。
  3. **每账号独立托管 profile**（`userDataDir` 按账号隔离，accountId 白名单化防路径穿越），`--remote-debugging-port=0` 由浏览器自选端口、从 `DevToolsActivePort` 读回。**CDP WS 地址必须经 loopback 校验**，非回环一律拒绝——调试端口是完整会话控制面，绝不能指向远端。
  4. **新增 `SessionOrigin` 维度**，把「这条会话从哪来」变成一等数据（`unknown / webviewLogin / webviewKeeper / authProxy / browserCdp / browserExtension / import`），随 `AccountSession` 一起持久化。没有来源维度就无法在冲突时向用户交代，也无法后续按来源做策略。
  5. **写 S1 一律经新鲜度仲裁纯函数**（`session_arbitration.rs`）：`force=false` 且 Bench 已有会话不早于本次回采 → `Conflict`，**不写入**，把决定权交回用户；`force=true`（用户在冲突弹窗显式确认）或已有会话更旧或无法判断 → `Accept`。**禁止任何静默覆盖路径。**
  6. **I2 复用 WebView 侧同一套捕获脚本与资源上限**（`browser_storage` 的脚本、key/record/字节上限、10s 超时全部共用），避免两条采集链路对同一站点给出不同的截断结果。
  7. **IPC 契约收紧**：互通命令只接受 `accountId` 与布尔/枚举，**不接受 URL / 路径 / 凭据**——站点地址由后端从 `RelayStation` 读取，避免 renderer 扩大授权范围；返回 DTO 只含计数与枚举，cookie 值 / storage 值 / 明文会话永不出后端。
  8. **能力门控 fail-closed 优先于浏览器可用性**：`browserSessionOpen` / `browserSessionCapture` 在 keyring 不可用时为 `failed`（而非「先用着」），因为无法解密会话时注入毫无意义；本机无受支持浏览器时同样 `failed`（reasonCode `NO_CHROMIUM_BROWSER`）。真机验收前维持 `partial`。
  9. **UA 覆盖限定「同引擎」**（2026-09-10 修正）：原实现无条件把捕获的 UA 覆盖到托管浏览器上。但 Bench 登录窗口在 macOS 上是 WKWebView（Safari 系 UA），托管浏览器是 Chromium 系——跨引擎覆盖等于把 Chrome 伪装成 Safari，站点若对 UA 做绑定/分流会把请求判成新客户端而**丢掉会话**，与本意（避免 UA 突变触发风控）相反。改为只在「会话来源为 `BrowserCdp` 且 UA 本身是 Chromium 系」时覆盖，其余保留浏览器原生 UA。
  10. **注入结果必须自证真值**（2026-09-10 修正）：原 `session_injected` 直接回填请求参数，导致「Bench 里根本没有该账号的会话」时注入 0 条仍被 UI 报成成功。改为 `session_injected = inject_session && has_stored_session`，并新增 `has_stored_session` / `storage_origins` 两个字段，让前端能分三档提示（无会话 / 有会话但 0 条被跳过拒绝 / 正常），并在弹窗内展示「上次打开结果」。
- **理由**：把「谁能写 S1」从隐式时序假设收敛成可单测的纯函数，是本方案唯一真正难的部分；其余（CDP 客户端、profile 生命周期、DTO 收窄）都是工程量。仲裁函数 9 条单测覆盖 accept / conflict / force / 时间戳回退分支。
- **影响**：新增 Rust 依赖 `tokio-tungstenite 0.30`（关闭默认 TLS features，仅 `connect` + `handshake`，目标恒为 loopback 明文）；`AccountManagerCapabilities` 从 7 项变 9 项（前端契约测试与 i18n 同步）；`AccountSession` 新增可选字段（serde default，旧数据无感）。
- **相关**：[browser-session-interop-plan.md](./browser-session-interop-plan.md) · [浏览器互通三角流转（交互图）](../diagrams/account-manager-triangle.html) · [D-012](#d-012--account-manager-使用有界同源浏览器状态与逐能力发布) · [D-007](#d-007--account-manager-使用单写者状态与后端授权票据)

## D-027 · Rust 测试运行器迁移 cargo-nextest

- **日期**：2026-09-09
- **状态**：采纳
- **背景**：[D-026](#d-026--verify-拆分为三条并行流水线guards--frontend--rust) 将 Rust 链（clippy → test → build）确立为 CI 关键路径，测试运行器是其中可压缩环节。`cargo test` 单进程内线程并行、无重试、无慢测治理；`cargo-nextest` 进程级隔离并行（普遍 2–3× 提速）、自带 retries 与 slow-timeout。
- **决策**：
  1. `test:be` 从 `cargo test` 改为 **`cargo nextest run`**，本地与 CI 同一命令、同一 profile（不设 CI 专属 profile），维持「本地和 CI 跑的一样」的同源原则。
  2. 配置 `src-tauri/.config/nextest.toml`（nextest 的 workspace root 是 `src-tauri/`）：`retries = 1`（两次挂才失败，容忍偶发 flaky）、`slow-timeout = 120s 告警 / 240s 强杀`（防挂死测试占满 runner，与 job `timeout-minutes: 75` 形成双层保险）。
  3. CI 由 `taiki-e/install-action` 安装 nextest（预编译二进制，秒级）；本地开发者需自行安装（`cargo install cargo-nextest --locked`）。
  4. **doctest 缺口已评估**：nextest 不运行文档测试；本项目全仓唯一的文档代码块（`extension_host/registry.rs`）标注 `jsonc`，不会被 rustdoc 编译为 doctest，且无 `tests/` 集成测试目录——迁移无遗漏。**未来若引入需要 doctest 验证的文档示例，需补跑 `cargo test --doc`**。
- **理由**：实测本地 470/470 通过、测试运行 1.35s（编译缓存复用后）；retries 与强杀机制对 CI 稳定性收益明确。
- **影响**：本地 Rust 测试体验变化（输出格式不同）；`cargo test` 命令仍可用于调试单个测试（`cargo test <name>`）但门禁口径以 nextest 为准。
- **相关**：[nextest.toml](../../src-tauri/.config/nextest.toml) · [ci-build.yml](../../.github/workflows/ci-build.yml) · [D-026](#d-026--verify-拆分为三条并行流水线guards--frontend--rust)

## D-026 · verify 拆分为三条并行流水线（guards / frontend / rust）

- **日期**：2026-09-09
- **状态**：采纳
- **背景**：原 verify 单 job 串行执行全部质量门禁，总时长 = 各步骤之和；其中 Rust 编译链（clippy → test → build 冒烟）占 80% 以上，静态守卫与前端检查排在它前后白占墙钟。用户目标：CI 更快，且「不影响功能的失败只警告、不阻塞」进一步结构化。
- **决策**：
  1. **三 job 并行**：`guards`（macOS：format:check⚠ / lint:fe / check-rust-crates / format:be⚠）/ `frontend`（macOS：test:fe / build:fe）/ `rust`（macOS+Windows matrix：cfg-hygiene → clippy → test:be → tauri build --debug --no-bundle，**内部保持串行**）。墙钟从相加变为 max(三条)。
  2. **红线：Rust 三步不拆**——clippy/test/build 共享同一 target 编译缓存（重定位 `../../tauri-app-target`），拆成并行 job 会各自冷编译全套依赖，墙钟与计费双输。
  3. **警告/阻断分组固化**：格式类步骤全部归入 guards 且 `continue-on-error`（D-025 语义不变）；阻断组 = guards（非格式步骤）+ frontend + rust，全部收进 `ci-ok` 的 `needs`。
  4. **release-build 改挂 `ci-ok`**（原挂 verify）：发布只被阻断组卡，格式警告不挡发布。
  5. **tauri build 冒烟保留在所有触发场景**（含 PR）——用户裁定不弱化验证；`cargo-nextest` 等提速另立项，不做在本决策内。
- **理由**：job 并行 + needs 聚合是标准编排；静态守卫零编译、先绿先给信号；PR 早期即可获得 guards/frontend 反馈。
- **影响**：
  - **墙钟换计费分钟**：macOS runner 从 1 个变 3 个（setup 开销 ×3），总 runner 分钟估 +10–20%（macOS 10× 计费率）。
  - **rust-cache key 含 job id**：job 由 `verify` 改名 `rust` 后缓存 key 变化，**首次运行冷编译一次**，之后恢复正常。
  - **branch protection 必须同步**：旧 required check `Verify (macos-latest)` 不再产生，Rulesets 里必须把 required check 换成 `CI OK (aggregate)`，否则 PR 合并被永久阻塞。
- **相关**：[ci-build.yml](../../.github/workflows/ci-build.yml) · [D-025](#d-025--ci-运行时治理供应链加固与格式类检查降级为警告) · [D-021](#d-021--rust-target-目录外迁--sccache--暂停-windows-ci)

## D-025 · CI 运行时治理、供应链加固与格式类检查降级为警告

- **日期**：2026-09-09
- **状态**：采纳（格式分级于 T28 撤销：格式检查改为 CI 门禁，阻塞合并）
- **背景**：对「本地提交检查 vs CI/CD 门禁」做系统性梳理后，识别出 CI 运行时治理与 action 供应链两处缺口（PR 迭代不取消旧 run、无 timeout、actions 以可变 tag 引用、run 块内直接插值不可信上下文、workflow 顶层 write 权限过宽）。同时确立格式类问题的分级策略：格式/空白属「不影响代码运行」且本地 pre-commit 已自动修复（prettier --write / cargo fmt / whitespace fix 均 re-stage 入库），CI 端失败只可能来自绕过 hooks 的提交或 bot PR，阻塞双平台 verify 的收益低于成本。**该格式降级分级已被 T28 撤销。**
- **决策**：
  1. **concurrency**：全部 workflow 增加顶层 `concurrency`（`cancel-in-progress`）；ci-build 对 tag push（正式发布链路）不取消，防止发布构建被误中断。
  2. **timeout-minutes**：所有 job 显式设置（verify 75 / release-build 90 / publish 40 / security 30 / 其余 10–5），不再依赖 6 小时默认上限。
  3. **SHA pin**：全部 `uses:` 引用锚定 40 位 commit SHA + 版本注释（dtolnay/rust-toolchain 锚定 stable 分支当前 commit，toolchain 升级需手动 bump）；升级依赖人工 diff 审查，可配合 Dependabot（github-actions 生态）管理。
  4. **模板注入防御**：`run:` 块内禁止直接插值不可信上下文（`github.event.*` / `inputs.*` / `github.head_ref` / `github.ref_name`），publish job 的 tag/dry-run 解析链全部改为 env 传递；`github.repository` 等可信 context 保留插值。
  5. **权限收窄**：ci-build 顶层 `contents: read`，`contents: write` 收窄到 publish job 级（唯一需要 Release 写权限的 job）。
  6. **格式类检查降级为警告（不阻塞 CI）**：`format:check`（Prettier）与 `format:be`（cargo fmt）在 verify job 以 `continue-on-error` 运行，失败时输出 `::warning::` 注解与修复命令。**本地 pre-commit 的自动修复行为不变**；`pnpm run verify` 本地全链仍严格阻断。cfg 卫生、clippy、测试、i18n、docs 一致性、平台策略等正确性门禁**不降级**。
  7. **ci-ok 聚合 job**：branch protection 只需将 `CI OK (aggregate)` 设为 required check，不必分别盯 matrix 中会漂移的 `Verify (os)` 条目。
  8. **docs-only PR 提效**：ci-build 的 `pull_request` 增加 `paths-ignore: ["**.md", "docs/**"]`；push main / tag 触发不受影响。
  9. **workflow 卫生守卫常态化**：新增零依赖 `scripts/quality/check-workflow-hygiene.mjs`（R1 unpinned-uses / R2 template-injection / R3 job-timeout / R4 concurrency / R5 permissions），串入 `lint:fe` 与 pre-commit 的 workflow 改动分支，与 `check:ci-platforms` 共同构成 workflow 双门禁；任何新增 CI job 必须运行在 macOS/Windows runner（见 D-014）。
- **理由**：tj-actions/changed-files（CVE-2025-30066）证实 tag 重指向是现实攻击面，publish job 持有签名 secrets 与写权限使其成为最高价值目标；concurrency 取消与 timeout 直接节省双平台 runner 分钟数；格式漂移的修复责任已在本地闭环，CI 只需告警兜底。
- **影响**：
  - 直接 `git push` 绕过 hooks 的提交仍会通过 CI（仅格式警告），正确性门禁（clippy -D warnings、cfg 卫生、测试）不变；
  - action 升级 = 手动换 SHA（注释里的版本号是 diff 审查依据），rust-toolchain 升级时需同步 bump stable 分支锚点；
  - 新 workflow 文件必须满足 R1–R5，否则 `lint:fe` / pre-commit / CI 均红。
- **相关**：[ci-build.yml](../../.github/workflows/ci-build.yml) · [check-workflow-hygiene.mjs](../../scripts/quality/check-workflow-hygiene.mjs) · [check-ci-platforms.mjs](../../scripts/quality/check-ci-platforms.mjs) · [D-021](#d-021--rust-target-目录外迁--sccache--暂停-windows-ci) · [D-014](#d-014--linux-不进入支持矩阵与-cicd)

## D-024 · Extension 仓库组织与 photo-triage 试点拆法

- **日期**：2026-09-08
- **状态**：采纳（P2 前置定案）
- **背景**：[D-023](#d-023--20-目标变更为插件化生态r00r10-全部降级) 确立 2.0 = 插件化生态，P1 已证实 B′ 方案。进入 P2 前需定案「插件在哪个仓库开发、如何开发与发布」。行业先例（VS Code 内置扩展 / uTools / Raycast / Obsidian / dprint）与三选项对比见 [extension-workflow.md](./extension-workflow.md)。
- **决策**：
  1. **两阶段仓库组织**：契约演进期（P2–P4）官方插件住**主仓库 `extensions/` 目录**（VS Code 内置扩展模式）；开放第三方后提供 `bench-extension-template` 模板仓库，第三方在**各自独立仓库**开发，产物 + manifest 经 **registry PR 审核**上架（Obsidian 社区插件模式）；现已落地**官方集合仓 `kindred-plugin-market/plugin-market`**（插件真相源，宿主 `src/extensions/<id>/` 经 `pnpm run sync:ext-repos` 与之同步）。
  2. **bundled / market 双分发形态**：`manifest.distribution: "bundled" | "market"`。bundled 产物随主包构建捆绑（2.0 过渡期功能不真空）；market 走 registry 下载 + minisign 校验（复用 `updater/keys/`）。同一套 manifest，仅分发字段不同。
  3. **photo-triage 作为 P2/P3 首个迁移试点**（替换原计划的 token-calculator——它更简单但代表性弱）：**Rust 能力面留核心**（15 条命令 / 2350 行改造为宿主能力 + ACL 注册表，IPC 命令名不变），**前端 21 文件迁出**为 `extensions/photo-triage/`。理由：TCC 权限、进程树回收（`trash_ops.rs` 870 行）、持久化 schema 属宿主级系统能力；B′ 插件形态是前端 bundle，Rust 不随插件走；能力面共享可供后续插件复用。
  4. **开发工作流**：试点期在主仓库 `extensions/` 照常开发，dev 模式宿主直接加载仓库目录；extension URL 一律显式 `tauri://localhost/ext/…`（**禁用 `WebviewUrl::App`**——dev 下它被 `get_app_url` 拼到 devUrl，永远到不了 asset provider，P1 实测踩坑）。
- **理由**：契约（manifest schema / `bench_host` / ACL）在 P2–P4 频繁演进，跨仓库同步成本远大于收益；捆绑分发保证「绝大部分功能插件化」不产生功能真空；photo-triage 覆盖「重能力面 + UI」完整形态，试点价值最高。
- **影响**：
  - `extensions/` 目录进 git（源码 + manifest，**构建产物不进 git**）；
  - 主包侧边栏不再静态注册已迁出模块，改由插件中心「已安装（bundled）」点亮入口；
  - photo-triage 的 Python→Rust 迁移路径决策不受影响——若选 sidecar，manifest `delivery: "sidecar"` 复用 [D-017](./decisions.md#d-017--network-probe-可选能力包可插拔高级组件) pack 模型；
  - 试点期本地构建本地装，minisign 门禁在其后启用。
- **相关**：[extension-workflow.md](./extension-workflow.md)（架构边界与工作流） · [modules/extension-center/roadmap.md](../modules/extension-center/roadmap.md)（执行清单，含行业依据） · [D-023](#d-023--20-目标变更为插件化生态r00r10-全部降级) · [D-017](./decisions.md#d-017--network-probe-可选能力包可插拔高级组件)

## D-023 · 2.0 目标变更为「插件化生态」，R00–R10 全部降级

- **日期**：2026-09-08
- **状态**：采纳（已生效）
- **背景**：[D-022](#d-022--所有能力插件化b-liteTauri-宿主--wasmsidecar远程-插件市场) 将插件化定位为「2.0 旁路」（D-013），2.0 主目标仍是 R00–R10 发布收尾。经可行性评估与行业最佳实践核验后用户拍板：**2.0 的目标本身就是「自带少量核心能力 + 绝大部分功能插件化 + 插件市场（第三方生态）」**，而非发布收尾。
- **决策**：
  1. **2.0 = 插件化生态（目标 B：第三方生态）**，不是目标 A（消除自己的装配成本）。这是产品定位变更，不是技术重构。
  2. **`ROADMAP.md` 的 R00–R10 全部降级为 backlog**，不再作为 2.0 门禁；`GAP-TO-2.0.md` 的 37 项差距（A1–A5 / D1–D7 / E1–E3）同步降级，不再要求关闭后才发版。
  3. 降级 ≠ 废弃：R00–R10 与 GAP 清单作为**已知技术债台账**保留，供插件化迁移时按模块评估；涉及**数据安全与签名链**的条目（A5 持久化迁移、A3-1 RC dry-run、minisign 全链）在插件分发启用前必须重新评估。
  4. 执行序列为 **P0–P6**，唯一状态清单见 [modules/extension-center/roadmap.md](../modules/extension-center/roadmap.md)（2026-09-08 经行业最佳实践复核后重排：包完整性安全地基提为 P3.1 硬阻塞，Windows 门禁提为 P3.2 并行前置，bundled 发布集成提为 P3.4）。
  5. 采用 **B′ 方案**（宿主 + 可下载前端 bundle + 独立 WebView 整屏渲染 + IPC 命令白名单网关）替代 D-022 的 B-lite（WASM/sidecar/远程）。**B-lite 保留为 WASM 附属能力的未来选项**，不删除。
- **理由**：
  - 评估证伪了 D-022 的核心前提——「Tauri 运行时不能热载整屏 renderer 页面」不成立（`register_uri_scheme_protocol` / asset 协议可加载 `$APPDATA` 下运行时下载的页面，项目已启用 `protocol-asset`）。
  - 行业规律：成功插件市场的插件**必能贡献 UI**（uTools 3000+ / VS Code 5 万+ / Raycast / Obsidian）；纯 WASM 逻辑插件（Zed / Lapce / dprint）生态仅数十至数百。Bench 是工具箱，模块 90% 工作量是 UI → 同构参照是 uTools 而非 Zed。
  - B′ **不引入 wasmtime**，规避「Windows CI 已暂停（D-021）+ macOS 无法交叉编译」这一死结；签名复用 `updater/keys/` 已有 minisign 链。
- **影响**：
  - `ROADMAP.md` 与 `GAP-TO-2.0.md` 头部已加降级公告（本决策生效，内容保留作台账）。
  - 插件化**进入** ROADMAP 而非旁路；D-022 中「不进 R00–R10」的表述对**新目标**不再适用（对已被降级的旧 R00–R10 仍成立）。
  - 术语：Tauri 官方 “plugin” 指**编译期 Cargo crate**（如 `tauri-plugin-store`）；本项目运行时插件统一称 **extension / 能力包**，避免混淆。
  - **P6（恢复 Windows CI）是发布硬前置**：插件化能力在 Windows runner 复验前不得随正式版发布。
- **相关**：[D-022](#d-022--所有能力插件化b-liteTauri-宿主--wasmsidecar远程-插件市场) · [D-021](#d-021--rust-target-目录外迁--sccache--暂停-windows-ci) · [D-017](./decisions.md#d-017--network-probe-可选能力包可插拔高级组件) · [D-013](#d-013--roadmap-是-20-唯一执行真理源) · [extension-workflow.md](./extension-workflow.md)

## D-022 · 所有能力插件化（B-lite：Tauri 宿主 + WASM/sidecar/远程 插件市场）

- **日期**：2026-09-08
- **状态**：采纳（设计阶段）
- **背景**：现状为 feature 模块制但中心化手写装配——16 个 feature 模块、169 条 IPC 命令手写进 `commands.rs::app_invoke_handler!`、`lib.rs` 11 处 `.manage` + 3 处 `init_state` 手动启动初始化；`dev-toolbox` 硬编码 `tabs[]` 聚合子功能。用户要求「所有能力插件化」，并明确想要「插件中心 + 自由下载能力」的市场式交互；经澄清后确认走 B-lite（纯 B 路线在 Tauri 无原生动态插件支持且工程量数倍，见下）。
- **决策**：
  1. 走 **B-lite 路线**：Tauri 当**宿主（host）**，插件以 **WASM 模块 + sidecar + 远程能力**三种形态交付；配 **manifest + ACL 分发**与**插件中心 UI**；**不改编程语言**（Tauri 核心仍是 Rust + WebView，宿主内嵌 WASM runtime 加载 guest 模块，不换语言）。
  2. **核心系统命令保持编译期链接**（app_manager/account_manager/token_calculator 等不运行时热载），维持单二进制 + minisign 红线；插件只通过**稳定的宿主 API 面（`bench_host` 接口）**访问后端服务，不新增核心 Rust 命令。
  3. **插件形态映射**：
     - **WASM 模块**——纯计算/转换类（如 token 估算、格式化、解析、规则引擎），在宿主内 WASM runtime（wasmer/wasmtime）沙箱内运行，经宿主注入的导入函数调用 host 服务；
     - **sidecar**——重/可选能力（即 [D-017](./decisions.md#d-017--network-probe-可选能力包可插拔高级组件) Capability Pack 模型），由后端 canonical manifest 下发校验，renderer 不提交最终下载地址/可执行路径；
     - **远程能力**——Globalping/librespeed 式远端调用，本机零重库。
  4. **manifest + ACL 分发**：每个插件带 `manifest`（id/version/capabilities/acl/entry/delivery）与签名；宿主按 **ACL 注册表**校验插件请求的权限边界，能力矩阵驱动 UI（`supported/degraded/unsupported/missing_pack`）。
  5. **插件中心 UI**：前端新增插件市场页，浏览/安装/启用禁用/卸载，按能力矩阵呈现可插拔状态；manifest 来源为后端 canonical registry（远程 JSON 或本地缓存），不得由 renderer 决定最终下载地址。
  6. **聚合泛化**：`dev-toolbox` 作为 host 读 children（继承 `parent` 模型），删 `TOOLBOX_FEATURE_IDS` 与硬编码 `tabs[]`。
  7. **renderer 动态页面边界（诚实约束）**：Tauri 的 WebView 是静态打包，运行时不能热载新的 renderer 页面；插件可贡献的 UI 限于「预置 UI 壳 + 插件中心内的控制/状态」或「沙箱远程视图」，**不能**自由下载到一个全新整屏页面。这恰是 B-lite 相对纯 B 的取舍，用户「自由下载能力」诉求在「能力/逻辑/后端能力」层面成立，在「全新 UI 页」层面不成立。
- **理由**：满足「插件中心 + 自由下载能力」诉求且守住硬约束（单二进制/minisign、双平台 CI 编译验证、`clippy -D warnings`、D-017 禁止运行时拉依赖）；纯 B 路线（运行时热载任意 Rust crate/npm）在 Tauri 无原生支持且工程量数倍；B-lite 复用 D-017 与 dev-toolbox 拼图，WASM runtime 内嵌于既有 Rust 宿主，无需换语言。
- **影响**：B0–B5 分阶段（**已被 D-023 的 P0–P6 取代**）；**不进 2.0 R00–R10 门禁**（D-013），作为 2.0 旁路/后续架构程序；IPC 契约双写铁律不削弱；i18n `labelKey` 仍落 locale。本条中仍有效的内容（WASM / sidecar / 远程三形态的能力面划分、D-017 红线）已并入 [extension-workflow.md §7](./extension-workflow.md)。
  > ⚠️ 本条 **第 7 点「不能热载整屏 renderer 页面」已被证伪**（`register_uri_scheme_protocol` / asset provider 可加载运行时下载的页面，P1 实测通过），详见 D-023。
- **相关**：[extension-workflow.md §7](./extension-workflow.md)（吸收本条有效内容） · [modules/extension-center/roadmap.md](../modules/extension-center/roadmap.md) · [ARCHITECTURE.md §2](../reference/architecture.md#2--ai-编码规则--禁止模式) · [D-017](./decisions.md#d-017--network-probe-可选能力包可插拔高级组件) · [D-016](./decisions.md#d-016--network-probe-独立一级模块与分期设计) · [D-013](./decisions.md#d-013--roadmap-是-20-唯一执行真理源) · [D-006](./decisions.md#d-006--文档只保留当前真理源与未完成事项) · [coding-standards.md §4/§7](../how-to/coding-standards.md)

## D-021 · Rust target 目录外迁 + sccache + 暂停 Windows CI

- **日期**：2026-09-05
- **状态**：采纳
- **背景**：`src-tauri/target/` 累计到 **42 GB**（debug 38G、release 917M、aarch64-apple-darwin 增量 2.3G、x86_64-pc-windows-{gnu,msvc} 273M、rust-analyzer/flycheck 1.8G），远超项目本体（`node_modules` 541M、`dist` 2.4M）。根因：① Tauri 生态依赖图重（`tauri` + `objc2` + `webview2-com` + `reqwest` + `quick-xml` + `keyring` + `trippy-core` …），debug 不开 LTO；② 本机同时跑 macOS + 两个 Windows target 的交叉编译，本地无法交叉编译 Windows（见 `AGENTS.md` 跨平台 cfg 铁律）；③ 无 `sccache`，每次 `cargo clean` 都是全量重编。
- **决策**：
  1. **Rust 构建产物迁出项目，相对路径 + 同级目录**：`src-tauri/.cargo/config.toml` 设 `build.target-dir = "../../tauri-app-target"`，路径相对 config 文件解析，实际落点为 `<github>/tauri-app-target`，与 `tauri-app/` 同级。理由：① 与项目一对一绑定，命名上不会跟其他项目（`bettertolive` / `uniapp` 等）的产物串；② 相对路径使项目可被整体移动或重命名（仓库从 `tauri-app/` 改名为 `bench-app/` 也无需改配置）；③ 仓库目录从此只放源码，Time Machine / 备份 / 体积探测都不再背 `target/`。`.gitignore` 中 `src-tauri/target/` 保留为防御性兜底。
  2. **统一启用 `sccache`，用包装脚本兼容 CI**：`src-tauri/.cargo/sccache-wrapper.sh`（仓库内、executable、随版本库分发）作为 `rustc-wrapper`。脚本先查 `command -v sccache`：有就走 sccache（dev 本地缓存命中），没有就把 cargo 给的 `$@` 直传给 rustc。CI runner（`macos-latest` / `windows-latest` 默认不带 sccache）走 fallback 路径，`cargo metadata` / `cargo deny check` 等所有 `cargo` 子命令均不会因为 wrapper 不可用而炸。`rustc-wrapper` 路径在 config 中以 `".cargo/sccache-wrapper.sh"` 形式给出（相对 workspace root，cargo 把该字段解析到 workspace root 而非 config 文件所在目录——见提交时的注释）。
  3. **rust-analyzer 复用同一 target dir**：`rust-analyzer.cargo.targetDir = true`，cargo 与 rust-analyzer 共享 build artifacts，rust-analyzer 不会再产出独立的二级 `target/rust-analyzer/` 子树。
  4. **暂停 Windows CI**：`verify` job 的 `matrix.os` 移除 `windows-latest`，`release-build` 矩阵移除 `x86_64-pc-windows-msvc`，同步删除 `Import Windows Authenticode certificate`、`Verify Windows Authenticode signatures`、`Collect Windows bundle and updater artifacts` 三个死步骤以及 Windows-only 的 release 签名分支。**`check:be-cfg` 继续在 macOS runner 跑**，cfg 卫生门禁不退化。Release 通知文本保留对 Windows Authenticode 的提示，因为它是给终端用户看的，跟 CI 跑不跑 Windows 不耦合。
- **理由**：本机 macOS 端无 MSVC 头无法真正交叉编译到 Windows（既有的 `ring` / `webview2-com` 限制），本地跑 Windows target 只是产生死目录；CI 跑 Windows 暂时与 2.0 发布节奏不对齐。`target-dir` 外迁一劳永逸地解决项目目录膨胀，sccache 解决反复 `cargo clean` 的开发成本。`sccache` + 外置 target-dir 是 macOS Tauri 项目的标准组合，没有项目结构耦合。
- **影响**：
  - 任何 Rust 工作流（`pnpm tauri dev` / `cargo build` / `pnpm run check:be-cfg` / rust-analyzer）都会自动写到 `tauri-app-target/`，不会在 `src-tauri/target/` 落新文件。
  - 新增 `src-tauri/.cargo/audit.toml` 不受影响（不同 config 域）。
  - 新增 `src-tauri/.cargo/sccache-wrapper.sh`（executable、必须随仓库提交），是 wrapper 路径的承载者。Windows 重启时如果仍然想用 sccache，需要再加一份 `sccache-wrapper.ps1` 并把 `rustc-wrapper` 改成可执行扩展名分流。
  - 重新启用 Windows CI 时，按 `ci-build.yml` 中保留的注释恢复矩阵条目与三个被删步骤即可，diff 在 git history 里。
  - 旧 `src-tauri/target/` 已移入废纸篓（mavis-trash），可从 Finder 回收站恢复或清空。
- **相关**：[src-tauri/.cargo/config.toml](../../src-tauri/.cargo/config.toml) · [.github/workflows/ci-build.yml](../../.github/workflows/ci-build.yml) · [AGENTS.md 跨平台 cfg 铁律](../../AGENTS.md) · [D-018](#d-018--智能体工具文件不进版本库)
  - 注：`.vscode/settings.json` 的 `rust-analyzer.cargo.targetDir` 同步点是**本机配置**（`.vscode/` 整体在 `.gitignore`），未入版本库；新克隆者按本决策手动加一行即可。
- **2026-09-05 增补（CI sccache 现况修正）**：`macos-latest`（arm64）runner 自带 Homebrew `sccache`，本决策「CI 默认不带 sccache、自动走 fallback」的假设已失效。wrapper 走上 sccache 分支后，`cargo metadata`（`cargo deny check` 内部）会因 rustc 路径不可执行报 `could not execute process .../rustc -vV (never executed)`。修正：`security.yml` 与 `ci-build.yml` 的 cargo job 统一设 `RUSTC_WRAPPER: ""`（空串 = 禁用 wrapper，即 config 注释里的逃逸口），wrapper 脚本 `sccache-wrapper.sh` 增加 `[ -x "$1" ]` 守卫、编译器不可执行时回退直连 rustc。
- **2026-09-07 增补（release 校验脚本同步放宽）**：Windows CI 暂停后 `verify-release-assets.mjs` 仍硬性要求 `windows-x86_64-*.{msi,exe,exe.sig}`、`generate-updater-json.mjs` 仍硬性要求 `windows-x86_64` 平台，publish job 在 tag 推送时必然失败（Windows MSI found 0）。修正：两个脚本增加 `BENCH_RELEASE_WINDOWS_DISABLED` 环境开关（publish job 设 `"true"`；缺省仍 fail-closed 要求 Windows 产物），并把 `windows: true` 标记进必需清单、平台必需集按 `requireWindows` 过滤。重新启用 Windows CI 时删除该环境变量即可恢复三平台严格校验。

## D-020 · Photo Triage 作为 2.0 旁路独立模块（对齐 D-016 先例）

- **日期**：2026-09-03
- **状态**：采纳
- **背景**：用户将 `/Users/apple/KnowledgeBase/photo-triage/`（Python 独立桌面应用，照片「留/删」筛选）迁移进 Bench。该功能在 R00 冻结 2.0 范围之后提出，不列于 [ROADMAP.md](../roadmap/ROADMAP.md) R00–R10 执行序列。
- **决策**：
  1. **不进入 2.0（R00–R10）执行序列**；Photo Triage 作为 **2.0 并行旁路的独立模块 1.0**（对齐 D-016 Network Probe 先例）实现，macOS-only，不得改动 2.0 版本号/发布门禁；与 2.0 争用人力时优先 2.0。
  2. **迁移一致性为硬约束**：稳定 ID（`md5(相对路径去扩展名)[:12]`）与 manifest 结构与 Python 版逐字节一致，已有 Python 扫描结果直接复用、留/删标记不丢失；manifest 不得为加字段破坏该承诺（因此清单文件不引入 schema_version，改用大小上限 + 原子写治理）。
  3. **删除亚线**：删除一律进系统废纸篓可恢复；批量删除强制二次确认；清理空文件夹仅在相册目录内且仅限空目录。
  4. **子进程红线**：sips/ffmpeg/qlmanage 一律带超时与输出上限（复用 `subprocess.rs`），损坏媒体不得拖死并发闸门。
  5. **数据目录**：`$APPDATA/photo-triage/build-<md5(src)[:10]>`，每相册独立构建目录；代理缓存与 manifest 原子写；asset 协议仅运行时放通（构建目录 + 用户自选源目录），不依赖静态宽桶 scope。
- **理由**：照片筛选是独立工具场景，绑定 2.0 门禁会拖延发布且引入与系统管理工具不同的安全面；旁路模块化与 D-016 同一先例，风险可控且可随主包发布。
- **影响**：photo-triage 代码随 2.0 一起进安装包，但其强制级规范（IPC unwrap、i18n、spawn_blocking、子进程超时）等同 2.0 红线执行；文档注册遵循 coding-standards §11（README/roadmap/migration-plan 已入 `docs/modules/photo-triage/`）。
- **相关**：[photo-triage 插件 README](https://github.com/kindred-plugin-market/plugin-market/tree/main/extensions/photo-triage/README.md)（P2b 起已插件化，模块文档随之迁出） · [D-016](#d-016--network-probe-独立一级模块与分期设计)

## D-019 · 启动路径零 TCC 触发与自启动 LaunchAgent 化

- **日期**：2026-09-03
- **状态**：采纳
- **背景**：用户反馈三个启动问题：① 开机自启动直接进托盘（Accessory），不驻留程序坞；② 每次重启请求系统权限；③ 启动即卡顿（疑似自动扫描软件）。根因是 `detect_launched_at_login` 在启动 setup 主线程同步运行 `osascript`（System Events）探测进程可见性 —— 该调用既触发 Automation（TCC）授权弹窗（ad-hoc 签名下授权随构建失效，弹窗反复出现），又在弹窗挂起时阻塞整个启动，且采样窗口期无可见窗口导致误判；托盘菜单初始化也在启动时经同一机制查询自启动状态。
- **决策**：
  1. **启动关键路径禁止调用可能触发 TCC 授权弹窗的子进程**（osascript/System Events 等）。启动来源探测统一为启动参数 `--hidden`（`login_items::detect_launched_at_login`），与 Windows 注册表 Run 值的既有约定对齐。
  2. **macOS 自启动改用 LaunchAgent plist**（`~/Library/LaunchAgents/com.bench.app.plist`，`RunAtLoad` + `ProgramArguments [当前可执行文件, --hidden]`），读写全部为文件操作，零授权成本；放弃 System Events 登录项机制。Windows 注册表 Run 机制不变。`set_autostart` 切换时尽力清理旧版 System Events 登录项（仅在用户显式切换开关时可能触发一次授权弹窗，启动路径不经过此处）。
  3. **登录项启动行为 = 静默驻留程序坞**：`--hidden` 启动时不显示主窗口、保持 `Regular` 激活策略（Dock 图标在场），不切 `Accessory`；点击 Dock 图标经 `RunEvent::Reopen` 唤出主窗口。托盘图标照常提供快捷入口。关闭窗口收起到托盘的既有行为（Accessory）不变。
  4. **应用清单扫描一律用户触发**：默认落地页 quick-launch 不再进入即自动全量扫描。扫描完成后快照原子持久化到 `config_dir/bench/app-manager/inventory.json`（超限剥离图标），启动后进入页面时仅恢复上次快照（新命令 `get_cached_app_inventory`），是否重新扫描由用户决定；快照 revision 经 `fetch_max` 保持会话内单调。
  5. **单实例保护扩展到 macOS**：`tauri-plugin-single-instance` 全桌面注册，防止 LaunchAgent 与手动启动并存出双实例。
- **理由**：TCC 授权与启动延迟是启动体验的一等公民；基于进程可见性的 osascript 探测既有授权成本又有竞态误判，无法修复只能移除。`--hidden` 参数由应用自身控制，判定确定性 100%。自启动驻留程序坞 + 按需扫描符合 macOS 应用惯例。
- **影响**：
  - 新增代码不得在 `lib.rs` setup / 启动关键路径引入 osascript、System Events 或其他 TCC 触发调用（见 ARCHITECTURE §2 第 12 条）。
  - 旧版本已启用自启动的用户（System Events 登录项）：更新后首次开机仍会按旧机制隐藏启动（无 `--hidden`，会显示主窗口）；在设置中关闭再开启一次即可迁移到新机制。
  - 新机制的自启动条目在系统设置中显示于「允许在后台」而非「打开时打开」；应用内开关是主控制入口。
- **相关**：[system-settings roadmap](../modules/system-settings/roadmap.md) · [quick-launch roadmap](https://github.com/kindred-plugin-market/plugin-market/tree/main/extensions/quick-launch/docs/roadmap.md) · [ARCHITECTURE §2](../reference/architecture.md#2--ai-编码规则--禁止模式)

## D-018 · 智能体工具文件不进版本库

- **日期**：2026-08-04
- **状态**：采纳
- **决策**：
  1. **各 AI 工具的私有目录与会话产物一律不进版本库**：`.codebuddy/`、`.claude/`、`.trae/`、`.workbuddy/`、`.mimocode/`、`.tmp-skills/`、`.od-skills/`、`.opencode/`、`.agent_context/`、`.multica/`、`.qoder/`、`.github/copilot-instructions.md`，以及根目录会话产物（`purrfect-sauteeing-pudding.md`、`description.md`、`reply.md` 等）统一由 `.gitignore` 忽略；本地可存在，远端不得有。
  2. **唯二的权威 AI 规则文件在库内**：`AGENTS.md`（逻辑入口）与 `.cursorrules`（最高优先级）。二者保留在版本库，供所有工具与新人读取；其余工具入口文件只作个人本机可选配置。
  3. **误提交的处理方式**：发现已跟踪的忽略类文件时用 `git rm --cached` 移除并补 `.gitignore` 规则，保留本地文件；不做历史改写，除非用户明确要求。
- **理由**：智能体目录与个人会话数据属于本机工作环境，提交进远端会污染仓库、泄漏个人工作痕迹，也让新克隆者背上无意义的文件；规则入口只需保留跨工具通用的两份文件。
- **影响**：新增 AI 工具接入时不得把工具私有目录提交进库；`AGENTS.md` 头部描述与该决策保持一致；CI/pre-commit 不为此设额外门禁，`.gitignore` 为唯一防线。
- **相关**：[AGENTS.md](../../AGENTS.md) · [.gitignore](../../.gitignore)

## D-017 · Network Probe 可选能力包（可插拔高级组件）

- **日期**：2026-07-22
- **状态**：采纳（设计约束；随 Post-MVP-Adv/C 实现，不进 MVP 主包）
- **决策**：
  1. **主包必含、不可做成下载项**：MVP A+B 急救与基础探测（体检、DNS/TCP/ping、站点延迟、上不了网、免特权修复、`trippy-core` traceroute 等轻量/常用能力）编译进主应用；打开即用，禁止「先下载库才能急救」。
  2. **高级/不常用/重特权能力走可选能力包（Capability Pack）**：SYN/ARP 深度扫描、诊断级抓包、正式特权 helper、以及未来同类重组件。用户首次点击对应 L2 时，若包未安装 → 提示用途、体积、签名来源 → 同意后由**后端**下载到 App Support（或等价受控目录）并校验 → 再启用功能；支持卸载。
  3. **可插拔的是 sidecar / 外部工具 / 远程能力，不是运行时再下 Rust crate**：crate 仅编译期进入主包或进入预先构建的 sidecar；禁止「运行时 cargo/npm 拉依赖」。三类供给：
     - **探测本机已有工具**（如已安装的 `nmap`）→ 启用 fallback，不强制下载；
     - **按需下载的签名 sidecar**（如 `net-probe-adv`）；
     - **远程能力**（Globalping / agent / librespeed 源）— 本机零重库。
  4. **安全与更新对齐 D-010 / app-manager 更新模型**：下载 URL、版本、hash、签名材料只由后端 canonical manifest 决定；renderer 不得提交最终下载地址或可执行路径。ad-hoc/未公证发布时必须标明 Gatekeeper 限制，**不得宣称**可选包已获系统信任。
  5. **能力矩阵驱动 UI**：`getNetworkProbeCapabilities()`（或等价）对每项 tool 返回 `supported | degraded | unsupported | missing_pack`；`missing_pack` 触发安装向导，安装后刷新矩阵。下完包仍缺特权时继续走提权/降级，不伪装成功。
  6. **范围边界**：可选包不得扩大硬红线（仍禁止攻击能力）；不得绕过 IPC 契约与 `cancelScan` 幂等；主包与可选包共享同一 `nodeId` / session / 错误模型。
- **理由**：主包保持轻量与急救可用性；重库与内核/BPF 能力按需安装，降低默认攻击面与体积，同时保留专业探测深度。
- **影响**：Post-MVP 实现 Adv/C 前须先落地 pack manifest、安装/卸载 IPC、校验与能力矩阵；AI 不得把 MVP 工具改成「点击下载」；不得实现运行时动态链 crate。
- **相关**：[network-probe design §9.7](../modules/network-probe/design.md) · [design-security](../modules/network-probe/design-security.md) · [roadmap](../modules/network-probe/roadmap.md) · [D-016](#d-016--network-probe-独立一级模块与分期设计) · [D-010](#d-010--默认使用-ad-hoc-macos-与-unsigned-windows-包)

## D-016 · Network Probe 独立一级模块与分期设计

- **日期**：2026-07-22
- **状态**：采纳（**MVP 实现已授权**；2026-07-22 用户指令「现在开始 1.0」；**2026-07-22 用户授权 Post Wave 0–5**，Vision Wave 6 另排）
- **决策**：
  1. 新增独立一级 feature `network-probe`（不复用 `dev-toolbox` 子 Tab 作为最终形态）；占位页可先注册以满足文档↔代码对齐。
  2. **不进入 2.0（R00–R10）执行序列**；Network Probe 作为 **2.0 并行旁路的独立 MVP（模块 1.0）** 实现，不得改动 2.0 版本号/发布门禁；与 2.0 争用人力时优先 2.0。
  3. 实现时**首版交付 = MVP A+B**：Local L0–L3 体检（检查项清单与 DNS/IP 对照写死）、站点延迟看板、Advisor、免特权修复、traceroute/MTR、「上不了网」高频诊断，以及基础鉴别工具（本机摘要、默认路由只读、TCP connect、自定义 URL 探测、hosts 快检、防火墙只读、打开系统网络设置）。**2026-07-22：MVP A+B 功能闭环已落地**（见模块 roadmap）；**Post-MVP Wave 0–5（Polish / D-017 packs / 测速·多节点 / 安全 / 发现 / 产品化）已授权开工**；Vision P5–P7 另排。
  4. 带宽测速（librespeed）、Globalping remote、自有 agent、SYN/ARP/抓包/特权 helper、Vision P5–P7 等**必须保留完整设计**；Wave 0–5 实现归属 Post-MVP，Vision 不绑本轮。
  5. 平台：macOS 主路径；Windows 按能力矩阵降级；Linux 不支持（D-014）。
  6. 高危网络修复开放但须**三次确认** + 后端复核；硬红线为不实现主动攻击能力（仅检测/防御）。
  7. 与 `system-settings`/`dev-toolbox` 的 ping 最终共用 `net_probe` 实现；与 `port-manager` 划清「本机占用/Kill」vs「外部探测/指纹」边界。
- **理由**：用户需要急救箱级诊断而非单次 ping；范围若不分期会吞噬 2.0 与安全边界；设计先行可避免实现期范围失控。用户已明确授权开始模块 1.0。
- **影响**：允许按模块 roadmap 进入 `/feature` 实现 MVP；改设计须同步 `docs/modules/network-probe/*`；方向变更回写本条目；仍禁止把 Post-MVP 能力塞进首刀。
- **相关**：[network-probe design](../modules/network-probe/design.md) · [L1 基础](../modules/network-probe/design-basic.md) · [测试](../modules/network-probe/design-test.md) · [安全](../modules/network-probe/design-security.md) · [发现](../modules/network-probe/design-discover.md) · [roadmap](../modules/network-probe/roadmap.md) · [D-017](#d-017--network-probe-可选能力包可插拔高级组件) · [D-014](#d-014--linux-不进入支持矩阵与-cicd)

## D-015 · Command Center 作为可持久化的命令卡片库

- **日期**：2026-07-19
- **状态**：采纳
- **决策**：新增顶层 feature `command-center`，把常用命令/脚本以卡片形式持久化存储并可一键执行。卡片支持四种动作类型：`shell`（普通执行）、`shellAdmin`（经 osascript 提权执行）、`copy`（仅复制到剪贴板，作为速查库）、`open`（打开路径/URL）。卡片数据由 Rust 后端经 `persistence.rs` 原子写入 `dirs::config_dir()/bench/command-center/cards.json`，前端不直接持久化。执行经 `subprocess.rs` 捕获 stdout/stderr 并带超时；提权与删除卡片走 `DestructiveConfirmDialog` 二次确认，执行前明确展示完整命令。
- **理由**：把"记不住、需重复运行、参数长、需提权"的运维/开发命令固化为可复用资产，让 Bench 从工具集合演进为可存储操作的入口；后端持有持久化与执行边界，renderer 只做展示与选择，避免任意命令绕过契约。
- **影响**：新增命令必须同步 `contracts.ts` 与 `commands.rs`；卡片执行不得在组件里直接 `invoke`；跨平台差异由后端 `#[cfg]` 兜底（macOS/Windows 已支持，Linux 返回 `UNSUPPORTED`；Windows 提权进程脱离进程树，无输出且不可终止）。破坏性/提权动作必须二次确认并展示原文命令。
- **相关**：[编码规范 §7 Rust后端](../how-to/coding-standards.md) · [ARCHITECTURE §2](../reference/architecture.md)

## D-014 · Linux 不进入支持矩阵与 CI/CD

- **日期**：2026-07-14
- **状态**：采纳
- **决策**：Bench 只支持 macOS 14+ 与 Windows 11。所有 GitHub Actions runner、Tauri 构建目标、安装包、updater manifest 和发布聚合作业只覆盖这两个平台；通用自动化作业使用 macOS runner，不使用 Linux 作为廉价执行环境。
- **理由**：CI 平台应与正式支持范围一致，避免 Linux 编译通过被误解为产品承诺，也避免后续 AI 持续维护不验收的平台分支。
- **影响**：`.github/workflows/` 由 `pnpm run check:ci-platforms` fail-closed；不得新增 Linux runner、容器、包格式或发布说明。依赖锁文件中的平台可选包属于上游元数据，不代表支持范围。
- **相关**：[2.0 最终路线图](../roadmap/ROADMAP.md) · [CI workflow](../../.github/workflows/ci-build.yml) · [编码规范 §9](../how-to/coding-standards.md#9-测试与门禁)

## D-013 · ROADMAP 是 2.0 唯一执行真理源

- **日期**：2026-07-14
- **状态**：采纳
- **背景**：功能门禁、UX 门禁、发布主题和模块审计重复维护相同任务，状态已经漂移，能力较弱的 AI 无法稳定判断执行顺序。
- **决策**：删除平行发布文档；`ROADMAP.md` 用 R00-R10 维护跨模块依赖、命令、证据、停止条件和人工批准边界。模块 `roadmap.md` 只保留未完成项，`design.md` 只保留长期约束，README 只做入口。
- **理由**：一个任务只能有一个进度 owner。固定输入/输出和停止条件可以减少 AI 自行推断、漏掉真机证据或提前切版本。
- **影响**：不得新增第二份 2.0 总路线图；更新跨模块发布顺序时只改 `ROADMAP.md`，并同步受影响模块 roadmap。
- **相关**：[2.0 最终路线图](../roadmap/ROADMAP.md) · [文档规范](../how-to/coding-standards.md#11-文档)

## D-012 · Account Manager 使用有界同源浏览器状态与逐能力发布

- **日期**：2026-07-14
- **状态**：采纳
- **决策**：Session 只捕获 Station 精确 origin；Web Storage 和 IndexedDB 分别加密并设置 database/store/record/体积/timeout 上限，恢复前验证 origin 与 schema，不兼容值 fail-closed。平台能力由后端 DTO 返回 `supported/partial/unsupported/failed`；未完成真机验收时保持 `partial`。Windows WebView proxy 继续 `unsupported`，桌面登录失败不得回退共享系统浏览器。
- **理由**：限制资源与 origin 可防止跨站污染和内存耗尽；逐能力状态将“已实现”和“已验证”分离。
- **影响**：只有模块 roadmap 对应平台用例全部通过并补行为测试后，单项才能提升为 `supported`。
- **相关**：[Account Manager design](../modules/account-manager/design.md) · [真机验收](../modules/account-manager/roadmap.md#真机验收步骤)

## D-011 · 2.0 保留既有 bundle identifier

- **日期**：2026-07-14
- **状态**：采纳
- **决策**：2.0 继续使用 `com.bench.app`，接受 Tauri 关于 `.app` 后缀的警告。未来改名必须单独设计 Keychain、数据目录、updater 和卸载/重装迁移，并从 1.23.0 真机升级验证。
- **理由**：identifier 是持久化命名空间；兼容既有用户优先于消除构建警告。
- **影响**：后续 AI 不得直接修改 identifier。
- **相关**：[2.0 最终路线图](../roadmap/ROADMAP.md) · [Dev/Prod 共存](../how-to/dev-prod-coexistence.md)

## D-010 · 默认使用 ad-hoc macOS 与 unsigned Windows 包

- **日期**：2026-07-14
- **状态**：采纳
- **决策**：`BENCH_OS_SIGNING_MODE` 默认 `unsigned`：macOS 使用 ad-hoc 签名，Windows 生成 unsigned MSI/NSIS；Release 必须附 `OS-SIGNING-NOTICE.txt` 和 `SHA256SUMS`。Tauri updater 私钥、`.sig`、三目标 manifest 和签名验证继续 fail-closed。取得证书后再切到 `signed`，不改发布脚本主流程。
- **理由**：没有证书时无法制造 OS 信任；明确提示和 updater 独立签名可以保证产物可追溯与应用内更新完整性。
- **影响**：Gatekeeper/Unknown Publisher 提示是已知限制。正式 notarization、Authenticode 和对应信任验收延期，不得伪装为已完成。
- **相关**：[CI workflow](../../.github/workflows/ci-build.yml) · [Updater roadmap](../modules/updater/roadmap.md) · [R05](../roadmap/ROADMAP.md#r05-updater供应链与-rc-流水线)

## D-007 · Account Manager 使用单写者状态与后端授权票据

- **日期**：2026-07-13
- **状态**：采纳
- **决策**：Session 只保留 canonical `SessionRecord`；mutation 由带 revision 和原子持久化的 coordinator 串行提交。外部登录由后端签发并原子消费短期一次性 ticket，callback、候选账号和 credential origin 固化在 ticket 中。
- **理由**：单一真理源消除并发覆盖；后端票据把 renderer 限制为展示/选择层，防止参数替换和重放。
- **影响**：禁止恢复旧双写或接受 renderer 提交最终可信 URL。
- **相关**：[Account Manager design](../modules/account-manager/design.md)

## D-006 · 文档只保留当前真理源与未完成事项

- **日期**：2026-07-13
- **状态**：采纳
- **决策**：roadmap 只保留当前约束、未完成项和验收条件；长期架构/安全边界进入 design 或规范；已完成历史由 Git 保留；无独有信息的专题文档直接删除，不留跳转空壳。
- **理由**：减少多个真理源和过期描述，让能力较弱的 AI 直接找到修改入口和验收条件。
- **影响**：新增文档前必须证明存在独有、长期有效的信息；README 不复制功能清单。
- **相关**：[文档索引](../../README.md) · [编码规范 §11](../how-to/coding-standards.md#11-文档)

## D-005 · 应用清单单一真理源与跨平台能力状态

- **日期**：2026-07-13
- **状态**：采纳
- **决策**：App Manager inventory 是应用清单唯一真理源，输出带 revision 的不可变 snapshot；Quick Launch 只消费 snapshot。启动、定位、升级、卸载 IPC 只接受稳定 ID；平台路径、AUMID、package ID、URL 和校验材料由后端 canonical state 解析。能力使用 `supported/partial/unsupported/failed`；模糊匹配只用于建议，破坏性动作要求 exact evidence。
- **理由**：共享任务唯一 owner 可避免并发覆盖；窄 IPC 建立 renderer 信任边界；显式状态防止失败被伪装为空结果成功。
- **影响**：禁止 Quick Launch 新建扫描流程，禁止 renderer 提交最终执行路径或更新 URL。
- **相关**：[App Manager design](https://github.com/kindred-plugin-market/plugin-market/tree/main/extensions/app-manager/docs/design.md) · [Quick Launch design](https://github.com/kindred-plugin-market/plugin-market/tree/main/extensions/quick-launch/docs/design.md)

## D-004 · AGENTS.md 是逻辑入口，冲突时停止问人

- **日期**：2026-07-06
- **状态**：采纳
- **决策**：所有 AI 工具入口导向 `AGENTS.md`；裁决优先级为 `.cursorrules > AGENTS.md > docs/*.md`。文档未覆盖、规则冲突、危险操作或不理解既有模式时必须停止并询问用户。
- **理由**：工具的物理入口无法统一，但逻辑入口和防呆行为可以统一；猜错的代价高于多问一次。
- **相关**：[AGENTS.md](../../AGENTS.md) · [.cursorrules](../../.cursorrules) · [AI workflows](../how-to/ai-workflows.md)

## T28 · 格式检查升级为 CI 门禁（撤销 D-025 的格式降级）

- **日期**：2026-09-16
- **状态**：采纳（supersede D-025 的「格式类检查降级为警告」分级）
- **背景**：工程化第二阶段收尾时，D-025 将 Prettier / cargo fmt 降级为 `continue-on-error` 警告，理由是 pre-commit 已自动修复入库。但 R08 复核指出：非阻塞让绕过 hooks 的提交（`--no-verify`）与 bot PR 持续引入格式漂移，且规则集 required check 不含格式，等于没有格式门禁。第二阶段末 main 已零漂移（prettier 全绿、rustfmt 无输出），具备改为阻塞的条件。
- **决策**：
  1. `ci-build.yml` 的 `guards` job 内 `Check repository formatting` 与 `Check Rust formatting` 移除 `continue-on-error: true`，并删除对应的 warning 报告步骤；格式失败现在使 job 失败 → 失败 `CI OK (aggregate)` → PR 合并被 required check 阻断。
  2. 本地 `pnpm run verify` 本就含 `format:check` + `format:be`，与 CI 同源；开发者用 `pnpm run format` / `cargo fmt --all` 在提交前自修。
  3. D-025 其余运行时治理（concurrency / timeout / action 供应链 pin / 最小权限）保持不变，仅撤销格式降级部分。
- **理由**：格式门禁是「单次失败即红灯」的低噪信号，避免漂移累积；main 已零漂移，切换无即期成本。
- **影响**：新增 PR 若含格式漂移会被阻断（提示运行 `pnpm run format`）；历史无格式债。
- **相关**：[ci-build.yml](../../.github/workflows/ci-build.yml) · [D-025](#d-025--ci-运行时治理供应链加固与格式类检查降级为警告)

## D-046 · 一仓一插件与四端能力边界

独立插件使用组织模板，仓名为 bench-plugin-<id>，保留已有单仓插件的 ID 和优先权。市场在发布侧发现符合约定的公开仓库，将签名发行资产汇总成现有 registry v1；客户端不扫描 GitHub 或执行仓库源码。没有发布的空仓不产生可安装项。开发联调仅聚合明确选择的本地源，不能改变发布验签策略。

桌面继续使用 Tauri、React 和 manifest v2。下载与转写要求宿主首次提供受控 IPC，外部程序、参数、文件选择及输出边界由宿主管理。现有照片插件复用 photo_triage。移动客户端按同一目录 ID 和版本分发声明式功能卡，仅能选择本机内置的能力，不加载任意远程原生代码或桌面脚本。新能力仍需宿主更新。手机可离线使用已有功能，不以常驻电脑为前提。

## 桌面插件运行环境

市场使用 description.runtime 传递签名声明，声明与插件 ID、版本、用途及固定环境目录标签绑定。主程序仅内置公开的资产摘要和验签公钥。安装、重装、更新均在下载插件前校验必需环境，提交前复查。用户另行确认缺少的运行环境，包授权与插件权限确认相互独立。可选功能独立选择。缺少匹配声明时停止，旧客户端可继续读取说明。

应用数据目录下 runtimes 按组件、版本和内容摘要分隔，runtime-cache 仅复用通过摘要检查的包，runtime-registry 保存签名声明及变更记录。移除组件时检查已装插件的必需引用，将停用内容移入 runtime-retired。旧版本与停用内容占用空间。更换环境目录标签需随主程序发布。现有账号与插件数据不放入环境包。支持 macOS arm64 及 Windows x64，其他架构缺少对应资源时禁止安装依赖它的插件。

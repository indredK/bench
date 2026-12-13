# Bench 开发流程

规范见 [coding-standards.md](./coding-standards.md)，当前优先级见 [ROADMAP.md](../roadmap/ROADMAP.md)。本文件只说明日常执行顺序和仓库特有排障。

## 1. 开始前

1. 在当前主题和模块 `roadmap.md` 中确认未完成项。
2. 读取模块 `README.md`，涉及架构、安全或跨平台时继续读 `design.md`。
3. Account Manager Session、跨平台能力或大范围重构先写短 RFC；System Settings 新键位先按其 `design.md` 验证系统版本、读写和回读。
4. 新 feature 同时创建 `src/features/<id>/` 与 `docs/modules/<id>/{README,roadmap}.md`。

## 2. 实现边界

| 层                         | 职责                                 |
| -------------------------- | ------------------------------------ |
| component/page             | 展示与交互，不直调 Tauri             |
| controller/hook            | 订阅状态、派生数据、effect、重入保护 |
| use-case                   | 业务规则和流程编排                   |
| repository / typed command | IPC、存储和外部适配                  |
| store                      | 状态与简单 setter                    |

文案走 i18n；危险操作使用 `DestructiveConfirmDialog`；长任务提供加载、失败、partial 和取消状态；平台能力通过 `platform/` 边界声明。

Controller 抽取时先确认同文件子组件仍需要哪些 hook/store import。主组件和子组件各自调用 `useTranslation()`；不要透传冻结的 `t`。只迁移真实编排，不创建空的 store/repository。

## 3. 本地验证

```bash
pnpm run lint:fe
pnpm run test:critical
cd src-tauri && cargo clippy -- -D warnings
```

有 Rust 领域改动时补跑相关 `cargo test <module>`；发版前可运行 `pnpm run verify`。验证失败时停止，不通过修改测试规避真实问题。

Rust 改动涉及窗口构建、托盘、系统 API 或外部命令时，额外执行平台兼容自查（coding-standards §7.4）：grep 所用 API 是否单平台专有（如 `title_bar_style` 仅 macOS），确认每个 `#[cfg(target_os)]` 分支在另一目标平台有可编译路径。本机单平台编译通过不等于双平台可用，最终门禁为 CI 的 macOS/Windows 双 runner。

## 4. 文档与提交

- 已实现项从模块 roadmap 移除；新风险写入 `audit-report.md`，方向性取舍写入 `DECISIONS.md`。
- 新增/删除 feature 后运行 `pnpm run check:docs`。
- Commit 使用 Conventional Commits；只 stage 当前逻辑改动，禁止 `git add .`。
- `.husky/pre-commit` 按 staged 文件分流：通用空白/Prettier；文档一致性；前端 i18n、类型、测试和构建；后端 crate、fmt、check、Clippy 和测试。删除文件同样触发所属检查。
- 同一文件有部分暂存时 Hook 会停止；先把该文件整理为一个完整 staged 版本，避免工作区内容掩盖实际 commit。可用 `pnpm run check:precommit` 手动复核。
- i18n 门禁检查中英文 key/类型/插值/plural、动态 key family 和用户可见硬编码；语言自然度、长文本布局和切换语言行为仍由测试与人工验收负责。
- 仅在用户明确要求时提交或推送。

## 5. 发版

- CI 入口：[`ci-build.yml`](../../.github/workflows/ci-build.yml)。
- CI/CD 只允许 macOS 与 Windows runner；`pnpm run check:ci-platforms` 会拒绝 Linux runner、容器和包格式。
- 版本与 `CHANGELOG.md` 由 release-please 根据 Conventional Commits 生成。
- 发布说明只列已实现且已验证的用户变化；未完成平台 smoke 不得写成完整支持。
- 2.0.0 只按[最终路线图](../roadmap/ROADMAP.md)的 R00-R10 执行。当前 OS 包按 D-010 默认 ad-hoc/unsigned，updater minisign 仍为强制；未完成真机项不得写成已验证。

## 6. pnpm 与依赖

- 只使用 pnpm；版本以 `package.json#packageManager` 为准。
- 只保留 `pnpm-lock.yaml`；CI 使用 `pnpm install --frozen-lockfile`。
- 添加/升级依赖后同时提交 `package.json`、lockfile 和必要的 `pnpm-workspace.yaml` 策略变化。
- patch/minor 使用 `pnpm update`；major 升级先查迁移说明，再运行类型、测试和构建验证。
- pnpm 的 `minimumReleaseAge` 会跳过过新的版本；优先等待策略窗口，不要全局关闭供应链保护。

## 7. 常见日志

| 日志                                                                      | 处理                                                                        |
| ------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| `[deep-link] register bench-auth failed (non-fatal): UnsupportedPlatform` | macOS 开发期允许失败，打包后由 `Info.plist` 注册；其他 deep-link 错误需排查 |
| `IMKCFRunLoopWakeUpReliable`                                              | macOS 输入法/WebKit 系统日志，可忽略                                        |
| `npm warn Unknown env config ...`                                         | 项目中混用了 npm；检查 package scripts 和 Tauri build command               |
| `[account_manager] init failed: ...`                                      | 影响 Session 恢复，按 Account Manager design 排查并暴露降级状态             |

## 8. macOS 构建排障

若出现 `window_vibrancy` 重复符号或 bitcode 加载失败，检查 `src-tauri/Cargo.toml` 的 `window-vibrancy` 是否与 Tauri 依赖版本一致，再用 `cargo update -p window-vibrancy` 更新 lockfile。不要长期并存多个不兼容版本。

上游问题：[tauri#15478](https://github.com/tauri-apps/tauri/issues/15478)。

## 9. 质量门禁与工程化基线

取舍见 [decisions.md](../explanation/decisions.md) 的 D-034（生成器接管门禁）、D-035（运行时基线）、D-036（插件验证输入）。

### 9.1 版本基线

| 工具                    | 版本        | 说明                                                                                                                               |
| ----------------------- | ----------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| Node（本机/开发/主 CI） | `26.12.1`   | 来自 [.node-version](../../.node-version)，CI 用 `node-version-file` 读取                                                          |
| Node（最低支持）        | `>=24.15.0` | `engines.node`；CI `node-compat` job 在 24.15.0 上实跑 install / lint:fe / test:fe / build:fe                                      |
| pnpm                    | `12.29.0`   | `packageManager`；lockfileVersion 仍 9.0；`pnpm-workspace.yaml` 的 `allowBuilds.lefthook: false` 必须保留（否则 install 直接失败） |
| Rust                    | `1.98.1`    | CI 在 `dtolnay/rust-toolchain` 上显式传 `toolchain: 1.98.1`，不再跟随 `stable` 浮动                                                |

`pnpm exec tsc --version` 应返回 7.x。构建与类型检查使用 `typescript-native` 别名指向的 TypeScript 7。托管的 i18n 检查仍使用同步语法树 API，`import ts from "typescript"` 通过别名解析到官方 `@typescript/typescript6` 兼容包。验证这两条路径分别运行 `pnpm run build:fe` 和 `pnpm run check:i18n`。Node 类型保持在最低支持的 24.x 分支。

低版本直接运行 bootstrap（`pnpm setup` / `pnpm start`）会得到 `NODE_VERSION_UNSUPPORTED: require >=24.15.0; got …`，而不是模块报错；契约单一来源是 [scripts/lib/node-contract.mjs](../../scripts/lib/node-contract.mjs)。

调试打包用 `pnpm run build:debug`，macOS 只需要应用时可追加 `--bundles app`。仅此脚本加载 `src-tauri/tauri.debug.conf.json`，不生成供分发的更新归档。正式打包继续用 `pnpm run build` 并执行既有私钥签名和发布门禁。两者均先由 Cargo 按锁文件增量构建 bench-host，CI 占位文件不能替代真实二进制。

### 9.2 提交门禁（本地 Hook）

`.husky/pre-commit` → lefthook（`lefthook.yml`）→ 各 `commands` 条目：

1. `changed-paths`（无条件）：删除/重命名会被 lefthook 从文件列表剔除，这里用 NUL 分隔的 git 自发现把对应 scope 的门禁重新触发。
2. `partial-staging`：**在 hook 本体里先于 lefthook** 拒绝部分暂存（lefthook 会 `git stash create`，命令内部看不到未暂存改动）；自动修复命令再各自链一次同一个 guard。
3. `whitespace`、`markdown-links`、`i18n-guards`、`docs-consistency`、`ci-platforms`、`workflow-hygiene`、`rust-cfg-hygiene`、`rust-crates`（按 glob 触发）。
4. 仓库自有条目：`prettier`（stage_fixed）、`node-syntax`、`shell-syntax`、`husky-shell`、`rust-fmt`、`frontend`（lint:fe + test:fe + build:fe）、`backend`（check:be + clippy:be + test:be）。

手工执行：`pnpm run check:precommit`。常见诊断：`PARTIALLY_STAGED_FILE`（stage 整个文件或先 stash）、`NODE_NOT_FOUND` / `LEFTHOOK_NOT_INSTALLED`（安装依赖或修正 PATH）、`HOOKS_NOT_WIRED`（新克隆跑 `pnpm run hooks:install`）。本机额外 PATH 放 `.husky/hooks.env`（已 gitignore，由 hook 自动 source）。

### 9.3 生成器托管文件

`scripts/quality/**`、`.husky/{pre-commit,commit-msg}`、`commitlint.config.js`、`.markdown-link-check.json` 由 [bench-quality-cli](https://github.com/kindred-plugin-market/bench-quality-cli)（profile `tauri-host`）生成；`.bench-quality.json` 记录 profile、features、文件 hash 与托管项。

- 不要手改这些文件（prettier 也已把它们排除）：编辑会让下一次 `update` 报漂移冲突。
- 更新：`node <cli>/bin/index.mjs update --profile tauri-host`（先 `--dry-run` 审阅）；被本地改过的文件需显式 `--accept-drift`，原件会先备份到 `.git/bench-quality-cli/backups/<batchId>/`。
- 排障：`node <cli>/bin/index.mjs doctor --json`；中断批次用 `doctor --recover`。

### 9.4 插件验证

插件源码在市场仓库，宿主侧验证必须显式给输入：

```bash
pnpm run test:extensions -- --market ../kindred-plugin-market/plugin-market/extensions
```

缺输入、目录不存在、缺少市场 runner、零发现、`--id` 未命中、零实测都会非零退出（见 decisions.md D-036）；`--json` 输出 `expected/discovered/tested/skipped/failed`。Bench 入口转交市场仓 runner；测试使用宿主 Vitest，并在宿主 `node_modules` 内创建唯一沙箱。

### 9.5 CI 结构

`.github/workflows/ci-build.yml`：`guards`（格式警告 + lint:fe + rust-crates）、`node-compat`（24.15.0）、`frontend`（test:fe + build:fe）、`rust`（macOS/Windows：cfg → clippy → nextest → build:debug），全部由 `ci-ok` 聚合；`release-build` 挂 `ci-ok`。Action 全部固定到 commit SHA（注释标版本），`pnpm/action-setup` 6.1.1 安装 pnpm 12.29.0，`taiki-e/install-action` 固定 `cargo-nextest@0.9.152` / `cargo-audit@0.23.0` / `cargo-deny@0.22.3`。格式类检查仍是警告（D-025），正确性检查一律阻断。

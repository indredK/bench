# 发布与合并工作流

> 事实来源：`.github/workflows/{ci-build,release-please,security}.yml` 与仓库 ruleset。流程变化时同步改本文。

## 1. 分支与 PR

- `main` 受 ruleset 保护：必须通过 `CI OK (aggregate)`，且 PR 分支要与 `main` 保持最新（落后时 `gh pr merge` 会拒绝）。
- 做法：从 `origin/main` 开 `feat/*` / `fix/*` 分支 → 本地跑门禁 → 推送 → 开 PR → CI 全绿后 `gh pr merge --merge`（本仓历史使用 merge commit）。
- 禁止 `git add .`；禁止在 CI 红灯时合并；`git push` 只在明确要求时执行（见 `.cursorrules` §0/§2）。

## 2. 本地门禁（与 CI 同源）

```bash
pnpm run lint:fe && pnpm run test:fe && pnpm run test:critical
pnpm run check:be-cfg          # 改 Rust 平台分支时必跑
cd src-tauri && cargo fmt --all -- --check && cargo clippy -- -D warnings && cargo test --lib <module>
```

首次编译 Rust 前先 `pnpm run build:bench-host`（生成 `src-tauri/binaries/bench-host-<triple>`，已 gitignore）。

## 3. Dependabot 批处理

严格「必须最新」规则下，逐个合并 N 个依赖 PR 要串行等 N 次 CI（单次约 10–12 分钟）。推荐：

1. 从 `origin/main` 开一个分支，把 CI 通过的 Dependabot 分支依次 `git merge`（`pnpm-lock.yaml` / `package.json` 冲突时：取 `package.json` 手改版本号，再 `pnpm install --lockfile-only` 重算锁文件）。
2. 一次推送、一次 CI、一次合并；被合并的 Dependabot PR 随后手动关闭并注明「已并入 #N」。
3. **major 升级不批量**：`@types/node` 大版本与 `engines.node` 不一致时会让前端构建 / Node 兼容性 job 失败，保持关闭，等运行时升级。

## 4. 安全扫描（`security.yml`）

- `cargo deny` 设 `yanked = "deny"`：依赖被撤回（yanked）时 main 会红。修法：`cd src-tauri && cargo update -p <crate>`，提交 `Cargo.lock`。
- `deny.toml` 里已不再命中的 advisory ignore 会产生 `advisory-not-detected` 警告，可择机清理，但不是失败原因。

## 插件中心发行

宿主 tag 仅发布应用。插件与运行环境使用[本地发行工具](https://github.com/kindred-plugin-market/bench-registry-encrypted/blob/main/README.md)，单独发布签名目录。旧版明文目录和捆绑命令已停用。每次确认远端文件的大小和 SHA-256，再切换入口并通过宿主匿名读回。验收边界见[插件中心路线图](../modules/extension-center/roadmap.md)。

## 5. 发版

1. 合并到 `main` 后，`release-please` 自动维护 **`chore(main): release X.Y.Z`** PR（含 `CHANGELOG.md` 与版本号）。
2. 版本只在需要发布时合并该 PR：合并即打 tag，`ci-build.yml` 的 `Release Build` / `Publish Release` 产出 macOS（ad-hoc）与 Windows（unsigned）包，以及 updater 的 `.sig`、`latest.json`、`SHA256SUMS`。
3. 发布后在 GitHub Releases 页确认：包齐全、`latest.json` 版本正确；再用旧版本的 Bench 跑一次「检查更新 → 下载 → 重启」验收（见 DIRECTION.md Next-1）。
4. 发布说明只写已实现且已验证的用户变化；未验证平台不得写成完整支持。

### 双语发布说明

在传给 `latest.json.notes` 的正文中使用二级标题分隔语言。共享前言置顶，语言内的小标题使用三级或更深。示例仅演示格式。

```markdown
## 中文

### 新功能

- 在账号详情中切换账号和站点信息。

## English

### Features

- Switch between account and station details.
```

支持 `中文`、`简体中文`、`zh`、`zh-CN`、`zh-Hans` 和 `English`、`en`、`en-US`、`en-GB`。其他二级标题开启共享段落。正文由发布者提供，两种语言分别核对版本与平台范围。

## 6. 活动中心仓与已退役分仓（`kindred-plugin-market` 组织）

| 仓库                                 | 状态   | 说明                                                                                 |
| ------------------------------------ | ------ | ------------------------------------------------------------------------------------ |
| `bench-registry-encrypted`           | 活动   | 唯一公开密文中心：公开通用发行脚本、签名频道指针 `channel.json` 与哈希名密文 Release |
| 其余原插件/命令/运行时/模板/工具分仓 | 已退役 | 均已关闭 GitHub Actions 且不再被宿主或发布链路引用；仅保留仓库历史，暂不删除或归档   |

插件、命令、登录规则、运行环境与原生应用的后续修改均在信任 Mac 上的本地目录完成，经本地打包、签名、加密并校验匿名回读后推进 `bench-registry-encrypted` 的 `channel.json`。

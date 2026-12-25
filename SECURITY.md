# Security Policy / 安全策略

## Supported Versions / 支持版本

Security fixes are applied to the `main` branch and released as new `v1.x` versions via GitHub Releases. Please upgrade to the latest release before reporting an issue.

安全修复会合入 `main` 分支并通过 GitHub Releases 发布新的 `v1.x` 版本。上报问题前请先升级到最新版本确认复现。

| Version / 版本 | Supported / 是否支持 |
| -------------- | -------------------- |
| Latest `v1.x`  | Yes / 支持           |
| Earlier `v1.x` | No / 不再单独维护    |

## Reporting a Vulnerability / 漏洞上报方式

**Please do not report security vulnerabilities through public GitHub Issues or Pull Requests.**

**请勿通过公开的 GitHub Issue 或 Pull Request 披露安全漏洞。**

Use GitHub **Private Vulnerability Reporting** to submit a confidential report directly to the maintainers:

请通过 GitHub **Private Vulnerability Reporting（私有漏洞上报）** 直接向维护者私密提交报告：

- https://github.com/indredK/bench/security/advisories/new

When reporting, please include as much of the following as possible:

提交时请尽量附带以下信息：

- Affected version, OS, and architecture (macOS / Windows) / 受影响版本、操作系统与架构
- Reproduction steps or proof of concept / 复现步骤或最小 PoC
- Affected component (host IPC/ACL, extension verification, updater, credential storage, etc.) / 受影响模块
- Potential impact and any suggested remediation / 影响范围与修复建议（如有）

## Scope & Tracked Advisories / 范围与已跟踪公告

- In scope: Bench desktop host (`src/`, `src-tauri/`), IPC and extension ACL boundaries, extension/updater signature verification, local credential storage integration, and release workflows.
- Tracked Rust dependency advisories and risk-acceptance records are maintained in [docs/security/rust-advisories.md](./docs/security/rust-advisories.md).
- Automated checks in this repository include GitHub CodeQL code scanning, Dependabot vulnerability/malware alerts, secret scanning with push protection, and scheduled `cargo audit` / `cargo deny` scans.

# Updater（更新器）

> **完备功能规格** → [product-specs/updater.md](../../reference/product-specs/updater.md)
> **规划功能** → [planned/updater.md](../../roadmap/planned/updater.md)

代码：`src/features/updater/`，UI 入口为 `src/components/common/UpdateDialog.tsx`。

定位：检查并安装 Bench 自身更新（Tauri updater + GitHub Releases `latest.json`）；状态机 `idle -> checking -> available -> downloading -> installing -> readyToRestart`，任一步可进 `error`，错误分类可重试，下载中收起对话框可在后台继续。取消或失败保留更新元数据，重试会重新下载。支持中英文分区的发布说明，格式见[发布流程](../../how-to/release-workflow.md)。`store.ts` 只存状态，`useUpdaterController` 负责编排，`error-classifier.ts` 负责错误分类。

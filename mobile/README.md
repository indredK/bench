# Bench 手机容器

Flutter 工程独立运行，首批提供视频下载、本地转写、照片筛选。桌面现有的其他模块暂未移植。iOS 最低 15.6，Android 最低 API 24。当前版本为本地测试版。

## 插件目录

- 在 Bench 根目录执行 `pnpm run extensions:local`，从相邻市场与独立仓收集已构建的插件，同时生成 assets/catalog.json。桌面开发包只对信任的本地源码使用这个入口。
- 启动和刷新读取 kindred-plugin-market/plugin-market 的 main/mobile.json。读取失败时优先使用上次成功的目录，其次使用安装包内目录。有效空目录会清空已下架的卡片。离线期间无法获知新下架信息。
- 目录只提供 ID、双语名称、版本与 capability。版本对应市场声明。可用能力有 media.download、media.transcribe、photos.review。遇到陌生能力直接忽略，不加载外部代码。增加全新原生能力需要升级应用。

## 本机功能与边界

- 视频分享文本最多识别 30 条，逐条选择下载。抖音和 B 站限公开页提供的完整媒体，视频号需有效分享链接。登录、付费、验证及分离音轨不处理。
- 转写首次需要联网下载 Whisper tiny 模型。用户选择文件后在设备上执行，保持应用在前台，可分享 Markdown。
- 照片通过系统选择器导入。可保留、跳过、撤销和批量分享，离开页面后筛选状态不保留，不删除原图。桌面端目录扫描与 RAW 配对尚未移植。

## 本地验证

在本目录依次运行 `flutter pub get`、`dart analyze lib test`、`flutter test --no-pub`。Android 使用 `flutter build apk --debug --no-pub`，iOS 使用 `flutter build ios --release --no-pub --no-codesign`。本机 Android 构建使用项目内 Gradle 缓存、Maven Central 镜像与已安装的 NDK 28.2.13676358。无签名 iOS 应用不能直接安装到真机。Android 正式发布前须配置发行签名，禁止使用调试签名上架。

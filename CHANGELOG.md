# Changelog

## [1.55.1](https://github.com/indredK/bench/compare/v1.55.0...v1.55.1) (2026-12-27)


### Bug Fixes

* **host:** support multi-webview main window and retry transient v2 fetches ([95c6e16](https://github.com/indredK/bench/commit/95c6e160451b07863f2dc7f926faafa2674ea99a))
* **host:** support multi-webview main window and retry transient v2 fetches ([76343b4](https://github.com/indredK/bench/commit/76343b436dc89f3b1ff77564b257a436438f7604))

## [1.55.0](https://github.com/indredK/bench/compare/v1.54.0...v1.55.0) (2026-12-27)


### Features

* **extension-center:** verify device-bound updates from a single encrypted channel ([3486045](https://github.com/indredK/bench/commit/3486045b21401d3165021c4550cc745b80b4e3a5))
* **extension-center:** verify device-bound updates from a single encrypted channel ([4c6ee5a](https://github.com/indredK/bench/commit/4c6ee5acafbe083ec89c95e5154205c13f6f1edf))


### Bug Fixes

* **extension-center:** align source-switch E2E tests and release docs ([47bde5f](https://github.com/indredK/bench/commit/47bde5f366197fd7a06a5f890e08607229bb22d7))

## [1.54.0](https://github.com/indredK/bench/compare/v1.53.0...v1.54.0) (2026-12-27)


### Features

* **extension-center:** review batch updates and verify installed plugins ([161a8d4](https://github.com/indredK/bench/commit/161a8d42a268cd07774701439e1df824d97a375f))
* **extension-center:** review batch updates and verify installed plugins ([d81c689](https://github.com/indredK/bench/commit/d81c68958ee0ba6f869bdf34cdc71c74ecf4929d))

## [1.53.0](https://github.com/indredK/bench/compare/v1.52.0...v1.53.0) (2026-12-26)


### Features

* **extension-center:** upgrade trust disclosure, diagnostics, storage accounting, and i18n ([af91b65](https://github.com/indredK/bench/commit/af91b6545b196605737ef085dbda5dfb2027e7f8))


### Bug Fixes

* **security:** harden extension_host, account_manager logging & upgrade extension-center ([1a966de](https://github.com/indredK/bench/commit/1a966de0645a737c1dfbdcde2dd09cca622223d4))
* **security:** harden extension_host, account_manager logging, and platform shell helper ([8729fc6](https://github.com/indredK/bench/commit/8729fc69de5ceed635142e3d653095ad03440b42))

## [1.52.0](https://github.com/indredK/bench/compare/v1.51.0...v1.52.0) (2026-12-25)


### Features

* **extension-center:** M1-M5 encrypted v2 registry, lifecycle recovery, and host workflows ([#287](https://github.com/indredK/bench/issues/287)) ([59aeac3](https://github.com/indredK/bench/commit/59aeac35d52f37f524667cb587fc8e2d8696bd6d))


### Bug Fixes

* **ci,security:** fix cache-cleanup, switch to macos-15 runner, add SECURITY.md and fix CodeQL alerts ([#289](https://github.com/indredK/bench/issues/289)) ([c76f8cc](https://github.com/indredK/bench/commit/c76f8ccbd523387d20b6bae9107aa031dc849aef))

## [1.51.0](https://github.com/indredK/bench/compare/v1.50.0...v1.51.0) (2026-12-22)


### Features

* **plugins:** show runtime download progress and switch private sources ([c54e0d5](https://github.com/indredK/bench/commit/c54e0d5f05c7e5701a9586daf4640e5ef6cd9c2e))
* **plugins:** show runtime transfer progress and switch saved private sources ([0dc02dd](https://github.com/indredK/bench/commit/0dc02dd4dcb1f6b8d0b9b44c13fe257c3b0fa13b))

## [1.50.0](https://github.com/indredK/bench/compare/v1.49.2...v1.50.0) (2026-12-22)


### Features

* **desktop:** unify navigation, route macOS settings and switch plugin registries ([c25500a](https://github.com/indredK/bench/commit/c25500ab0b4cf9a8fa0b4e0ae2fbb4c1b3f91c40))
* **desktop:** 统一页内导航、适配 macOS 设置并支持切换插件源 ([4dd4d16](https://github.com/indredK/bench/commit/4dd4d16ce347881813e8e82a9d5de77d3b6172a1))

## [1.49.2](https://github.com/indredK/bench/compare/v1.49.1...v1.49.2) (2026-12-21)


### Bug Fixes

* **extensions:** report embedded plugin verification failures and allow retry ([db69650](https://github.com/indredK/bench/commit/db69650cc18abec3fa6bae8a92b417ff441a93ea))
* **extensions:** report embedded plugin verification failures and allow retry ([50fe4e7](https://github.com/indredK/bench/commit/50fe4e728f7fe38e0c3662df6a5a2b88839310cc))

## [1.49.1](https://github.com/indredK/bench/compare/v1.49.0...v1.49.1) (2026-12-21)


### Bug Fixes

* **extensions:** add runtime install command contract ([14f8226](https://github.com/indredK/bench/commit/14f822657727b39d9fe890d8391b9e52e6b53c9a))
* **extensions:** let plugins install optional runtime assets ([b3f6072](https://github.com/indredK/bench/commit/b3f607276ea63866062ad293eaa53e4b4bed852b))
* **extensions:** let plugins install optional runtime assets ([40ef303](https://github.com/indredK/bench/commit/40ef30368946931c0742e557c4d16b140adf834e))

## [1.49.0](https://github.com/indredK/bench/compare/v1.48.0...v1.49.0) (2026-12-21)


### Features

* **extensions:** provide PyCryptodome and Unicorn runtime assets ([4c3f025](https://github.com/indredK/bench/commit/4c3f0250faa2f05f0b8eaab4ad4ce5ae28901418))
* **extensions:** provide PyCryptodome and Unicorn runtime assets ([c324141](https://github.com/indredK/bench/commit/c32414147b1aea175ae3571e3dfe69cce502649c))

## [1.48.0](https://github.com/indredK/bench/compare/v1.47.2...v1.48.0) (2026-12-21)


### Features

* **extensions:** install versioned shared runtimes before plugin download ([381ff0b](https://github.com/indredK/bench/commit/381ff0bc4f981f70616a896f233e1e945c75ae22))
* **extensions:** provision shared signed runtimes before plugin downloads ([c7b3701](https://github.com/indredK/bench/commit/c7b37014122fda4ef9a415f1c3452ac7b58497d2))


### Bug Fixes

* **extensions:** align runtime IPC and reinstall checks ([df87a13](https://github.com/indredK/bench/commit/df87a130d99a69883a2ea2e14173f11bd0a9f699))

## [1.47.2](https://github.com/indredK/bench/compare/v1.47.1...v1.47.2) (2026-12-21)


### Bug Fixes

* **extensions:** require version-specific runtime disclosure and consent before installation ([df5f01b](https://github.com/indredK/bench/commit/df5f01b10b824b37ab540f76b176efb36015d33b))
* **media:** accept embedded plugin webviews in media commands and pickers ([4fee09c](https://github.com/indredK/bench/commit/4fee09cea98bffc5e73b7965942beb0012990ac7))
* **media:** allow embedded plugins to open media pickers ([6eac896](https://github.com/indredK/bench/commit/6eac896a863dd4c550d27cbaf3a773b25ba1b2b0))

## [1.47.1](https://github.com/indredK/bench/compare/v1.47.0...v1.47.1) (2026-12-20)


### Bug Fixes

* **extensions:** keep host dialogs visible above embedded plugin views ([1eba8a3](https://github.com/indredK/bench/commit/1eba8a30edb4cd93d50665202538a2dce7132e2f))

## [1.47.0](https://github.com/indredK/bench/compare/v1.46.0...v1.47.0) (2026-12-20)


### Features

* **market:** support public and private sources with separate update credentials and release PIN ([8d5893e](https://github.com/indredK/bench/commit/8d5893ef31aa916ccbe4086994732c00cb40aa06))


### Bug Fixes

* **release:** decode Ed header in minisign pubkey verifier ([57e2c76](https://github.com/indredK/bench/commit/57e2c768a78eb00d2732352b92090c681135acde))

## [1.46.0](https://github.com/indredK/bench/compare/v1.45.0...v1.46.0) (2026-12-20)


### Features

* **updater:** support private GitHub repo updates via keychain PAT and fix publish gate ([0e0f613](https://github.com/indredK/bench/commit/0e0f61359635adf69886d025c4abded883815b19))

## [1.45.0](https://github.com/indredK/bench/compare/v1.44.0...v1.45.0) (2026-12-20)


### Features

* add media capabilities and mobile plugin container ([1995250](https://github.com/indredK/bench/commit/1995250bf4ccbe6f5d74452eb20ffaea051cfe56))
* **extension-center:** add in-app command palette, sidecar monitor, and plugin workflow pipe ([2b310da](https://github.com/indredK/bench/commit/2b310da914795e0fe151b408e8cfb8f6960effa0))
* **extension-center:** add private vault PIN/PAT, embedded panel stage, and managed sidecar host ([c8fec26](https://github.com/indredK/bench/commit/c8fec26d6130cb9870cd8ac62b1d1d6df9c32f52))


### Bug Fixes

* **e2e:** mock private vault unlock and upgrade npm & Cargo dependencies ([95b4d03](https://github.com/indredK/bench/commit/95b4d03413f44756b31c85af9cb3bc712a67d1b2))


### Performance Improvements

* **ci:** streamline cloud release pipeline and auto-prune rust cache ([f9a75a0](https://github.com/indredK/bench/commit/f9a75a0c462f3f4bd1bb51a47e412556a2be5882))

## [1.44.0](https://github.com/indredK/bench/compare/v1.43.0...v1.44.0) (2026-12-20)


### Features

* stabilize macOS tray startup and desktop workspace layouts ([adf5633](https://github.com/indredK/bench/commit/adf563342942ac453b919ca497ca37dfa08e35a5))
* 修复 macOS 启动时 Dock 闪现，稳定页面布局并改进插件和命令中心 ([f7c6dfa](https://github.com/indredK/bench/commit/f7c6dfac0c6f9c19475466698f20ed41af8caf01))

## [1.43.0](https://github.com/indredK/bench/compare/v1.42.0...v1.43.0) (2026-12-19)


### Features

* improve extension installs and installed software notifications ([959aee1](https://github.com/indredK/bench/commit/959aee1b9a1a21f73227011d77fa80a442ca8491))
* monitor installed apps and make extension installation recoverable ([1227511](https://github.com/indredK/bench/commit/1227511963f8ac5e6b349c32c0c1f23859ff88fc))

## [1.42.0](https://github.com/indredK/bench/compare/v1.41.0...v1.42.0) (2026-12-13)


### Features

* merge develop for Bench 1.42.0 ([edaa824](https://github.com/indredK/bench/commit/edaa824d718076a6a29284cff2ef9699eb29ae61))
* 新增跨端接入原生应用版本检查功能 ([6f96445](https://github.com/indredK/bench/commit/6f964459ca81ebc02b00e77242ab904b7e8fdce3))

## [1.41.0](https://github.com/indredK/bench/compare/v1.40.0...v1.41.0) (2026-11-03)


### Features

* **ui:** refine compact layouts and custom backgrounds ([9a69c05](https://github.com/indredK/bench/commit/9a69c05e570f5d911fc7b9ebf4bef0f5b9f832df))
* **ui:** 紧凑布局与可自定义背景 ([d14a8b6](https://github.com/indredK/bench/commit/d14a8b687a42893d595117d6c26544ac63715848))
* updater progress, network-probe refactor, batched dependency updates ([4c99128](https://github.com/indredK/bench/commit/4c99128fd95e14df176cf45905e22f98783084d1))
* **updater:** show real download progress and keep updates running in background ([bb682e9](https://github.com/indredK/bench/commit/bb682e9a97743dd0d110d1d2fe098f3480aee7a3))
* 拆分跨端接入模块并重构页面架构 ([31a4df3](https://github.com/indredK/bench/commit/31a4df3c548aa6f668e4335c4a3a7bf1baada36e))


### Bug Fixes

* **deps:** restore pnpm 12 lockfile after batched dependency bumps ([cff0fc0](https://github.com/indredK/bench/commit/cff0fc012d42f41e9122c81e644b8f10aeb3991f))
* **deps:** update yanked async-executor to 1.14.1 ([c7f5006](https://github.com/indredK/bench/commit/c7f50063508b29041101ef91a8aac8af98ecc09b))

## [1.40.0](https://github.com/indredK/bench/compare/v1.39.0...v1.40.0) (2026-10-29)


### Features

* **extension-center:** manage native apps from market ([f33213d](https://github.com/indredK/bench/commit/f33213d314f290fedd04af3983622b767ab1a070))
* **extension-center:** manage native apps from market ([0efea01](https://github.com/indredK/bench/commit/0efea010d9123e295d25f1f29ffae53560bd956a))


### Bug Fixes

* **app-manager:** gate managed app filter on macOS ([c70519e](https://github.com/indredK/bench/commit/c70519eee43e73299e82bc77b648c7e29cf720f1))
* **app-manager:** gate native paths to macOS ([43b196f](https://github.com/indredK/bench/commit/43b196f0edf6a948b75373090b36ba801c897cd1))
* **extension-center:** show unsupported native app targets ([fb4bb3b](https://github.com/indredK/bench/commit/fb4bb3b90f23e30f6a5c0f25d858f32b780563d8))

## [1.39.0](https://github.com/indredK/bench/compare/v1.38.4...v1.39.0) (2026-10-29)


### Features

* install private native Swift toolboxes from App Manager ([#187](https://github.com/indredK/bench/issues/187)) ([2a7b991](https://github.com/indredK/bench/commit/2a7b9914078bc8add174aa758ce8296618520ce4))

## [1.38.4](https://github.com/indredK/bench/compare/v1.38.3...v1.38.4) (2026-10-27)


### Bug Fixes

* **network-probe:** scan IPv6 literals with nmap ([#185](https://github.com/indredK/bench/issues/185)) ([a78a861](https://github.com/indredK/bench/commit/a78a861566fc47ed270e0ae51d8adbbb2da42150))

## [1.38.3](https://github.com/indredK/bench/compare/v1.38.2...v1.38.3) (2026-10-27)


### Bug Fixes

* **frontend:** align React runtime versions ([#184](https://github.com/indredK/bench/issues/184)) ([b66cccb](https://github.com/indredK/bench/commit/b66cccbb46986d29e977dfc7092944da359ecd3a))
* **network-probe:** harden STUN NAT diagnostics ([#107](https://github.com/indredK/bench/issues/107)) ([a008d73](https://github.com/indredK/bench/commit/a008d73b123a4c17f3fdc3dc37013606c15f16f9))

## [1.38.2](https://github.com/indredK/bench/compare/v1.38.1...v1.38.2) (2026-10-26)


### Bug Fixes

* **extension-market:** prevent DNS rebinding and unsafe redirects ([#157](https://github.com/indredK/bench/issues/157)) ([1eb14b8](https://github.com/indredK/bench/commit/1eb14b8c80ae5d04a91b35f9c91a09ca343d0eee))

## [1.38.1](https://github.com/indredK/bench/compare/v1.38.0...v1.38.1) (2026-10-25)


### Bug Fixes

* **network-probe:** localize port scan results ([#131](https://github.com/indredK/bench/issues/131)) ([97193e0](https://github.com/indredK/bench/commit/97193e0f3cd04a9f043b8ef896696fffc4d6ef4d))

## [1.38.0](https://github.com/indredK/bench/compare/v1.37.0...v1.38.0) (2026-10-25)


### Features

* **network-probe:** integrate BasicView panels ([#154](https://github.com/indredK/bench/issues/154)) ([0116228](https://github.com/indredK/bench/commit/01162286cd7b86f7783b23bbd7205ccf711ca3a1))


### Bug Fixes

* **account-manager:** recover first run and secure quick login ([#137](https://github.com/indredK/bench/issues/137)) ([5a669b2](https://github.com/indredK/bench/commit/5a669b28554cd54ba1784660f2a96a889f0cc41c))
* **dev-toolbox:** isolate regex evaluation in a bounded worker ([#104](https://github.com/indredK/bench/issues/104)) ([22856df](https://github.com/indredK/bench/commit/22856df32e01ceff352dbcd127f07effed0ed57e))
* **extension-center:** align supported platform validation ([#136](https://github.com/indredK/bench/issues/136)) ([6a5ff40](https://github.com/indredK/bench/commit/6a5ff404a58fc0b86253677523f25a3e0dc8cbe5))
* harden app inventory and plugin verification ([#140](https://github.com/indredK/bench/issues/140)) ([f6c7bf8](https://github.com/indredK/bench/commit/f6c7bf8318e352183d8adc354746a68f05b4be8b))
* **macos:** use AppKit scroll elasticity selectors ([#156](https://github.com/indredK/bench/issues/156)) ([ee131af](https://github.com/indredK/bench/commit/ee131af5687f5c496cadb908af29403f349bad43))
* **network-probe:** handle Globalping DNS status and deadlines ([#130](https://github.com/indredK/bench/issues/130)) ([7a6c53f](https://github.com/indredK/bench/commit/7a6c53f2f5582934df79940fc3de60e9bb01a857))
* **network-probe:** route IP RDAP queries correctly ([#141](https://github.com/indredK/bench/issues/141)) ([6627ff2](https://github.com/indredK/bench/commit/6627ff2b74c46c298337d1193e780576841a5281))
* **updater:** reject downgrade installs ([#153](https://github.com/indredK/bench/issues/153)) ([c1c2cca](https://github.com/indredK/bench/commit/c1c2cca1a59205094ff7336969d5bca5610314d9))

## [1.37.0](https://github.com/indredK/bench/compare/v1.36.0...v1.37.0) (2026-09-22)


### Features

* **account-manager, browser-ext:** 新增 Chrome 本地 Cookie 导入与扩展交互优化 ([38c06ab](https://github.com/indredK/bench/commit/38c06ab855b8b28342016140a97ccabbb07f3500))

## [1.36.0](https://github.com/indredK/bench/compare/v1.35.2...v1.36.0) (2026-09-18)


### Features

* **account-manager:** make keychain unlock explicit instead of on page open ([63e0e44](https://github.com/indredK/bench/commit/63e0e441acc04393b1a0d40a2e67b2b6ca881b74))
* **douyin-assets:** add P1 capability face, capture bridge and companion v0.9.0 ([9d0f76e](https://github.com/indredK/bench/commit/9d0f76e71cc757717935624cd44b722f261479aa))
* **macos:** launch straight to tray for every start mode ([1d03667](https://github.com/indredK/bench/commit/1d03667c48968fb209c3bf694f3e16c068c8fce3))


### Bug Fixes

* **account-manager:** defer macOS keychain prompt until credentials are first used ([2a14011](https://github.com/indredK/bench/commit/2a14011ac0ab77b256f8610c4b57e4ea9448c4c6))
* **extensions:** give build/sync/stage an explicit market source resolver ([0def802](https://github.com/indredK/bench/commit/0def802920239cb236ea1ca069551799957454b7))

## [1.35.2](https://github.com/indredK/bench/compare/v1.35.1...v1.35.2) (2026-09-16)


### Bug Fixes

* **a11y:** restore settings trigger focus ([5cc9c90](https://github.com/indredK/bench/commit/5cc9c903dba55c96df2bf1ec86f622e92187a4ea))
* **ci:** let verified release dry-runs succeed ([#83](https://github.com/indredK/bench/issues/83)) ([12618d7](https://github.com/indredK/bench/commit/12618d75e9838b6b7c95bfe3bfc6b87d33757b7e))
* **ci:** require every gate on every pull request ([#84](https://github.com/indredK/bench/issues/84)) ([fc8e73e](https://github.com/indredK/bench/commit/fc8e73e591df9228feaed381fc5bd23982f3324d))
* **ci:** stabilize critical browser checks ([9612af1](https://github.com/indredK/bench/commit/9612af12802b639be4dbb5fa25c21811cbbaf17e))

## [1.35.1](https://github.com/indredK/bench/compare/v1.35.0...v1.35.1) (2026-09-15)


### Bug Fixes

* **ci:** install release targets for pinned rust toolchain ([332a3ab](https://github.com/indredK/bench/commit/332a3abbe609772b8dd903beb052b534ba6705f8))

## [1.35.0](https://github.com/indredK/bench/compare/v1.34.0...v1.35.0) (2026-09-14)


### Features

* **extension:** 新增 ext_capabilities 能力面自助发现 ([3a9be6e](https://github.com/indredK/bench/commit/3a9be6ef20d97b3ad88b176446ae849b616aba02))
* **tauri:** expose explicit market verification inputs ([48c1921](https://github.com/indredK/bench/commit/48c1921ff3383749c97a1212adcae31f1306a716))


### Bug Fixes

* **ci:** install pnpm standalone to unbreak windows job ([945dc48](https://github.com/indredK/bench/commit/945dc48afaae1280a6b5a108845884622edf5d1b))
* **deps:** bump rustls to 0.23.45 for RUSTSEC-2026-0285 ([787b85d](https://github.com/indredK/bench/commit/787b85d655aa4d7ae353985a770654f78e4cc8dc))
* **docs:** point plugin doc links to github instead of cross-repo paths ([053897a](https://github.com/indredK/bench/commit/053897a8983dbc4a8fd2494dd30658c9b40863a6))
* **tauri:** commit the manifest counterparts of the DEP-08 migrations ([1003f48](https://github.com/indredK/bench/commit/1003f484e22ec81846794ca191b70796868f53d4))
* **tauri:** make the markdown link gate fail closed ([990b6a8](https://github.com/indredK/bench/commit/990b6a80d7b2a9a68082f1e203b979649701d73a))
* **tauri:** protect staged changes in quality hooks ([d9a015b](https://github.com/indredK/bench/commit/d9a015b8419f362d43729c558573562b98fdf420))

## [1.34.0](https://github.com/indredK/bench/compare/v1.33.0...v1.34.0) (2026-09-13)


### Features

* **extension:** 支持 description 字段并扩展能力面 ([541adff](https://github.com/indredK/bench/commit/541adff7de2867540421633116e3df05d159bf81))

## [1.33.0](https://github.com/indredK/bench/compare/v1.32.0...v1.33.0) (2026-09-13)


### Features

* **account_manager:** add workbuddy.cn login rule, fix origin matching issues ([21cfe41](https://github.com/indredK/bench/commit/21cfe410d6af2eb6c0f59f3ab500c8c2a03c95ce))
* **account-manager:** 出向注入自动补采 Bench 内置登录态并支持同步到日常浏览器 ([083aaee](https://github.com/indredK/bench/commit/083aaee772bb7ba7a8f5b21b9c544e09df8de2da))
* **account-manager:** 同步到日常浏览器改为自动注入并全量同步 ([7f98061](https://github.com/indredK/bench/commit/7f98061c7316d733b80632dc42aca34d60c676d2))
* **account-manager:** 实现登录指纹采集与确认 ([c033917](https://github.com/indredK/bench/commit/c033917419171f7d93dbac14504dc5bf70046efa))
* **account-manager:** 支持登录指纹明细与启动重试 ([808452c](https://github.com/indredK/bench/commit/808452c0ac6b93434e481ee9979f8a9d1867cff0))
* **account-manager:** 新增登录规则包分发与判定集成 ([ed5b80c](https://github.com/indredK/bench/commit/ed5b80c82dd34201942b689b0461cd45de29f4fc))
* **account-manager:** 添加账号快照导出功能 ([03b1626](https://github.com/indredK/bench/commit/03b1626b92cecc01fa76e2db4acb8fde516198e6))
* **account-manager:** 规则包升级为双层体系并新增更新登录逻辑弹窗 ([c3f8650](https://github.com/indredK/bench/commit/c3f865028c52e72b6cd2375f611c3160f82accb2))
* **account-manager:** 账号状态来源标注支持指纹缺失判定 ([80b8696](https://github.com/indredK/bench/commit/80b869660a8c3cdc5b066ca52d260fe9efb212ab))
* **browser-extension:** 支持 IndexedDB 注入与 UA 覆写 ([e6d27b5](https://github.com/indredK/bench/commit/e6d27b543f781970e09bb87bec2b251785b35913))
* **extension:** 扩展通道支持 Web Storage 与 IndexedDB ([60d1eb9](https://github.com/indredK/bench/commit/60d1eb9d2450211c476ef91bc8a13624cd69f328))
* **extension:** 支持注入 Cookie 与 Web Storage ([2a112bd](https://github.com/indredK/bench/commit/2a112bd27a2edfbd562bcfc6b1f9b1cc60170d6a))
* 扩展登录态导入功能与站点账号管理优化 ([e5da450](https://github.com/indredK/bench/commit/e5da45027a76de4b358ca45c08b862270e7800e4))


### Bug Fixes

* **account-manager:** 修复指纹判定误判并优化采样交互 ([7c513e2](https://github.com/indredK/bench/commit/7c513e231c77274f3419d00a939ee0c996bf5546))
* **account-manager:** 出向同步前对陈旧会话自动补采 ([2ae2f9c](https://github.com/indredK/bench/commit/2ae2f9cf6ac8cd24587f3a37e1bbc88bb56dc8a1))
* **account-manager:** 废弃登录页检测改为指纹值形态匹配 ([ee3e043](https://github.com/indredK/bench/commit/ee3e043a8cbf5bfa0b402cba675d083fc77ce944))
* **account-manager:** 补采时先捕获真实凭证再判定登录态 ([585ccc3](https://github.com/indredK/bench/commit/585ccc3f3162b5a3df9997519444e156bc3b50c7))
* **browser-ext:** 导出扩展至桌面 bench-companion 文件夹 ([4d1a039](https://github.com/indredK/bench/commit/4d1a039cf6df3bb18ce21a37d6efd1e543c071c9))
* **proxy:** 仅将 loopback 或自定义 scheme 视为回调 ([fa14afe](https://github.com/indredK/bench/commit/fa14afe1353f7a005664729406476a1cd09fe19a))
* **session:** 修复域级 cookie 丢失导致登录误判 ([e432db9](https://github.com/indredK/bench/commit/e432db90a7d0a71cb15ff2fb8c0bf7bc7357aca8))

## [1.32.0](https://github.com/indredK/bench/compare/v1.31.0...v1.32.0) (2026-09-09)


### Features

* **account-manager:** 实现会话保活与账号日志 ([df1966d](https://github.com/indredK/bench/commit/df1966dd9b712509391fceb7a911c50ef7bfc1e4))

## [1.31.0](https://github.com/indredK/bench/compare/v1.30.0...v1.31.0) (2026-09-09)


### Features

* **bench-host:** 添加 bench-host sidecar 构建脚本与能力内核 ([16450a0](https://github.com/indredK/bench/commit/16450a0ec1c737001d73dfbd95c6f3166cf20e62))
* **command-center:** 添加命令市场 ([9c161dc](https://github.com/indredK/bench/commit/9c161dcdef843de98816e4ad1080ded4390d9b6c))
* **extension-host:** 完成 P3.2-P4 插件化安全与市场闭环 ([70f1423](https://github.com/indredK/bench/commit/70f14231f4795e5b0fea9595699ebfb7f4ae325a))
* **extension-host:** 实现 P3.1 包完整性安全地基 ([5e0849e](https://github.com/indredK/bench/commit/5e0849e5c45dfed23e35cfc2d8764ced144bf0a7))
* **extension-host:** 插件卸载、引擎兼容校验与签名验证 ([6618748](https://github.com/indredK/bench/commit/6618748586a4db71054a25766138ca9f04a61517))
* **extension:** 新增插件中心与 photo-triage 插件骨架 ([6a188ec](https://github.com/indredK/bench/commit/6a188ec8c089a3c8953c2d9fb00a9dd82ad630e3))
* **market:** 内置官方默认源并优化市场打包与校验 ([a877f71](https://github.com/indredK/bench/commit/a877f714bf3ea7d63536f7f0b1d923c277118b75))


### Bug Fixes

* **build:** create bundled-extension resource dir in build script ([a22ebcf](https://github.com/indredK/bench/commit/a22ebcf89102d21982092b12563682ae2f4ac2f9))
* **ci:** normalize rust cfg-hygiene paths to POSIX across platforms ([28731be](https://github.com/indredK/bench/commit/28731bedb7d5042180b10599c06def2f841f52d0))
* **ci:** run windows .cmd hooks via shell in pre-commit guard ([b634beb](https://github.com/indredK/bench/commit/b634beb374661d9bf00814c49d11ddf81381a627))
* **ci:** satisfy prettier format:check (macOS verify was red) ([d87a034](https://github.com/indredK/bench/commit/d87a034ab8a5660b7749b49650c19e49593aa4e9))
* **extension-market:** official registry base is a directory URL ([70e251f](https://github.com/indredK/bench/commit/70e251f2e2d9b1bd911e6f300e1caec66b65271f))
* **extensions:** 修复插件 i18n 双重嵌套与别名顺序 ([ae3a8cb](https://github.com/indredK/bench/commit/ae3a8cbe4dd6940bbafb32a0641bbf6826f33c6d))
* **terminology:** 修复 Windows 平台无法获取数据目录的问题 ([99b9f54](https://github.com/indredK/bench/commit/99b9f5414d0dc7cf8e93c9040c3c43de2d19185d))
* **test:** assets 拒绝用例按平台分化断言 ([4766712](https://github.com/indredK/bench/commit/476671247e72cc6e7a8850d2067267ab40a0cf5c))

## [1.30.0](https://github.com/indredK/bench/compare/v1.29.0...v1.30.0) (2026-09-06)


### Features

* **photo-triage:** add reselect album function ([31250c2](https://github.com/indredK/bench/commit/31250c288571c3e8d57229659943aeb930f8be91))

## [1.29.0](https://github.com/indredK/bench/compare/v1.28.0...v1.29.0) (2026-09-05)


### Features

* **app-manager, quick-launch:** add app inventory snapshot restore functionality ([44edf42](https://github.com/indredK/bench/commit/44edf42d8b018cf3cd475b2e88cc6b1c25f26b92))
* **app-manager,updater,a11y,persistence:** GAP-TO-2.0 A2/A3/A4/A5/E 批次收口 ([1c02a55](https://github.com/indredK/bench/commit/1c02a55a77d0cb2f80b5265e6b9bc99573ce7164))
* **diagrams:** add local architecture diagram docs service and specs ([bfdc102](https://github.com/indredK/bench/commit/bfdc102aab2a1bf957e8fc4ef8e5e9758db748c9))
* **photo-triage,docs:** 拖拽跟随图修复与 16 模块 planned/product-specs 文档落库 ([9d0b733](https://github.com/indredK/bench/commit/9d0b733007fea3abf4f4dfd7aafb8b3d407c4341))
* **photo-triage:** 实现照片筛选旁路模块，完成全功能落地 ([ed9dbd2](https://github.com/indredK/bench/commit/ed9dbd2ab6153f30f2796f66f313ef5831a41070))
* **pre-commit:** add rust cfg hygiene auto-fix in pre-commit hook ([bf7db1e](https://github.com/indredK/bench/commit/bf7db1eedec0207abe59ef1ea585acd879124ff0))

## [1.28.0](https://github.com/indredK/bench/compare/v1.27.0...v1.28.0) (2026-08-25)


### Features

* **network-probe:** ComingSoon 面板标注「规划中」状态 ([31aa8f6](https://github.com/indredK/bench/commit/31aa8f6bcb3baa12fc34508c432174754ee1978b))


### Bug Fixes

* **port-manager:** 修复根路径与 quick-launch 默认重定向冲突 ([9aae2fd](https://github.com/indredK/bench/commit/9aae2fd168ed91d6440d60512fab82bd11ca4170))

## [1.27.0](https://github.com/indredK/bench/compare/v1.26.0...v1.27.0) (2026-08-04)


### Features

* **command-center:** 新增命令中心与网络诊断功能 ([50c6b95](https://github.com/indredK/bench/commit/50c6b95719b3820d89c3a697806500781a912ffc))
* **splash:** 添加登录项启动检测功能 ([c092dc7](https://github.com/indredK/bench/commit/c092dc7c4cc8b0c1cd39631eff4b57c3a6d48295))


### Bug Fixes

* **app:** 修复应用退出和托盘窗口显示问题 ([2afd7f3](https://github.com/indredK/bench/commit/2afd7f3bad421628208a049ccc0c93db198f2e97))
* **rust:** 修复 Rust 代码中的平台兼容性问题 ([9402128](https://github.com/indredK/bench/commit/940212844d5ae656a4e83f804dc29a752ce4c7ce))

## [1.26.0](https://github.com/indredK/bench/compare/v1.25.1...v1.26.0) (2026-07-22)


### Features

* **net-probe:** 识别 DNS Fake-IP 并修复 VPN 隧道误报 ([4fedc5e](https://github.com/indredK/bench/commit/4fedc5e92ecd2c8d2a7246b6dea59441f77f2295))
* **network-probe:** 实现 MVP A+B 功能闭环 ([ba12bb0](https://github.com/indredK/bench/commit/ba12bb0e49afc10f0c1df72d2e8bc45b92ce8d08))
* **network-probe:** 实现 Post-MVP Wave 0–5 后端与文档更新 ([c6f242a](https://github.com/indredK/bench/commit/c6f242a62e5db85ef08cdd8e3c1eed37c71a18f3))
* **network-probe:** 将站点延迟提升为独立L1并新增有界吞吐测量 ([c79f4b0](https://github.com/indredK/bench/commit/c79f4b0518dbc449a1f22a279c8dd0a5dccde023))
* **network-probe:** 添加官网探测包及重构面板布局 ([7162b09](https://github.com/indredK/bench/commit/7162b09c61ef5cc5b02e1cfb37fecdb9aa6f9fda))


### Bug Fixes

* **network-probe:** 修复 Windows clippy 对 macOS 专用辅助函数的未使用告警 ([3dfea1e](https://github.com/indredK/bench/commit/3dfea1ed9a5f2861b2b25f3edb39fe5b38ffb543))
* **network-probe:** 修复 Windows clippy 未使用导入与死代码 ([e27b45a](https://github.com/indredK/bench/commit/e27b45a07fc179bafebc656fb4c30834da789977))

## [1.25.1](https://github.com/indredK/bench/compare/v1.25.0...v1.25.1) (2026-07-21)


### Bug Fixes

* **updater:** 防止下载进度显示 NaN ([5ebf819](https://github.com/indredK/bench/commit/5ebf8197a861af216381af7f1e70aa7aaebe5ebd))

## [1.25.0](https://github.com/indredK/bench/compare/v1.24.4...v1.25.0) (2026-07-20)


### Features

* **command-center:** 新增命令中心后端与文档 ([9cbdb69](https://github.com/indredK/bench/commit/9cbdb69d2ad2a637521f782cd2d0200b450fdb60))
* **command-center:** 添加 Windows 平台支持 ([71c8634](https://github.com/indredK/bench/commit/71c863494e9ad9e4a2d6d06ffe84fb94e38e79f3))

## [1.24.4](https://github.com/indredK/bench/compare/v1.24.3...v1.24.4) (2026-07-14)


### Bug Fixes

* **ci:** avoid empty APPLE_SIGNING_IDENTITY overriding ad-hoc macOS sign ([5cfb324](https://github.com/indredK/bench/commit/5cfb324be520964fab21b0b10414f37d6a72657b))
* **release:** trigger release-please after macOS ad-hoc signing fix ([2516905](https://github.com/indredK/bench/commit/251690504d06b8f926e536f9f3deb25d7b29e24f))

## [1.24.3](https://github.com/indredK/bench/compare/v1.24.2...v1.24.3) (2026-07-14)


### Bug Fixes

* **ci:** align release signing with v1.23.0 and ignore release files in Prettier ([bc92f15](https://github.com/indredK/bench/commit/bc92f15fbe85336673078503727fb4465aee4e49))
* **release:** trigger release-please after CI signing and format fixes ([bbe5d24](https://github.com/indredK/bench/commit/bbe5d24a7c8d99b21ec8d3b66c6f8f9bcd2fd089))

## [1.24.2](https://github.com/indredK/bench/compare/v1.24.1...v1.24.2) (2026-07-14)

### Bug Fixes

- **release:** format release artifacts and auto-format in release-please ([b8afd31](https://github.com/indredK/bench/commit/b8afd31735cd978baeaeff1283aa756538381746))

## [1.24.1](https://github.com/indredK/bench/compare/v1.24.0...v1.24.1) (2026-07-14)

### Bug Fixes

- **macos:** 移除非macOS平台的冗余空实现 ([9ed2f93](https://github.com/indredK/bench/commit/9ed2f93150df76c6cfbb194bba2bf2cdc36f3e60))
- **release:** trigger release-please after formatting gate fix ([a8e9347](https://github.com/indredK/bench/commit/a8e934751573d1a8887ad8ea6cfa7305e5a14202))

## [1.24.0](https://github.com/indredK/bench/compare/v1.23.0...v1.24.0) (2026-07-14)

### Features

- **account-manager:** 实现账号管理器全平台能力与同源会话隔离 ([e44ecbe](https://github.com/indredK/bench/commit/e44ecbed0feaf55b3088b63e8776fd87e1f726bb))
- **app-manager:** 拆分筛选面板状态并优化更新视图 ([daefb89](https://github.com/indredK/bench/commit/daefb89f5ad35a0fe2f63b1f70e860e7abcb64dd))
- **quick-launch:** 优化卡片动画与无障碍体验 ([b6617eb](https://github.com/indredK/bench/commit/b6617ebc16db8787503b18894858d94028737b18))
- **scroll:** 禁用 macOS 橡皮筋并统一可滚动区域组件 ([173b358](https://github.com/indredK/bench/commit/173b35846b46918a830674899add343030d48abb))
- **system-settings:** 缓存已加载区块避免重复请求 ([5a4adc4](https://github.com/indredK/bench/commit/5a4adc496eac24a5e1a85e5d3da0f8b86cc485c8))

### Bug Fixes

- add missing translation entries for zh and en locales ([4b2b65d](https://github.com/indredK/bench/commit/4b2b65d15722cad7a57f3533a297ad05a1a91119))
- **persistence:** 备份文件时重试权限被拒错误 ([3d746bb](https://github.com/indredK/bench/commit/3d746bb072e613991f681435a075ce2bde82b30d))
- **subprocess/persistence/clean-space:** 修复Windows CI下的权限错误问题 ([1743476](https://github.com/indredK/bench/commit/1743476d8d7aa6a6d2bc57c2ee06c3e1f1a960fe))
- **ui:** 修复滚动布局塌陷与设置加载状态显示 ([0ecac81](https://github.com/indredK/bench/commit/0ecac8173d6cfa86196bc1726e79bdc51ec4e054))

## [1.23.0](https://github.com/indredK/bench/compare/v1.22.0...v1.23.0) (2026-07-13)

### Features

- **scripts:** 添加安全依赖升级脚本 ([b029457](https://github.com/indredK/bench/commit/b02945788a2932011daa39fe068a2e70ac3daf4d))
- 新增多导航布局支持，重构布局系统 ([d4f1f42](https://github.com/indredK/bench/commit/d4f1f42f3d7c1b28e63d7eb2240ae73fc8993c93))
- 新增存储空间清理模块，重构开发清理模块结构 ([2538f2a](https://github.com/indredK/bench/commit/2538f2a09873f7ba128a346b7ff14535fbf3b76e))

## [1.22.0](https://github.com/indredK/bench/compare/v1.21.0...v1.22.0) (2026-07-06)

### Features

- **dev-cleaner:** 添加扫描失败页面级错误态 ([7c60582](https://github.com/indredK/bench/commit/7c6058282d3424dedcc3552b11d83d6d744bddaa))
- **ui:** 新增通用 FeatureErrorBoundary 并接入 hardware/system-settings ([ad5d2cd](https://github.com/indredK/bench/commit/ad5d2cd0d17524c53a6f947faf5738803a48b51a))

### Bug Fixes

- 5项强制违规修复 — Zustand selector / confirm dialog / toast / 事件清理 ([a801c95](https://github.com/indredK/bench/commit/a801c9532bab4fb66c9b3e31a226bcd980a2a59e))
- Phase 4 remaining items — store selector, reentry guard, audit report ([ed46ef1](https://github.com/indredK/bench/commit/ed46ef1c17c05ec137c9340da3159ed7bc296d79))
- **rust:** types.rs separation and Mutex poison recovery ([04a7c4d](https://github.com/indredK/bench/commit/04a7c4d29370e4df2d20c215afd0242d1e018fce))
- **system-settings:** AppAuthorizeSection platform boundary violations ([62cfc73](https://github.com/indredK/bench/commit/62cfc7347914fe3258b70662a131dbe912c2f17c))
- **system-settings:** 修复激活标签页状态未正确读取的问题 ([9009306](https://github.com/indredK/bench/commit/90093066e6101a0d96d833d25a495b7e8b75da4e))
- **terminology,account-manager:** add handleSave re-entrancy guard & fix hardcoded i18n placeholders ([0da0a57](https://github.com/indredK/bench/commit/0da0a574898af3c1b5216b07020e5b2d7aaf6547))
- **ui:** CloseBehaviorDialog .join(' ') → cn() ([d01921a](https://github.com/indredK/bench/commit/d01921a189d90d3a1b3fe08b3188519d90c8289f))
- **ui:** CloseBehaviorDialog radio-card button style fix ([5a547a5](https://github.com/indredK/bench/commit/5a547a59bd3477eb4f3324a657cb4b8a3603f213))
- **updater,dev-cleaner:** add re-entrancy guards to async handlers ([70c4a4d](https://github.com/indredK/bench/commit/70c4a4d99c23fee81621869712555b93ed745ede))

### Performance Improvements

- **terminology:** 术语卡片网格使用 VirtualGridView 虚拟化 ([78a5f63](https://github.com/indredK/bench/commit/78a5f63888ab0d28bbccc90d6fd6cf2324f52eca))

## [1.21.0](https://github.com/indredK/bench/compare/v1.20.2...v1.21.0) (2026-07-05)

### Features

- **app-manager:** 新增 macOS 应用隔离授权功能 ([9b30a01](https://github.com/indredK/bench/commit/9b30a01f0a9091c10a16712c2f5514a92108d320))
- **system-settings:** 新增应用隔离授权设置页面 ([50763b4](https://github.com/indredK/bench/commit/50763b4d3bd1ed2138799641ea21e3e9a44be1df))

## [1.20.2](https://github.com/indredK/bench/compare/v1.20.1...v1.20.2) (2026-07-05)

### Bug Fixes

- **github workflows:** 移除冗余的pnpm配置步骤 ([d7fa01d](https://github.com/indredK/bench/commit/d7fa01d34dc976619356bdca5899c5e06ae98466))

## [1.20.1](https://github.com/indredK/bench/compare/v1.20.0...v1.20.1) (2026-07-05)

### Bug Fixes

- **build:** window-vibrancy 0.6 修复 macOS release 编译 ([eb4fba6](https://github.com/indredK/bench/commit/eb4fba6758e8921f6a1c0860cdffd36778c0bf3a))

## [1.20.0](https://github.com/indredK/bench/compare/v1.19.0...v1.20.0) (2026-07-05)

### Features

- **a11y:** add useReducedMotion degradation for transform animations ([8b62185](https://github.com/indredK/bench/commit/8b621850df4e817d46d73cfc9cd7ce9ae24bc9f3))

### Bug Fixes

- **deps:** ignore yanked num-bigint 0.4.7 in deny.toml ([d9d5247](https://github.com/indredK/bench/commit/d9d5247967101617ab1c6663afab8e3e627d4185))
- **deps:** upgrade window-vibrancy 0.6→0.7.1, @clack/prompts 1.6→1.7, shadcn 4.12→4.13 ([5abcd2e](https://github.com/indredK/bench/commit/5abcd2ea4acaf1b1eb724701cb215b3292d96ea0))

## [1.19.0](https://github.com/indredK/bench/compare/v1.18.1...v1.19.0) (2026-07-04)

### Features

- 添加窗口关闭行为偏好设置 ([4b42805](https://github.com/indredK/bench/commit/4b42805f88acb1279f55c7da43f40ef3ac59faf0))

### Bug Fixes

- **account_manager:** IPC 路径三处 .expect() 改为 ? 传播错误 ([f66820c](https://github.com/indredK/bench/commit/f66820c941a905b91b54f37b6b86771a5eb16d17))
- **account-manager:** 修复 controller useCallback 整 store 依赖违规 ([55998e3](https://github.com/indredK/bench/commit/55998e3b2015b11ebe38a63581fae3698284d24f))
- **app-manager:** 改用 getErrorMessage 替代 String(error) 散装判断 ([3ffed1e](https://github.com/indredK/bench/commit/3ffed1e6a205d227ac5e0e12d8615d876b912a63))
- **dev-cleaner:** 引入 RiskLevel 枚举并修复 cn() 与错误解析违规 ([32bb40d](https://github.com/indredK/bench/commit/32bb40d94d2c84197e00e54bd258a2c2423a331c))
- **dev-toolbox:** 子页改 lazy import + cn() 修复 ([f44bc3a](https://github.com/indredK/bench/commit/f44bc3aac295947b5da9c254be93b521e7fb999d))
- **docs:** 审计后文档清理与规范沉淀 ([22295dc](https://github.com/indredK/bench/commit/22295dc0539e371b574c86963288252047fb60d0))
- **features:** 调整组件/hook/服务层文件位置符合目录规范 ([90a3e21](https://github.com/indredK/bench/commit/90a3e218acb62ded00c3b3b42f10f4304da8a1c9))
- **ipc:** 移除重复的 restartApp 包装，统一使用 restartAfterUpdate ([019571a](https://github.com/indredK/bench/commit/019571ac04027a8ece1be6eaadf3443cca486a29))
- **macos:** 修复登录项管理逻辑，支持路径匹配和开发环境适配 ([e7681bf](https://github.com/indredK/bench/commit/e7681bf0f46f8b07cae7fe943684cb1c90787bc6))
- **quick-launch:** 替换硬编码中文为 i18n 并改用 cn() 拼接类名 ([4a4ead6](https://github.com/indredK/bench/commit/4a4ead66fa2110feb3f4cab5e8e35eba473c7c1d))
- **system-settings:** 6 个 section 组件改为精细 selector 订阅 ([49cdfcb](https://github.com/indredK/bench/commit/49cdfcb0454c4f12435c0c397451d4f35e962d31))
- **system-settings:** 修复 store deps 与 cn() 违规 ([cecbdac](https://github.com/indredK/bench/commit/cecbdac479f3ee7f9eb59514b889481832ea85f4))
- **updater:** 改用统一 getErrorMessage 替代散装错误判断 ([18ae53c](https://github.com/indredK/bench/commit/18ae53cabb3a81efecf0c6170755d6333c75c2df))
- 批量修复 cn() 类名拼接违规 ([702fea9](https://github.com/indredK/bench/commit/702fea90ba201a142f8d52fea167fb0d8ff86522))

## [1.18.1](https://github.com/indredK/bench/compare/v1.18.0...v1.18.1) (2026-07-04)

### Bug Fixes

- **src-tauri/docs:** 修复window-vibrancy版本冲突导致的macOS编译问题 ([eddbb9f](https://github.com/indredK/bench/commit/eddbb9fa2b36b7ff0b2fa0edb6cf437779c77e2f))

## [1.18.0](https://github.com/indredK/bench/compare/v1.17.3...v1.18.0) (2026-07-04)

### Features

- **app-manager:** add app scan progress tracking and optimize icon loading ([751b5c7](https://github.com/indredK/bench/commit/751b5c792b4ae6610da38decce080eb699dbeae8))
- **quick-launch:** 新增进入页面自动触发首次扫描的逻辑 ([c8265ff](https://github.com/indredK/bench/commit/c8265ff28f57e9cded10f561ea2d39f2ead26c8c))
- 交付v1.18核心功能：站点代理、端口远程检测与告警、系统设置增强 ([ab7f3f4](https://github.com/indredK/bench/commit/ab7f3f4242682cae731de39fafb85ac84bb2cbed))

## [1.17.3](https://github.com/indredK/bench/compare/v1.17.2...v1.17.3) (2026-07-03)

### Bug Fixes

- **github-actions:** 修复macOS打包配置和错误提示 ([62cdbeb](https://github.com/indredK/bench/commit/62cdbeb04b227c34aff215ab55971b1f6f3c9fe9))

## [1.17.2](https://github.com/indredK/bench/compare/v1.17.1...v1.17.2) (2026-07-03)

### Bug Fixes

- **updater:** 完善更新相关配置与校验逻辑 ([d88fedd](https://github.com/indredK/bench/commit/d88feddc702e6ca1255ec4b00bc5b91ff887f761))

## [1.17.1](https://github.com/indredK/bench/compare/v1.17.0...v1.17.1) (2026-07-03)

### Bug Fixes

- **ci:** fix bundle targets argument for cross-platform build ([d8a1762](https://github.com/indredK/bench/commit/d8a176266f0012827ace78a12fbb4d9b6e02d3fa))

## [1.17.0](https://github.com/indredK/bench/compare/v1.16.0...v1.17.0) (2026-07-03)

### Features

- **titlebar:** add always-on-top window toggle function ([161306b](https://github.com/indredK/bench/commit/161306b12d067cc70c8fb7cebb7cbc44406700dd))

### Bug Fixes

- **account-manager:** 优化账号管理页面的按钮和弹窗样式 ([1b8dc60](https://github.com/indredK/bench/commit/1b8dc608bb7cb2f88dfe5da8a3037211b9ed933a))

## [1.16.0](https://github.com/indredK/bench/compare/v1.15.2...v1.16.0) (2026-07-02)

### Features

- **account-manager:** 完成账号管理页面功能迭代与体验优化 ([4057160](https://github.com/indredK/bench/commit/4057160a8dccb23fc330e80ee5e3b11b7a5ff2ba))
- **settings, i18n:** 新增网络诊断描述、优化主题提示与设置项文案 ([9983b43](https://github.com/indredK/bench/commit/9983b437ef02ede620ca5e73adcaeb28208d9819))

## [1.15.2](https://github.com/indredK/bench/compare/v1.15.1...v1.15.2) (2026-07-01)

### Bug Fixes

- **account-manager:** 修复store使用方式，遵循zustand编码规范 ([27aa88c](https://github.com/indredK/bench/commit/27aa88c27966fab2a82508c38c9240c92fb1f824))

## [1.15.1](https://github.com/indredK/bench/compare/v1.15.0...v1.15.1) (2026-07-01)

### Bug Fixes

- **quick-launch:** i18n 硬编码修复 — formatLastModified 改用 t() 翻译 ([df7dd5a](https://github.com/indredK/bench/commit/df7dd5a403d4b054b723eefe2ad1c0382b6a4481))
- **system-settings:** 移除未使用的 SystemTogglesSection 组件 ([5dd1740](https://github.com/indredK/bench/commit/5dd17403edcc6f2d90e4597587d25ea39391722f))

## [1.15.0](https://github.com/indredK/bench/compare/v1.14.1...v1.15.0) (2026-07-01)

### Features

- **api-billing:** 实现完整 Session Manager 功能模块 ([3ed388e](https://github.com/indredK/bench/commit/3ed388e856eae49a5dc2b45fef95398e8fbc77c4))
- **api-billing:** 新增API账单管理模块完整功能 ([5850bc5](https://github.com/indredK/bench/commit/5850bc55a46eb456ad7ae0ddf5d632fa15135730))
- 实现外部登录代理功能，支持通过 bench-auth:// 协议接入外部应用 ([f2300cf](https://github.com/indredK/bench/commit/f2300cfe67fb6cc37844dfc38dedddcd2db7cf27))
- 新增系统托盘、端口/术语/系统设置二次确认弹窗，添加汇率计算功能 ([15b2d72](https://github.com/indredK/bench/commit/15b2d725e7e2ee0d80d2a7dd50faa4b745b26581))

## [1.14.1](https://github.com/indredK/bench/compare/v1.14.0...v1.14.1) (2026-06-30)

### Bug Fixes

- **updater:** 完善更新弹窗功能与文案 ([c4d6b15](https://github.com/indredK/bench/commit/c4d6b15f920b9e519fc50d3f468ea3414bc961a7))

## [1.14.0](https://github.com/indredK/bench/compare/v1.13.0...v1.14.0) (2026-06-29)

### Features

- add quick launch feature and system pane shortcuts ([84b76c6](https://github.com/indredK/bench/commit/84b76c66957f4723fb3bbc538fe0bfa050521617))
- **app-manager:** 实现多标签页独立的搜索和过滤状态 ([f86e1ef](https://github.com/indredK/bench/commit/f86e1ef1ca58936a05c180c3e357ec4a01e82581))
- **dev-cleaner:** 添加自定义清理功能 ([8c18ef7](https://github.com/indredK/bench/commit/8c18ef75d1499c084dd45fec9a4f481a11f86169))
- **system-settings:** 新增系统设置模块，重构系统信息功能 ([206cca1](https://github.com/indredK/bench/commit/206cca1f7c65c519550ffa072228a7c95c8a78c3))
- **terminology:** 添加术语管理模块 ([8f64370](https://github.com/indredK/bench/commit/8f643703f5351cb0cab031f05943638b11b5920d))
- 实现启动失败诊断与硬件对比模块重构 ([40df21a](https://github.com/indredK/bench/commit/40df21a7e5d7cd8784dc764c945752885d407cba))

### Bug Fixes

- **api_billing:** 修复持久化失败时的状态撕裂风险 ([ebbbf29](https://github.com/indredK/bench/commit/ebbbf2903c147f9c40c0509ae008d162c21b457b))
- **rust:** 修复跨平台编译问题并增加预提交检查 ([f595f2b](https://github.com/indredK/bench/commit/f595f2bc85b56c0e2e7887cdfa2eaa14159e361f))
- 完成多模块加载错误处理与状态优化 ([52b57b8](https://github.com/indredK/bench/commit/52b57b8ac8e47528a8fb1a3929bfac10d920f581))

## [1.13.0](https://github.com/indredK/bench/compare/v1.12.1...v1.13.0) (2026-06-08)

### Features

- **token-calculator:** 添加 Token 价格计算器模块 ([4851e36](https://github.com/indredK/bench/commit/4851e36f0387779461716041c178d654dc8a53a5))

## [1.12.1](https://github.com/indredK/bench/compare/v1.12.0...v1.12.1) (2026-05-25)

### Bug Fixes

- **api-billing:** 站点/账号卡片支持拖动排序 ([8017db8](https://github.com/indredK/bench/commit/8017db81c94c4ceb0c94a98ae7167341c9003218))

## [1.12.0](https://github.com/indredK/bench/compare/v1.11.1...v1.12.0) (2026-05-25)

### Features

- **api-billing:** 挂载 Toaster 并为刷新操作添加成功通知 ([e5a1e48](https://github.com/indredK/bench/commit/e5a1e48c9ca48ac493e354824dbed3ae60fddc0c))
- **api-billing:** 新增登录方式、邀请链接支持并优化界面 ([d4a5434](https://github.com/indredK/bench/commit/d4a54346ca693c3fe9dfe6d9e34cb27bfdd0d7a4))
- **api-billing:** 新增账号手机号、TG账号及关联账号字段 ([281bb82](https://github.com/indredK/bench/commit/281bb825bb28ecde23b62aa8c4159988cbdca7f0))
- **api-billing:** 新增错误分类、多账号并发刷新与账号密码管理 ([b04e863](https://github.com/indredK/bench/commit/b04e863132a9735b1e45890447332afc4474819e))

### Bug Fixes

- **api-billing:** 修复密码静默清空与英文翻译缺失等严重问题 ([79b74a9](https://github.com/indredK/bench/commit/79b74a9543834a9ca99b4886ab78670b60b78523))
- **api-billing:** 移除 autoFocus 与电话字段格式优化 ([baadcb8](https://github.com/indredK/bench/commit/baadcb800b28296f92721ecd4b4a9803b447647b))
- **api-billing:** 统一弹窗提交流程并修复状态/闭包问题 ([fe30926](https://github.com/indredK/bench/commit/fe3092664c89a0ee1532da3fd7d7e361883ee196))
- **api-billing:** 通过 innerText 轮询避免 SPA 渲染未完成时误判登录态 ([865cc82](https://github.com/indredK/bench/commit/865cc823198f9d9a49f11fb76d44cd3309c796a1))
- **billing:** 修复页面加载后探针稳定检测逻辑 ([ec46e63](https://github.com/indredK/bench/commit/ec46e634cc2fcbc302f70c11d541fed96d4f6f93))

## [1.11.1](https://github.com/indredK/bench/compare/v1.11.0...v1.11.1) (2026-05-24)

### Bug Fixes

- **api-billing:** add relay data import and export functions ([9fc94c3](https://github.com/indredK/bench/commit/9fc94c36bdeb175fa474a20705b6d050a35e84b7))

## [1.11.0](https://github.com/indredK/bench/compare/v1.10.0...v1.11.0) (2026-05-24)

### Features

- **api-billing:** add last refreshed time tracking for station accounts ([8a37a1f](https://github.com/indredK/bench/commit/8a37a1f44218aad9bb1627a4593e5c717d4c8259))

## [1.10.0](https://github.com/indredK/bench/compare/v1.9.0...v1.10.0) (2026-05-24)

### Features

- **api-billing:** 新增中转站账号管理功能 ([0b3c8cb](https://github.com/indredK/bench/commit/0b3c8cb69f068b11af73b4573d8d0a56aa18412c))
- 新增窗口主题支持，添加macOS毛玻璃效果 ([cdc0404](https://github.com/indredK/bench/commit/cdc04041f444241dcb6ed83b59a14945c6fd64f3))

## [1.9.0](https://github.com/indredK/bench/compare/v1.8.10...v1.9.0) (2026-05-24)

### Features

- add app restart function ([87a62df](https://github.com/indredK/bench/commit/87a62df32445b05856729a322f3d48c790c8dc12))
- add framer motion animations for layout and components ([0a88441](https://github.com/indredK/bench/commit/0a884410cab65b1ff6bfb9c771437f3b7c813b84))
- add page transition animations for routes and filter bar ([797371f](https://github.com/indredK/bench/commit/797371f5c3623345ca893e7ceb123c8c473e886a))
- **app-manager:** add installed app filter count selector and tests ([18db7bb](https://github.com/indredK/bench/commit/18db7bb7ab45633dcb68661d245ae6dfdba86703))
- **app-manager:** add marketplace filter for install list ([4384cef](https://github.com/indredK/bench/commit/4384cef6bef76cdf16859ac052a66ea0c122ad9e))
- **app-manager:** add search function for app manager ([04d62aa](https://github.com/indredK/bench/commit/04d62aa256f8cde1220fe0ce523510ac14fedfee))
- **app-manager:** 批量操作弹窗显示选中应用列表，优化批量操作流程 ([720051f](https://github.com/indredK/bench/commit/720051f0327311649ca2e14151303c4b8a19c51f))
- **app-manager:** 移除操作历史功能，新增Mac App Store更新页快捷入口 ([93098f1](https://github.com/indredK/bench/commit/93098f18a7229d50efc323cc1934b287544ff82a))
- **app-manager:** 软件更新 v1.0 — Homebrew / MAS / Sparkle 三源聚合 ([399399c](https://github.com/indredK/bench/commit/399399c34a387e1108cd0dcd0a9309013f20e515))
- **app-manager:** 软件更新 v1.1 — 新增 Electron + Squirrel.Mac 检测 ([3c273e2](https://github.com/indredK/bench/commit/3c273e21eb34b099462b6ab88b2acc98bbeea8f7))
- **app-manager:** 软件更新 v1.2 — Sparkle/Electron/Squirrel 代下载代安装 ([3568bdd](https://github.com/indredK/bench/commit/3568bddbecd50a5fe0a179b12ab68178fa8810f2))
- **sidebar:** add scramble text animation to sidebar title ([02ca182](https://github.com/indredK/bench/commit/02ca182defe163fa1207d563a48164b7abe6cd9b))
- **splashscreen:** 实现科幻风启动动画并调整窗口尺寸 ([38e4db4](https://github.com/indredK/bench/commit/38e4db4f0586695b665632c4ec1f252148e07bf6))

### Bug Fixes

- **app_manager:** 修复macOS和installer测试中的路径匹配问题 ([a94e3c8](https://github.com/indredK/bench/commit/a94e3c877d2abb1a5507074197eb97768fb9faff))

## [1.8.10](https://github.com/indredK/bench/compare/v1.8.9...v1.8.10) (2026-05-23)

### Bug Fixes

- **app-manager:** 生产构建图标不显示 — CSP 补 img-src data: ([17af422](https://github.com/indredK/bench/commit/17af4228ef75271684ab87b9888fb0968930b6e9))
- **ui/i18n:** 4 项跨模块修复 ([#066](https://github.com/indredK/bench/issues/066) [#069](https://github.com/indredK/bench/issues/069) [#084](https://github.com/indredK/bench/issues/084) [#109](https://github.com/indredK/bench/issues/109)) ([b907d7c](https://github.com/indredK/bench/commit/b907d7c8a4cefcb0fb2f1e3dc69a9be6fed602c1))

## [1.8.9](https://github.com/indredK/bench/compare/v1.8.8...v1.8.9) (2026-05-23)

### Bug Fixes

- **dev_cleaner:** du/PowerShell 子进程加超时 + Unix hardlink dedup ([#046](https://github.com/indredK/bench/issues/046) [#048](https://github.com/indredK/bench/issues/048)) ([0822238](https://github.com/indredK/bench/commit/0822238856bde6fd8a26bfe850ab253707340cda))
- **env_detector:** 版本探测超时放宽到 3s 并清洗 ANSI ([#061](https://github.com/indredK/bench/issues/061) [#064](https://github.com/indredK/bench/issues/064)) ([e2875ee](https://github.com/indredK/bench/commit/e2875ee7dfde7757b76160a363e191a731dadd35))
- **env-detector:** 前端扫描加 90s 超时并 i18n 化错误信息 ([#075](https://github.com/indredK/bench/issues/075) [#079](https://github.com/indredK/bench/issues/079)) ([24321e9](https://github.com/indredK/bench/commit/24321e9f31f2848618e716e2106beed7c09e4d1f))
- **port_manager:** lsof PID 去重 + 进程树 O(N) ([#055](https://github.com/indredK/bench/issues/055) [#058](https://github.com/indredK/bench/issues/058)) ([bbc472b](https://github.com/indredK/bench/commit/bbc472b0181c1e730530135f05060832a33c15de))
- **port-manager:** scan 回包过滤被移除端口 + 卸载清 highlight ([#077](https://github.com/indredK/bench/issues/077) [#090](https://github.com/indredK/bench/issues/090)) ([eae7d46](https://github.com/indredK/bench/commit/eae7d460f383edd597a603a354c4391ed0aef958))

## [1.8.8](https://github.com/indredK/bench/compare/v1.8.7...v1.8.8) (2026-05-23)

### Bug Fixes

- **app_manager/linux:** Exec 字段解析符合 freedesktop 规范 ([#018](https://github.com/indredK/bench/issues/018) [#019](https://github.com/indredK/bench/issues/019) [#020](https://github.com/indredK/bench/issues/020)) ([1960ef6](https://github.com/indredK/bench/commit/1960ef6d505d2a350e869837927c86e0fad9e5a0))
- **app_manager/macos:** brew 可用性增加 --version 探活 ([#023](https://github.com/indredK/bench/issues/023)) ([1eb3fbe](https://github.com/indredK/bench/commit/1eb3fbe51da7b3e0bc83c98407c4f5e63a4a8b2f))
- **app_manager:** 短 token 名称匹配避免子串误伤 ([#016](https://github.com/indredK/bench/issues/016)) ([a5181ef](https://github.com/indredK/bench/commit/a5181ef01cc233926d9fef79b1499793408c7aeb))
- **app-manager:** AppIcon 模块级缓存改为有界 LRU ([#070](https://github.com/indredK/bench/issues/070)) ([6aab454](https://github.com/indredK/bench/commit/6aab454bd5db8405793fc8192813d9f1fa4777be))
- **dev_cleaner:** Windows polish 与扫描入口校验 ([#032](https://github.com/indredK/bench/issues/032) [#033](https://github.com/indredK/bench/issues/033) [#041](https://github.com/indredK/bench/issues/041) [#042](https://github.com/indredK/bench/issues/042)) ([818923f](https://github.com/indredK/bench/commit/818923f92934c865c792e735e74722ed4b2a8f19))
- **dev-cleaner:** i18n 化清理成功 toast 与扫描停止消息 ([#080](https://github.com/indredK/bench/issues/080) [#083](https://github.com/indredK/bench/issues/083)) ([ae1ef88](https://github.com/indredK/bench/commit/ae1ef8876cd72256cdc4a435bda7a047b616489d))
- **platform:** clipboard textarea 兜底 + shell openExternal 失败降级 ([9167663](https://github.com/indredK/bench/commit/916766327937c8ee07c3acede10d0e510a597576))

## [1.8.7](https://github.com/indredK/bench/compare/v1.8.6...v1.8.7) (2026-05-23)

### Bug Fixes

- **app-manager:** brew/winget 表头列解析 + Linux 启动脱壳 ([9361f3b](https://github.com/indredK/bench/commit/9361f3bbb98530859f3abf89d597ad4162c73919))
- **app-manager:** operationStatus setTimeout 卸载未清理 ([#068](https://github.com/indredK/bench/issues/068)) ([fc72125](https://github.com/indredK/bench/commit/fc721251c89374b9dd68f7fe57ec7547ca4621f1))
- **app-manager:** 筛选切换时同步清空批量选择 ([925df1f](https://github.com/indredK/bench/commit/925df1f7350127c29476e1bb3c04a5271cc398a8))
- **boot:** 隐私模式 storage 兜底 + i18n init 等待 + HTML inline try/catch ([b897115](https://github.com/indredK/bench/commit/b8971152aad9fa74bdd1c6ea4231c6bda9a75230))
- **ci:** publish 步骤优先使用 RELEASE_PLEASE_TOKEN,与 release-please 对齐 ([5470de8](https://github.com/indredK/bench/commit/5470de853248ad7cb1ae067c476af7fa35125e74))
- **ci:** 让 linux.rs 在 Windows 上能编译,清理跨平台 use 警告 ([ff8691d](https://github.com/indredK/bench/commit/ff8691d29a27da6debc752fe67c97bae089b7a27))
- **dev-cleaner:** cleanup 接入 abort flag + 卸载时清理 rescan timer ([c026a96](https://github.com/indredK/bench/commit/c026a9677decbe7178e34cfae017a244a4bcfa0e))
- **port-manager:** 本地化 netstat + PID 重用守卫 + 错误码分类 + 常量去重 ([b71d0df](https://github.com/indredK/bench/commit/b71d0dfa725040537c400ae01b79efed469d6b19))
- **tauri tests:** add error_code field to KillPidResult DTO test ([273660c](https://github.com/indredK/bench/commit/273660c98767e12056600277b098afc034c9550c))

## [1.8.6](https://github.com/indredK/bench/compare/v1.8.5...v1.8.6) (2026-05-23)

### Bug Fixes

- **app-manager:** mutex 中毒恢复 + install 操作锁 + batch 进度事件 ([9a8f686](https://github.com/indredK/bench/commit/9a8f686c94e7237918e21fea5b7872cba964ecb8))
- **app-updater:** 单飞检查 + 取消下载 + 失败保留 cache + 进度饱和 ([865e7d4](https://github.com/indredK/bench/commit/865e7d4b2869d75b38b9585e516dff1f4a49082e))
- **bootstrap:** splash 握手 + 窗口重试 + 监听清理竞态 ([f2ccf62](https://github.com/indredK/bench/commit/f2ccf623279eaca2588533577f19c2a38d899848))
- **dev-cleaner:** 数据安全四连击 — 防 symlink/junction 越界、防跨卷、走回收站 ([afd84eb](https://github.com/indredK/bench/commit/afd84eb5351f60d8c6543913ee13add8cf59340e))

## [1.8.5](https://github.com/indredK/bench/compare/v1.8.4...v1.8.5) (2026-05-23)

### Bug Fixes

- **app-manager:** Linux 启动遵循 TryExec, macOS 图标支持 PNG/iconset 回退 ([7d91370](https://github.com/indredK/bench/commit/7d91370ee593a785a27d11ee2d55e4b32ceac58e))
- **app-manager:** 修复三个平台特定的 user-facing bug ([fa704f8](https://github.com/indredK/bench/commit/fa704f8de0bab10c1dfdb9fb54780059812c88f4))
- **app-manager:** 空扫描丢缓存、检查更新错误吞噬、批量无法取消 ([3f918aa](https://github.com/indredK/bench/commit/3f918aaf7f76a2be0673e814bc0b28fa6b5c71c7))
- **dev-cleaner,app-updater:** 多语言项目标签与更新元数据缓存 ([a6d2985](https://github.com/indredK/bench/commit/a6d29850c4c9b8af29f96bff568ec84c33cec36b))
- **dev-cleaner:** 嵌套跳过目录、单位口径、abort 响应延迟 ([4e59159](https://github.com/indredK/bench/commit/4e59159e33593af4f2cc51327731812fd5edf800))
- **env-detector:** 修复非 zsh 登录 shell PATH 采集与探测节流可见性 ([ba494d5](https://github.com/indredK/bench/commit/ba494d54f6aeb70c36bcc62cbaf18d36844f76c1))
- **port-manager:** 杀进程递归到子进程,父链 max_depth 提升到 64 ([bfb078a](https://github.com/indredK/bench/commit/bfb078ac91df6f00b9df2ad114bce8acffa3df82))
- **port-manager:** 进程采集鲁棒性,改用 sysinfo 并修正端口/指纹匹配 ([9259c4a](https://github.com/indredK/bench/commit/9259c4acbc881a9dcc62a219956837301f0f7fed))
- 闭环 panic → Mutex 中毒 → 状态不可恢复 链路 ([49afa9c](https://github.com/indredK/bench/commit/49afa9c4fca54095850c93a97450ed9e5e3e3d71))

## [1.8.4](https://github.com/indredK/bench/compare/v1.8.3...v1.8.4) (2026-05-22)

### Bug Fixes

- **release-please:** 修正Cargo.lock版本提取的jsonpath语法 ([e549572](https://github.com/indredK/bench/commit/e549572cbff75957d8b2a0ecffd48ee56c83fe60))
- **release-please:** 简化release-please配置，合并版本管理 ([0795ce4](https://github.com/indredK/bench/commit/0795ce48117d6973e6c285ed024125abfdb3ec7e))
- trigger release ([890b5f2](https://github.com/indredK/bench/commit/890b5f23f6f690b3a8fd589ff9312922b23cc9b9))

## [1.8.3](https://github.com/indredK/bench/compare/v1.8.2...v1.8.3) (2026-05-22)

### Bug Fixes

- trigger release-please ([f739702](https://github.com/indredK/bench/commit/f7397022d959c8238b9caa2182eee0ad008a25d0))

## [1.8.2](https://github.com/indredK/bench/compare/v1.8.1...v1.8.2) (2026-05-22)

### Bug Fixes

- 修复发布问题 ([38fa1f4](https://github.com/indredK/bench/commit/38fa1f46f19353a7bf5a03d8eed41628b015b879))

## [1.8.1](https://github.com/indredK/bench/compare/v1.8.0...v1.8.1) (2026-05-22)

### Bug Fixes

- **ci:** install libglib2.0-dev for linux tauri checks ([cd3cac2](https://github.com/indredK/bench/commit/cd3cac26e599246c954ca449541982594c75420d))
- **ci:** install libglib2.0-dev for linux tauri checks ([cd3cac2](https://github.com/indredK/bench/commit/cd3cac26e599246c954ca449541982594c75420d))
- **ci:** install libglib2.0-dev for linux tauri checks ([eb65f5b](https://github.com/indredK/bench/commit/eb65f5b5000ca5566f4310a12f35587224882581))

## [1.8.0](https://github.com/indredK/bench/compare/v1.7.1...v1.8.0) (2026-05-22)

### Features

- **updater:** add full update dialog state and i18n translations ([e38704d](https://github.com/indredK/bench/commit/e38704da4dda6d726e62270577682c2857f9c088))
- **updater:** 完善更新错误处理与多语言文案 ([0816e27](https://github.com/indredK/bench/commit/0816e275a6327a946ea4d233b2e716bde485f550))
- **updater:** 新增更新包签名校验相关功能与错误处理 ([da23577](https://github.com/indredK/bench/commit/da235772ee98bc0502fa97b23964a2d2d55b1df8))

### Bug Fixes

- **release:** trigger release-please after updater fix ([2a13ec8](https://github.com/indredK/bench/commit/2a13ec874af2204e8a80de42ffe8a99afb310880))
- 修复升级 ([a35ee83](https://github.com/indredK/bench/commit/a35ee83ee081f3f4310a3307e3396a18fe34eef3))

## [1.7.1](https://github.com/indredK/bench/compare/v1.7.0...v1.7.1) (2026-05-22)

### Features

- 尝试新打包流程 ([4ca9eca](https://github.com/indredK/bench/commit/4ca9eca2729648aeb51b155c5e55672fc42eccd8))
- 尝试新打包流程 ([4ca9eca](https://github.com/indredK/bench/commit/4ca9eca2729648aeb51b155c5e55672fc42eccd8))

### Bug Fixes

- **release:** simplify cargo workspace release config ([ff3f204](https://github.com/indredK/bench/commit/ff3f204881c9254319a5d0e8f3475f06b860c3d0))

### Miscellaneous Chores

- release 1.7.1 ([02f77b4](https://github.com/indredK/bench/commit/02f77b41ffcb5c40602ed13ef78d4c2ce28e0956))
- release 1.7.1 ([6427178](https://github.com/indredK/bench/commit/642717817b662f32755e8b734ff0fc73a923cb6e))
- release 1.7.1 ([7e960c1](https://github.com/indredK/bench/commit/7e960c1b441418613e44e12edd2bab2f77fbc873))

## [1.7.0](https://github.com/indredK/bench/compare/v1.6.0...v1.7.0) (2026-05-22)

### Features

- 实现启动窗口与主窗口的协同启动流程 ([f6e0936](https://github.com/indredK/bench/commit/f6e0936066330eecfffe550f96597f8fb598a033))
- 实现启动窗口与主窗口的协同启动流程 ([26ee556](https://github.com/indredK/bench/commit/26ee556e223eef8f29e9c4289d7266e7355574f9))

## [1.6.0](https://github.com/indredK/bench/compare/v1.5.1...v1.6.0) (2026-05-22)

### Features

- 集成应用更新功能，实现完整的版本更新流程 ([d6e6203](https://github.com/indredK/bench/commit/d6e6203c6a2846a026ab88c3f523fb6a7d86dd0d))

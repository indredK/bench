import { expect, test, type Page, type TestInfo } from "@playwright/test"
import { accountManagerHandlers, gotoWithMockedTauri } from "./mock-tauri"

// These IPC fixtures describe the macOS host even on the Linux CI runner.
test.use({
  launchOptions: { executablePath: process.env.BENCH_E2E_CHROMIUM },
  userAgent:
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36",
})

function locale(page: Page) {
  return page.evaluate(() =>
    navigator.language.startsWith("zh") ? ("zh" as const) : ("en" as const),
  )
}

async function checkLayout(page: Page, testInfo: TestInfo, name: string) {
  await page.evaluate(async () => {
    await document.fonts.ready
  })
  await expect(page.locator('[data-slot="page-shell"]')).toBeVisible()
  // CSS animation overrides do not stop the sidebar's requestAnimationFrame text effect.
  await expect(
    page.getByRole("heading", { name: "DevTools", exact: true, includeHidden: true }).first(),
  ).toBeAttached()
  await page.screenshot({ path: testInfo.outputPath(name + ".png"), animations: "disabled" })
  expect(
    await page.evaluate(() => {
      const root = document.documentElement
      const shell = document.querySelector('[data-slot="page-shell"]')
      return {
        documentWidth: root.scrollWidth - root.clientWidth,
        documentHeight: root.scrollHeight - root.clientHeight,
        shellOverflow: shell && shell.scrollHeight - shell.clientHeight,
        shellWidth: shell && shell.scrollWidth - shell.clientWidth,
      }
    }),
  ).toEqual({ documentWidth: 0, documentHeight: 0, shellOverflow: 0, shellWidth: 0 })
}

test("advanced settings paginate directories and route global search results", async ({
  page,
}, testInfo) => {
  const language = await locale(page)
  const agents = Array.from({ length: 125 }, (_, index) => ({
    name: "org.example.worker." + String(index).padStart(3, "0"),
    path: "/Library/LaunchAgents/" + "long-path-".repeat(10) + index + ".plist",
    enabled: null,
  }))
  await gotoWithMockedTauri(page, "/system-settings", {
    language,
    handlers: {
      get_system_settings_snapshot: { toggles: {}, screenshot: {}, network: {}, finder: {} },
      get_launch_agents: agents,
      get_launch_daemons: [
        {
          name: "org.example.daemon",
          path: "/Library/LaunchDaemons/org.example.daemon.plist",
          enabled: null,
        },
      ],
    },
  })
  await page.getByRole("tab", { name: /高级|Advanced/ }).click()
  const next = page.getByRole("button", { name: /下一页|Next page/ })
  await expect(next).toBeVisible()
  await expect(next).toBeInViewport()
  await expect(page.getByText(agents[0].name)).toBeVisible()
  const navigation = page.locator("header [role=tablist]")
  expect(await navigation.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0)
  await checkLayout(page, testInfo, "advanced")
  await next.click()
  await expect(page.getByText(agents[0].name)).toHaveCount(0)
  await page.getByRole("searchbox").fill("worker.124")
  await expect(page.getByText(agents[124].name)).toBeVisible()
  await page.locator("header input").fill("Launch Daemons")
  await page.getByRole("button", { name: /Launch Daemons/ }).click()
  await expect(page.getByText("org.example.daemon", { exact: true })).toBeVisible()
  await page.getByRole("tab", { name: /Launch Daemons/ }).press("ArrowLeft")
  await expect(page.getByText(agents[0].name)).toBeVisible()
})

test("account details fit the desktop pane and narrow sheet, including keyboard switching", async ({
  page,
}, testInfo) => {
  const language = await locale(page)
  const station = {
    id: "stn-1",
    remark: "Sample workspace",
    website: "https://example.org",
    createdAt: "2026-09-10 10:00",
    loginDetection: {},
    authProfile: null,
    probeFailureCount: 0,
  }
  const account = {
    id: "acct-1",
    stationId: station.id,
    username: "sample-user",
    notes: "Long note ".repeat(24),
    loginMethods: [],
    status: "ready",
    lastLoginAt: "2026-08-01 12:20",
    lastRefreshedAt: null,
    createdAt: "2026-07-12 10:00",
    hasPassword: false,
  }
  await gotoWithMockedTauri(page, "/account-manager", {
    language,
    handlers: {
      ...accountManagerHandlers,
      list_stations: [station],
      list_all_accounts: [account],
      list_account_logs: { entries: [], schedule: null, nextRefreshAtTs: null },
    },
  })
  await page.getByText(station.remark, { exact: true }).first().click()
  await page.getByText(account.username, { exact: true }).first().click()
  const selected = page.getByRole("tab", { name: /账号信息|Account Info/ })
  await expect(selected).toHaveAttribute("aria-selected", "true")
  await checkLayout(page, testInfo, "account")
  await selected.press("ArrowRight")
  await expect(page.getByRole("tab", { name: /站点信息|Station Info/ })).toHaveAttribute(
    "aria-selected",
    "true",
  )
  await expect(page.getByRole("tabpanel").getByText(station.website)).toBeVisible()
  if ((page.viewportSize()?.width ?? 0) < 1280) {
    await page.keyboard.press("Escape")
    await expect(page.getByRole("dialog")).toHaveCount(0)
  }
})

test("native apps compare versions only on request", async ({ page }, testInfo) => {
  const language = await locale(page)
  const app = {
    id: "local-toolbox",
    supported: true,
    installed: true,
    conflict: false,
    installedVersion: "1.9.0",
    availableVersion: null,
    updateAvailable: null,
  }
  await gotoWithMockedTauri(page, "/integrations", {
    language,
    handlers: {
      browser_ext_status: {
        hostBinFound: true,
        browsers: [],
        nmRegistrations: [],
        exported: false,
      },
      mcp_targets_status: [],
      native_app_market_list: [app],
      native_app_check_versions: [{ ...app, availableVersion: "1.10.0", updateAvailable: true }],
    },
  })
  await expect(page.getByText(/1\.9\.0/)).toBeVisible()
  await expect(page.getByText(/1\.10\.0/)).toHaveCount(0)
  await page.getByRole("button", { name: /检查版本|Check versions/ }).click()
  await expect(page.getByText(/1\.10\.0/)).toBeVisible()
  await expect(page.getByText(/可更新|Update available/).first()).toBeVisible()
  await checkLayout(page, testInfo, "native")
})

test("plugin actions stay aligned while preparing and reinstall comes last", async ({
  page,
}, testInfo) => {
  const item = {
    id: "sample.one",
    displayZh: "Sample",
    displayEn: "Sample",
    version: "1.0.0",
    enabled: true,
    compatible: true,
    distribution: "market",
  }
  const extension = {
    ...item,
    versions: [{ version: item.version, compatible: true, yanked: false }],
  }
  await gotoWithMockedTauri(page, "/extension-center", {
    language: await locale(page),
    handlers: {
      ext_private_vault_status: {
        marketScope: "sample:1",
        unlocked: true,
        hasToken: true,
        registryUrl: null,
        hasCustomPin: false,
      },
      ext_embed_hide_all: null,
      ext_list_installed: [item],
      ext_market_list: { extensions: [extension], revokedHits: [] },
      ext_runtime: {
        root: "/mock/runtimes",
        rows: [],
        history: [],
        cacheBytes: 0,
        plugins: {
          [item.id]: {
            version: item.version,
            required: [],
            optional: [],
            zh: "无需额外运行环境",
            en: "No additional dependencies",
          },
        },
      },
      ext_market_prepare: { __mockReject: { code: "offline", message: "Offline", afterMs: 1200 } },
    },
  })
  const reinstall = page.getByRole("button", { name: /重新安装|重装|Reinstall/ })
  await expect(reinstall).toBeVisible()
  const last = () => reinstall.evaluate((el) => el.parentElement?.lastElementChild === el)
  expect(await last()).toBe(true)
  await checkLayout(page, testInfo, "installed")
  const anchor = page.getByText("Sample", { exact: true })
  const before = await anchor.boundingBox()
  await reinstall.click()
  const environments = page.getByRole("dialog", { name: /运行环境|Environments/ })
  await expect(
    environments.getByText(/无额外必需环境|No additional runtimes required/),
  ).toBeVisible()
  const status = page.locator("#page-notices [role=status]")
  await expect(status).toHaveCount(0)
  await environments.getByRole("button", { name: /继续获取插件|Get plugin/ }).click()
  await expect(status).toBeVisible()
  expect(await anchor.boundingBox()).toEqual(before)
  await expect(status).toHaveCount(0)
  expect(await anchor.boundingBox()).toEqual(before)
  await page.locator("header [role=tab]").nth(1).click()
  await expect(reinstall).toBeVisible()
  expect(await last()).toBe(true)
  await checkLayout(page, testInfo, "market")
})

test("command search is tab-local and unsafe market actions stay disabled", async ({
  page,
}, testInfo) => {
  const card = {
    id: "example",
    title: "Sample command",
    kind: "copy",
    description: "Demo",
    command: "hello",
    createdAt: 1,
    updatedAt: 1,
  }
  await gotoWithMockedTauri(page, "/command-center", {
    language: await locale(page),
    handlers: {
      list_command_cards: [card, { ...card, id: "other", title: "Other command" }],
      command_market_list: {
        commands: [
          {
            ...card,
            version: "2.0.0",
            upgradable: true,
            installed: true,
            installedVersion: "1.0.0",
          },
        ],
        localStoreError: "Unreadable",
      },
    },
  })
  const search = page.locator("[data-slot=page-shell] [role=searchbox]")
  await expect(search).toBeVisible()
  await page.keyboard.press("Control+f")
  await expect(search).toBeFocused()
  await search.fill("Sample Demo")
  await expect(page.getByText("Other command")).toHaveCount(0)
  await expect(page.getByText("Sample command", { exact: true })).toBeVisible()
  await checkLayout(page, testInfo, "command-search")
  await page.locator("header [role=tab]").nth(1).click()
  await expect(search).toHaveValue("")
  const warning = page.locator("#page-notices")
  await expect(warning).toContainText("Unreadable")
  const row = page.getByText("Sample command", { exact: true })
  await expect(row).toBeVisible()
  await expect(page.getByRole("button", { name: /^(更新|Update)$/ })).toBeDisabled()
  const before = await row.boundingBox()
  await warning.getByRole("button").click()
  expect(await row.boundingBox()).toEqual(before)
  await page.locator("header [role=tab]").first().click()
  await expect(search).toHaveValue("Sample Demo")
  await search.press("Escape")
  await expect(page.getByText("Other command")).toBeVisible()
  const updates = page.getByRole("button", { name: /仅看可更新|Updates only/ })
  await updates.click()
  await expect(page.getByText("Other command")).toHaveCount(0)
  await expect(page.getByText("Sample command", { exact: true })).toBeVisible()
  await updates.click()
  await expect(page.getByText("Other command")).toBeVisible()
})

test("toolbox keeps the header stable through port and environment checks", async ({
  page,
}, testInfo) => {
  await gotoWithMockedTauri(page, "/dev-toolbox", {
    language: await locale(page),
    handlers: { detect_env_tools: { __mockReject: { code: "offline", message: "Offline" } } },
  })
  const tabs = page.locator("header [role=tab]")
  await tabs.first().click()
  await checkLayout(page, testInfo, "ports")
  const first = await tabs.first().boundingBox()
  await tabs.nth(1).click()
  await checkLayout(page, testInfo, "environment")
  expect(await tabs.first().boundingBox()).toEqual(first)
  await tabs.nth(2).click()
  await checkLayout(page, testInfo, "utilities")
})

test("network probe reports failures outside the workspace", async ({ page }, testInfo) => {
  await gotoWithMockedTauri(page, "/network-probe", {
    language: await locale(page),
    handlers: {
      check_hosts_overrides: [],
      list_probe_nodes: [],
      network_probe_list_capability_packs: [],
      network_probe_list_speed_sources: [],
      get_network_probe_defaults: { __mockReject: { code: "offline", message: "Offline" } },
      get_local_network_summary: { __mockReject: { code: "offline", message: "Offline" } },
    },
  })
  await expect(page.locator("header [role=tab]").first()).toBeVisible()
  const notice = page.locator("#page-notices")
  await expect(notice).toBeVisible()
  expect(await notice.evaluate((el) => getComputedStyle(el).position)).toBe("fixed")
  await page.screenshot({ path: testInfo.outputPath("network.png"), animations: "disabled" })
})

for (const language of ["zh", "en"] as const) {
  test("catalog recovers from timeout without covering refresh · " + language, async ({ page }) => {
    await page.setViewportSize({ width: 960, height: 600 })
    const sample = {
      id: "example",
      displayZh: "示例",
      displayEn: "Example",
      version: "1.0.0",
      enabled: true,
      compatible: true,
      distribution: "market",
    }
    const listed = { ...sample, versions: [{ version: "1.1.0", compatible: true, yanked: false }] }
    const added = { ...listed, id: "second", displayZh: "新工具", displayEn: "Second tool" }
    const unavailable = {
      ...listed,
      versions: listed.versions.map((v) => ({ ...v, runtimeUnavailable: true })),
    }
    const catalog = (extensions: (typeof listed)[]) => ({
      extensions,
      revokedHits: [],
      updatedAt: null,
    })
    await gotoWithMockedTauri(page, "/extension-center", {
      language,
      handlers: {
        ext_private_vault_status: {
          marketScope: "demo:1",
          unlocked: true,
          hasToken: false,
          hasUpdateToken: false,
          registryUrl: null,
          hasCustomPin: false,
        },
        ext_list_installed: [sample],
        ext_market_list: {
          __mockSequence: [
            catalog([listed]),
            catalog([listed, added]),
            { __mockReject: { code: "EXTENSION_MARKET_TIMEOUT", message: "offline" } },
            catalog([listed, added]),
            { ...catalog([unavailable, added]), refreshRecordFailed: true },
            catalog([listed, added]),
            {
              ...catalog([listed, added]),
              revokedHits: [{ id: sample.id, version: sample.version, reason: "withdrawn" }],
            },
          ],
        },
      },
    })
    await page.getByRole("tab", { name: /插件市场|Plugin market/ }).click()
    const refresh = page.getByRole("button", { name: /^(刷新|Refresh)$/ })
    const update = page.getByRole("button", { name: /^(更新|Update)$/ })
    const install = page.getByRole("button", { name: /^(安装|Install)$/ })
    await expect(update).toBeEnabled()
    await refresh.click()
    await page.getByRole("button", { name: /新工具 新上架|Second tool New/ }).click()
    await expect(page.getByText(/^(新上架|New)$/)).toHaveCount(0)
    await refresh.click()
    await expect(page.getByText(/目录暂为只读|Read-only catalog/)).toBeVisible()
    await expect(install).toBeDisabled()
    await expect(update).toBeDisabled()
    await expect(page.getByRole("button", { name: /^(打开|Open)$/ })).toBeEnabled()
    await page.getByRole("button", { name: /^(重试|Retry)$/ }).click({ trial: true })
    await refresh.click()
    await expect(install).toBeEnabled()
    await expect(update).toBeEnabled()
    await expect(page.getByText(/目录暂为只读|Read-only catalog/)).toHaveCount(0)
    await refresh.click()
    const reason = page.getByText(/依赖声明未通过校验|Runtime details could not be verified/)
    await expect(reason).toBeVisible()
    const unsaved = page.getByText(/未保存本次刷新状态|Refresh status was not saved/)
    await expect(unsaved).toBeVisible()
    await expect(update).toHaveCount(0)
    await expect(install).toBeEnabled()
    await expect(page.getByRole("button", { name: /^(打开|Open)$/ })).toBeEnabled()
    await refresh.click()
    await expect(update).toBeEnabled()
    await expect(reason).toHaveCount(0)
    await expect(unsaved).toHaveCount(0)
    await refresh.click()
    await expect(page.getByRole("alert").getByText(/withdrawn/)).toBeVisible()
    await page.getByRole("tab", { name: /已安装|Installed/ }).click()
    await expect(page.getByText(/^(已吊销|Revoked)$/)).toBeVisible()
    await expect(page.getByRole("button", { name: /^(打开|Open)$/ })).toBeDisabled()
    await expect(page.getByRole("button", { name: /^(启用|Enable)$/ })).toBeDisabled()
    await expect(page.getByRole("button", { name: /^(卸载|Uninstall)$/ })).toBeEnabled()
  })
}

for (const language of ["zh", "en"] as const) {
  test("source review and removal · " + language, async ({ page }) => {
    await page.setViewportSize({ width: 960, height: 600 })
    const location = "https://example.org/catalog"
    const initial = {
      marketScope: "default:1",
      unlocked: true,
      hasToken: false,
      hasUpdateToken: false,
      registryUrl: null,
      registrySource: "default",
      registryUrls: [],
      hasCustomPin: false,
    }
    await gotoWithMockedTauri(page, "/extension-center", {
      language,
      handlers: {
        ext_private_vault_status: initial,
        ext_list_installed: [],
        ext_market_list: { extensions: [], revokedHits: [] },
        ext_private_vault_probe_source: {
          location,
          reviewId: "checked",
          schemaVersion: 1,
          pluginCount: 3,
          catalogRevision: "d".repeat(64),
          publisherSample: ["Example Studio"],
          publisherCount: 1,
          unattributedCount: 1,
          configuredKeyDigest: null,
        },
        ext_private_vault_configure: {
          ...initial,
          marketScope: "custom:2",
          registryUrl: location,
          registryUrls: [location],
          registrySource: "custom",
        },
        ext_private_vault_removal_preview: {
          location,
          sourceId: "custom",
          generation: 2,
          plugins: ["example-plugin"],
        },
        ext_private_vault_remove_source: { ...initial, marketScope: "default:3" },
      },
    })
    const settings = page.getByRole("button", { name: /^(私有源设置|Private Source)$/ })
    await settings.click()
    const address = page.getByLabel(/私有市场基址|Private registry base URL/)
    await address.fill(location + "/registry.json")
    const save = page.getByRole("button", { name: /^(保存配置|Save settings)$/ })
    await expect(save).toBeDisabled()
    await page.getByRole("button", { name: /^(检查来源|Check source)$/ }).click()
    await expect(
      page.getByText(/匿名可读.*3 个插件|Anonymous access available.*3 plugins/),
    ).toBeVisible()
    await expect(page.getByText("Example Studio")).toBeVisible()
    await expect(page.getByText("d".repeat(64))).toBeVisible()
    await expect(page.getByText(/发布者名称未经核实|Publisher names are unverified/)).toBeVisible()
    await expect(page.getByText(/未配置有效验签公钥|No valid verification key/)).toBeVisible()
    await save.click()
    await expect(page.getByRole("dialog")).toHaveCount(0)
    await settings.click()
    const remove = page.getByRole("button", { name: /移除来源 https|Remove source https/ })
    await remove.click()
    await expect(page.getByText("example-plugin")).toBeVisible()
    await page.getByRole("button", { name: /^(确认移除|Confirm removal)$/ }).click()
    await expect(address).toHaveValue("")
    await expect(remove).toHaveCount(0)
  })
}

for (const language of ["zh", "en"] as const) {
  test("large plugin catalog · " + language, async ({ page }) => {
    await page.setViewportSize({ width: 960, height: 600 })
    const extensions = Array.from({ length: 1000 }, (_, index) => ({
      id: "demo-" + index,
      displayEn: "Tool " + index + " " + "Long ".repeat(30),
      displayZh: "工具 " + index + " " + "长名称".repeat(30),
      descriptionEn: "Description ".repeat(40),
      descriptionZh: "说明".repeat(80),
      discovery:
        index === 999
          ? {
              version: "1.0.0",
              aliases: ["别名", "Alternate"],
              tags: ["预算", "budget"],
              categories: ["开发", "developer"],
              platforms: ["windows"],
            }
          : null,
      versions: [{ version: "1.0.0", compatible: true, yanked: false }],
    }))
    await gotoWithMockedTauri(page, "/extension-center", {
      language,
      handlers: {
        ext_private_vault_lock: { unlocked: false, marketScope: null },
        ext_private_vault_unlock: {
          marketScope: "large:3",
          unlocked: true,
          hasToken: false,
          registryUrl: null,
          hasCustomPin: false,
        },
        ext_private_vault_status: {
          marketScope: "large:1",
          unlocked: true,
          hasToken: false,
          registryUrl: null,
          hasCustomPin: false,
        },
        ext_embed_hide_all: null,
        ext_list_installed: [],
        ext_market_list: { extensions, revokedHits: [] },
      },
    })
    const tab = page.getByRole("tab", { name: /插件市场|Plugin market/ })
    await expect(tab).toBeVisible()
    const start = await page.evaluate(() => performance.now())
    await tab.click()
    const rows = page.locator("button[aria-expanded]").filter({ hasText: /工具 |Tool / })
    await expect(rows.first()).toBeEnabled()
    const clicked = await page.evaluate(() => performance.now())
    const mounted = await rows.count()
    const search = page.locator("[data-slot=page-shell] [role=searchbox]")
    await page.keyboard.press("Control+f")
    await expect(search).toBeFocused()
    await search.fill("demo-999")
    await expect(rows).toHaveCount(1)
    const filtered = await page.evaluate(() => performance.now())
    console.log(
      "catalog-metrics",
      language,
      JSON.stringify({ mounted, openMs: clicked - start, searchMs: filtered - clicked }),
    )
    await rows.first().press("Enter")
    await expect(rows.first()).toHaveAttribute("aria-expanded", "true")
    await search.fill(
      language === "zh" ? "别名 预算 开发 windows" : "alternate BUDGET developer Windows",
    )
    await expect(rows).toHaveCount(1)
    await expect(rows.first()).toContainText("999")
    await search.fill("budget macos")
    await expect(rows).toHaveCount(0)
    await search.fill("no-match-000")
    await expect(rows).toHaveCount(0)
    await search.press("Escape")
    expect(mounted).toBeLessThan(60)
    await expect(rows.first()).toBeVisible()
    await rows.first().press("End")
    const last = page.getByRole("button", { name: /^(工具 999 |Tool 999 )/ })
    await expect(last).toBeFocused()
    await expect(last).toBeInViewport()
    await last.press("ArrowUp")
    await expect(page.getByRole("button", { name: /^(工具 998 |Tool 998 )/ })).toBeFocused()
    await page.getByRole("tab", { name: /已安装|Installed/ }).click()
    await tab.click()
    await expect(last).toBeInViewport()
    const star = page.getByRole("button", { name: /^(收藏 工具 999 |Favorite Tool 999 )/ })
    await star.click()
    const favorites = page.getByRole("button", { name: /^(本次解锁期间的收藏|Session favorites)$/ })
    await favorites.click()
    await expect(rows).toHaveCount(1)
    await expect(last).toBeVisible()
    await expect(star).toHaveAttribute("aria-pressed", "true")
    await search.fill("demo-999")
    await page.getByRole("tab", { name: /已安装|Installed/ }).click()
    await expect(search).toHaveValue("demo-999")
    await page.getByRole("button", { name: /^(锁定|Lock)$/ }).click()
    await expect(search).toHaveCount(0)
    await expect(rows).toHaveCount(0)
    await page.getByPlaceholder(/输入解锁密码|Enter unlock PIN/).fill("mock-only")
    await page.getByRole("button", { name: /^(解锁|Unlock)$/ }).click()
    await expect(search).toHaveValue("")
    await tab.click()
    await expect(rows.first()).toHaveText(/工具 0 |Tool 0 /)
    await expect(favorites).toHaveAttribute("aria-pressed", "false")
    await favorites.click()
    await expect(rows).toHaveCount(0)
    await favorites.click()
    await expect(rows.first()).toBeVisible()
  })
}

for (const language of ["zh", "en"] as const) {
  test("switch away from a stalled catalog · " + language, async ({ page }) => {
    await page.setViewportSize({ width: 960, height: 600 })
    const custom = "https://example.org/alt"
    const status = {
      unlocked: true,
      hasCustomPin: false,
      hasToken: false,
      hasUpdateToken: false,
      registryUrl: null,
      registryUrls: [custom],
      registrySource: "default",
      marketScope: "default:1",
    }
    await gotoWithMockedTauri(page, "/extension-center", {
      language,
      handlers: {
        ext_private_vault_status: status,
        ext_list_installed: [],
        ext_market_list: {
          __mockSequence: [
            {
              __mockReject: {
                code: "EXTENSION_MARKET_TIMEOUT",
                message: "timeout",
                afterMs: 60000,
              },
            },
            {
              extensions: [
                {
                  id: "ready",
                  displayEn: "Available",
                  displayZh: "已可用",
                  versions: [{ version: "1.0.0", compatible: true, yanked: false }],
                },
              ],
              revokedHits: [],
            },
          ],
        },
        ext_private_vault_configure: {
          ...status,
          registryUrl: custom,
          registrySource: "custom",
          marketScope: "custom:2",
        },
      },
    })
    await page.getByRole("tab", { name: /插件市场|Plugin market/ }).click()
    const refresh = page.getByRole("button", { name: /^(刷新|Refresh)$/ })
    await expect(refresh).toBeDisabled()
    const source = page.getByRole("combobox", { name: /^(插件源|Plugin source)$/ })
    await source.click()
    await page.getByRole("option", { name: "example.org/alt" }).click()
    await expect(page.getByRole("button", { name: /^(Available|已可用)$/ })).toBeVisible()
    await expect(refresh).toBeEnabled()
  })
}

for (const language of ["zh", "en"] as const) {
  test("recent opens are isolated across source changes · " + language, async ({ page }) => {
    await page.setViewportSize({ width: 960, height: 600 })
    const item = {
      id: "sample",
      displayZh: "Sample",
      displayEn: "Sample",
      version: "1.0.0",
      enabled: true,
      compatible: true,
      distribution: "market",
    }
    const alternate = { ...item, id: "other", displayZh: "Other", displayEn: "Other" }
    const a = "00000000-0000-4000-8000-000000000001"
    const b = "00000000-0000-4000-8000-000000000002"
    const custom = "https://example.org/alt"
    const initial = {
      marketScope: "0:" + a + ":0",
      unlocked: true,
      hasToken: false,
      registryUrl: null,
      registryUrls: [custom],
      registrySource: "default",
      hasCustomPin: false,
    }
    await gotoWithMockedTauri(page, "/extension-center", {
      language,
      handlers: {
        ext_private_vault_status: initial,
        ext_private_vault_configure: {
          __mockSequence: [
            {
              ...initial,
              registryUrl: custom,
              registrySource: "custom",
              marketScope: "0:" + b + ":1",
            },
            { ...initial, marketScope: "0:" + a + ":2" },
          ],
        },
        ext_list_installed: [item, alternate],
        ext_market_list: {
          extensions: [item, alternate].map((entry) => ({
            ...entry,
            versions: [{ version: item.version, compatible: true, installed: true, yanked: false }],
          })),
          revokedHits: [],
        },
        ext_embed_hide_all: null,
        ext_embed_set_bounds: null,
        ext_open_embedded: "sample",
      },
    })
    await page.getByRole("tab", { name: /插件市场|Plugin market/ }).click()
    const rows = page.locator('[role="listitem"][data-index]')
    const first = rows.filter({ hasText: "Sample" })
    await first.getByRole("button", { name: /^(打开|Open)$/ }).click()
    const back = page.getByRole("button", { name: /^(返回插件中心|Back to Center)$/ })
    await expect(back).toBeVisible()
    await page.evaluate(
      () =>
        new Promise<void>((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    )
    await back.click()
    const recent = page.getByRole("button", { name: /最近打开的插件|Recently opened this session/ })
    await recent.click()
    await expect(rows).toHaveCount(1)
    await expect(first).toBeVisible()
    const source = page.getByRole("combobox", { name: /^(插件源|Plugin source)$/ })
    await source.click()
    await page.getByRole("option", { name: "example.org/alt" }).click()
    await expect(recent).toHaveAttribute("aria-pressed", "false")
    await expect(rows).toHaveCount(2)
    await recent.click()
    await expect(rows).toHaveCount(0)
    await source.click()
    await page
      .getByRole("option", { name: /^(本机授权的加密中心|Device-authorized center)$/ })
      .click()
    await expect(rows).toHaveCount(2)
    await recent.click()
    await expect(rows).toHaveCount(1)
    await expect(first).toBeVisible()
  })
}

for (const language of ["zh", "en"] as const) {
  test(
    "installation disclosure stays readable after cancellation · " + language,
    async ({ page }) => {
      await page.setViewportSize({ width: 960, height: 600 })
      const item = {
        id: "example",
        displayZh: "Sample",
        displayEn: "Sample",
        version: "1.0.0",
        enabled: true,
        compatible: true,
        distribution: "market",
      }
      const plan = {
        version: item.version,
        required: [],
        optional: [],
        zh: "无需额外运行环境",
        en: "No additional dependencies",
      }
      const preview = {
        ...item,
        reviewId: "first",
        sourceLocation: "https://example.org/index",
        claimRequired: false,
        requirements: plan,
        catalogRevision: "a".repeat(64),
        packageSha256: "b".repeat(64),
        payloadBytes: 999,
        sizeBytes: 120,
        platforms: ["macos", "windows"],
        hostRequirement: ">=1.0.0",
        aclCommands: ["existing", "extra"],
        addedCommands: ["extra"],
      }
      await gotoWithMockedTauri(page, "/extension-center", {
        language,
        handlers: {
          ext_private_vault_status: {
            marketScope: "example:1",
            unlocked: true,
            hasToken: false,
            registryUrl: null,
            hasCustomPin: false,
          },
          ext_embed_hide_all: null,
          ext_list_installed: [item],
          ext_market_list: {
            extensions: [
              {
                ...item,
                versions: [
                  {
                    version: item.version,
                    size: 120,
                    compatible: true,
                    installed: true,
                    yanked: false,
                  },
                ],
              },
            ],
            revokedHits: [],
          },
          ext_runtime: {
            root: "/mock/runtimes",
            rows: [],
            history: [],
            cacheBytes: 0,
            plugins: { example: plan },
          },
          ext_market_cancel: null,
          ext_market_prepare: {
            __mockSequence: [
              preview,
              { ...preview, reviewId: "second", catalogRevision: "c".repeat(64) },
            ],
          },
        },
      })
      const dialog = page.getByRole("dialog")
      const approve = dialog.getByRole("button", { name: /^(信任并安装|Trust & Install)$/ })
      for (const digest of [preview.catalogRevision, "c".repeat(64)]) {
        await page.getByRole("button", { name: /重新安装|重装|Reinstall/ }).click()
        await expect(dialog.getByText(/预计总下载量|Estimated total download/)).toBeVisible()
        await dialog.getByRole("button", { name: /继续获取插件|Get plugin/ }).click()
        await expect(approve).toBeDisabled()
        await dialog.getByText(/查看目录与安装包摘要|View catalog and package digests/).click()
        await expect(dialog.getByText(digest)).toBeVisible()
        await expect(dialog.getByText(preview.packageSha256)).toBeVisible()
        await expect(dialog.getByText(/^(新增|Added)$/)).toBeVisible()
        expect(await dialog.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(
          1,
        )
        await dialog.getByRole("checkbox").check()
        await expect(approve).toBeEnabled()
        await dialog.getByRole("button", { name: /^(取消|Cancel)$/ }).click()
        await expect(dialog).toHaveCount(0)
      }
    },
  )
}

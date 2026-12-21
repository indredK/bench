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

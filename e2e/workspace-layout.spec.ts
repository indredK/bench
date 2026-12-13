import { expect, test, type Page, type TestInfo } from "@playwright/test"
import { accountManagerHandlers, gotoWithMockedTauri } from "./mock-tauri"

// These IPC fixtures describe the macOS host even on the Linux CI runner.
test.use({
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

import { fireEvent, render, screen } from "@testing-library/react"
import { describe, expect, it, vi } from "vitest"

import { InstalledPanel } from "../InstalledPanel"

vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string) => key,
    i18n: { language: "en", resolvedLanguage: "en" },
  }),
}))

describe("InstalledPanel", () => {
  it("disables open and enable for revoked extensions and displays storage breakdown on demand", () => {
    const onLoadStorage = vi.fn()
    const baseProps = {
      items: [
        {
          id: "revoked-ext",
          version: "1.0.0",
          displayEn: "Revoked Ext",
          displayZh: "已吊销扩展",
          distribution: "market" as const,
          enabled: false,
          compatible: true,
          revoked: true,
        },
      ],
      loading: false,
      error: null,
      busyIds: [],
      updates: {},
      repairs: new Set<string>(),
      storageById: {
        "revoked-ext": {
          codeBytes: 2048,
          configBytes: 512,
          userDataBytes: 4096,
          cacheBytes: 1024,
          sharedRuntimeBytes: 0,
        },
      },
      onLoadStorage,
      onBrowse: vi.fn(),
      updating: () => false,
      onRefresh: vi.fn(),
      onOpen: vi.fn(),
      onToggleEnabled: vi.fn(),
      onUpdate: vi.fn(),
      onUninstall: vi.fn(),
    }

    render(<InstalledPanel {...baseProps} />)

    expect(screen.getByText("extensionCenter.market.revoked")).toBeTruthy()
    expect(
      (screen.getByRole("button", { name: "extensionCenter.open" }) as HTMLButtonElement).disabled,
    ).toBe(true)
    expect(
      (screen.getByRole("button", { name: "extensionCenter.enable" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true)

    fireEvent.click(screen.getByRole("button", { name: "extensionCenter.storage.toggle" }))
    expect(screen.getByText(/extensionCenter\.storage\.code/)).toBeTruthy()
    expect(screen.getByText(/extensionCenter\.storage\.total/)).toBeTruthy()
  })

  it("renders a skeleton during initial load", () => {
    const { container } = render(
      <InstalledPanel
        items={[]}
        loading={true}
        error={null}
        busyIds={[]}
        updates={{}}
        repairs={new Set()}
        onBrowse={vi.fn()}
        updating={() => false}
        onRefresh={vi.fn()}
        onOpen={vi.fn()}
        onToggleEnabled={vi.fn()}
        onUpdate={vi.fn()}
        onUninstall={vi.fn()}
      />,
    )
    expect(container.querySelector('[aria-busy="true"]')).toBeTruthy()
  })
})

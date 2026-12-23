import { act, fireEvent, render, screen, waitFor } from "@testing-library/react"
import { expect, it, vi } from "vitest"
import { RuntimeManager } from "./RuntimeManager"
import { manageRuntime } from "@/lib/tauri/commands/extension-center"
import { listenToPlatformEvent } from "@/platform/events"
vi.mock("@/platform/events", () => ({ listenToPlatformEvent: vi.fn() }))
vi.mock("@/lib/tauri/commands/extension-center", () => ({ manageRuntime: vi.fn() }))
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "en" } }),
}))
it("reports real download bytes for the requested runtime and releases its listener", async () => {
  const report = {
    plugins: { demo: { version: "1", required: ["python"], optional: [] } },
    rows: [{ asset: { id: "python", version: "1", bytes: 400 }, ready: false, users: [] }],
  } as unknown as Awaited<ReturnType<typeof manageRuntime>>
  const off = vi.fn()
  vi.mocked(listenToPlatformEvent).mockResolvedValue(off)
  let complete!: (value: typeof report) => void
  vi.mocked(manageRuntime)
    .mockResolvedValueOnce(report)
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          complete = resolve
        }),
    )
  const proceed = vi.fn()
  render(
    <RuntimeManager request={{ id: "demo", version: "1" }} close={vi.fn()} proceed={proceed} />,
  )
  const button = await screen.findByText("extensionCenter.runtime.continue")
  fireEvent.click(button)
  await waitFor(() => expect(manageRuntime).toHaveBeenCalledWith("install", ["python"]))
  const listener = vi.mocked(listenToPlatformEvent).mock.calls[0][1]
  act(() =>
    listener({
      event: "bench-runtime-progress",
      id: 1,
      payload: { id: "python", stage: "download", received: 100, total: 400 },
    }),
  )
  expect((screen.getByRole("progressbar") as HTMLProgressElement).position).toBe(0.25)
  await act(async () => complete(report))
  expect(off).toHaveBeenCalledOnce()
  expect(proceed).toHaveBeenCalledWith("demo", "1")
})

it("counts verified reuse and cache separately, leaving missing package size unknown", async () => {
  const rows = ["python", "services", "ffmpeg"].map((id, index) => ({
    asset: { id, version: "1", bytes: 100 * (index + 1) },
    ready: index === 0,
    cached: index === 1,
    size: 100,
    users: [],
  }))
  const report = {
    plugins: { demo: { version: "1", required: ["python", "services"], optional: ["ffmpeg"] } },
    rows,
  } as unknown as Awaited<ReturnType<typeof manageRuntime>>
  vi.mocked(manageRuntime).mockResolvedValueOnce(report)
  const props = { request: { id: "demo", version: "1" }, close: vi.fn(), proceed: vi.fn() }
  const view = render(<RuntimeManager {...props} />)
  const value = (key: string) =>
    screen.getByText("extensionCenter.runtime." + key).nextElementSibling?.textContent
  await screen.findByText("extensionCenter.runtime.netBytes")
  expect(value("netBytes")).toBe("extensionCenter.runtime.unknownSize")
  expect(value("reuseCount")).toBe("1")
  expect(value("fromCache")).toBe("1")
  view.rerender(<RuntimeManager {...props} packageBytes={120} />)
  expect(value("netBytes")).toBe("120 B")
  fireEvent.click(screen.getByRole("checkbox"))
  expect(value("netBytes")).toBe("420 B")
})

import { FloatingNotice } from "@/components/common/FloatingNotice"
import { useEffect, useMemo, useRef, useState } from "react"
import { useTranslation } from "react-i18next"
import {
  ChevronLeft,
  ChevronRight,
  FileCode2,
  Loader2,
  RefreshCw,
  Search,
  Server,
  UserRound,
} from "lucide-react"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { AppAuthorizeSection } from "@/features/system-settings/components/sections/AppAuthorizeSection"
import { SettingsSectionState } from "@/features/system-settings/components/SettingsSectionState"
import {
  useLaunchServices,
  type LaunchGroup,
} from "@/features/system-settings/hooks/useLaunchServices"

const groups = [
  { id: "agents", label: "systemSettings.login.launchAgents", icon: UserRound },
  { id: "daemons", label: "systemSettings.login.launchDaemons", icon: Server },
] as const

export function AdvancedSection({ initialGroup }: { initialGroup: LaunchGroup }) {
  const { t } = useTranslation()
  const [group, setGroup] = useState(initialGroup)
  const { items, loading, error, refresh, available } = useLaunchServices(group)
  const [query, setQuery] = useState("")
  const [page, setPage] = useState(0)
  const [pageSize, setPageSize] = useState(8)
  const list = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!list.current || typeof ResizeObserver === "undefined") return
    const observer = new ResizeObserver(([entry]) => {
      if (entry.contentRect.height > 0)
        setPageSize(Math.max(1, Math.floor(entry.contentRect.height / 44)))
    })
    observer.observe(list.current)
    return () => observer.disconnect()
  }, [])

  const rows = useMemo(() => {
    const needle = query.trim().toLowerCase()
    return (items ?? []).filter(
      (item) =>
        !needle ||
        item.name.toLowerCase().includes(needle) ||
        item.path.toLowerCase().includes(needle),
    )
  }, [items, query])
  const last = Math.max(0, Math.ceil(rows.length / pageSize) - 1)
  const index = Math.min(page, last)
  const start = index * pageSize
  const filterLabel = t("systemSettings.advanced.filter")
  const empty =
    group === "agents" ? t("systemSettings.login.noAgents") : t("systemSettings.login.noDaemons")

  return (
    <div className="flex h-full min-h-0 min-w-0 flex-col gap-4">
      <AppAuthorizeSection />
      <Tabs
        value={group}
        onValueChange={(value) => {
          if (value !== "agents" && value !== "daemons") return
          setGroup(value)
          setQuery("")
          setPage(0)
        }}
        className="min-h-0 flex-1 gap-0"
      >
        <div className="flex shrink-0 flex-wrap items-center gap-2 pb-3">
          <TabsList aria-label={t("systemSettings.advanced.services")}>
            {groups.map(({ id, label, icon: Icon }) => (
              <TabsTrigger key={id} value={id} className="px-3 text-xs">
                <Icon aria-hidden="true" />
                {t(label)}
              </TabsTrigger>
            ))}
          </TabsList>
          <div className="relative ml-auto max-w-64 min-w-32 flex-1">
            <Search className="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2" />
            <Input
              type="search"
              className="h-8 pl-8 text-xs"
              placeholder={filterLabel}
              aria-label={filterLabel}
              value={query}
              onChange={(event) => {
                setQuery(event.target.value)
                setPage(0)
              }}
            />
          </div>
          <Button
            variant="outline"
            size="icon"
            aria-label={t("common.refresh")}
            title={t("common.refresh")}
            disabled={loading || !available}
            onClick={() => void refresh()}
          >
            {loading ? <Loader2 className="animate-spin" /> : <RefreshCw />}
          </Button>
        </div>
        <TabsContent
          value={group}
          className="bg-card flex min-h-0 flex-col overflow-hidden rounded-lg border"
        >
          {error && (
            <FloatingNotice>
              {" "}
              <div className="shrink-0 p-2">
                <SettingsSectionState status="error" error={error} onRetry={() => void refresh()}>
                  {null}
                </SettingsSectionState>
              </div>
            </FloatingNotice>
          )}
          <div ref={list} aria-busy={loading} className="min-h-0 flex-1 overflow-y-auto">
            {!available ? (
              <p className="text-muted-foreground p-6 text-center text-sm">
                {t("systemSettings.advanced.desktopOnly")}
              </p>
            ) : !items && loading ? (
              <div role="status" aria-label={t("common.loading")} className="space-y-4 p-4">
                {Array.from({ length: pageSize }, (_, i) => (
                  <div key={i} className="bg-muted h-6 rounded motion-safe:animate-pulse" />
                ))}
              </div>
            ) : rows.length === 0 ? (
              !error && (
                <p className="text-muted-foreground p-6 text-center text-sm">
                  {query.trim() ? t("systemSettings.search.noResults") : empty}
                </p>
              )
            ) : (
              <ul key={group + index} className="divide-y">
                {rows.slice(start, start + pageSize).map(({ name, path }) => (
                  <li
                    key={path}
                    className="hover:bg-muted/50 flex h-[44px] items-center gap-3 px-3"
                  >
                    <FileCode2
                      aria-hidden="true"
                      className="text-muted-foreground size-4 shrink-0"
                    />
                    <span title={name} className="min-w-0 flex-1 truncate text-sm font-medium">
                      {name || t("common.unknown")}
                    </span>
                    <span
                      title={path}
                      dir="rtl"
                      className="text-muted-foreground w-[50%] truncate text-right font-mono text-xs"
                    >
                      <bdi dir="ltr">{path}</bdi>
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </div>
          {items && (
            <div className="text-muted-foreground flex shrink-0 items-center gap-2 border-t px-3 py-2 text-xs tabular-nums">
              <span className="mr-auto" role="status">
                {t("systemSettings.advanced.range", {
                  start: rows.length ? start + 1 : 0,
                  end: Math.min(start + pageSize, rows.length),
                  total: rows.length,
                })}
              </span>
              <Button
                variant="outline"
                size="icon-xs"
                aria-label={t("systemSettings.advanced.previous")}
                title={t("systemSettings.advanced.previous")}
                disabled={index === 0}
                onClick={() => setPage(index - 1)}
              >
                <ChevronLeft />
              </Button>
              <span>{t("systemSettings.advanced.page", { page: index + 1, total: last + 1 })}</span>
              <Button
                variant="outline"
                size="icon-xs"
                aria-label={t("systemSettings.advanced.next")}
                title={t("systemSettings.advanced.next")}
                disabled={index === last}
                onClick={() => setPage(index + 1)}
              >
                <ChevronRight />
              </Button>
            </div>
          )}
        </TabsContent>
      </Tabs>
    </div>
  )
}

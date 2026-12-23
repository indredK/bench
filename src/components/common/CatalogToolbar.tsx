import { useEffect, useRef, useState } from "react"
import { Check, Search, X } from "lucide-react"
import { useTranslation } from "react-i18next"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"

const empty = { query: "", updates: false }

export function useCatalogFilter(tab: string, scope?: string | null) {
  const [state, setState] = useState<{
    scope?: string | null
    filters: Record<string, typeof empty>
  }>({ scope, filters: {} })
  // Drop private searches on lock or source change before rendering the new catalog.
  if (state.scope !== scope) setState({ scope, filters: {} })
  const value = state.scope === scope ? (state.filters[tab] ?? empty) : empty
  const terms = value.query.trim().toLowerCase().split(/\s+/)
  return {
    ...value,
    active: Boolean(value.query.trim()) || value.updates,
    change: (next: typeof empty) =>
      setState((prev) =>
        prev.scope === scope ? { scope, filters: { ...prev.filters, [tab]: next } } : prev,
      ),
    matches: (updatable: boolean, ...fields: (string | null | undefined)[]) => {
      if (value.updates && !updatable) return false
      if (!terms[0]) return true
      const text = fields.join(" ").toLowerCase()
      return terms.every((term) => text.includes(term))
    },
  }
}

type Props = { filter: ReturnType<typeof useCatalogFilter>; count: number; total: number }

export function CatalogToolbar({ filter, count, total }: Props) {
  const { t } = useTranslation()
  const input = useRef<HTMLInputElement>(null)
  useEffect(() => {
    const focus = (event: KeyboardEvent) => {
      if (
        !(event.metaKey || event.ctrlKey) ||
        event.key.toLowerCase() !== "f" ||
        event.altKey ||
        event.shiftKey ||
        event.defaultPrevented ||
        document.querySelector('[role="dialog"],[role="alertdialog"]')
      )
        return
      event.preventDefault()
      input.current?.select()
    }
    window.addEventListener("keydown", focus)
    return () => window.removeEventListener("keydown", focus)
  }, [])
  return (
    <div className="flex h-8 shrink-0 items-center gap-3">
      <div className="relative max-w-sm min-w-0 flex-1">
        <Search
          aria-hidden
          className="text-muted-foreground pointer-events-none absolute top-2 left-2.5 size-4"
        />
        <Input
          ref={input}
          type="text"
          role="searchbox"
          aria-label={t("catalog.search")}
          placeholder={t("catalog.search")}
          className="h-8 px-8"
          value={filter.query}
          onChange={(e) => filter.change({ updates: filter.updates, query: e.target.value })}
          onKeyDown={(e) => {
            if (e.key === "Escape" && !e.nativeEvent.isComposing) {
              e.stopPropagation()
              filter.change(empty)
            }
          }}
        />
        {filter.query && (
          <button
            type="button"
            aria-label={t("catalog.clear")}
            className="hover:bg-muted absolute top-1 right-1 rounded p-1"
            onClick={() => {
              filter.change({ query: "", updates: filter.updates })
              input.current?.focus()
            }}
          >
            <X size={16} />
          </button>
        )}
      </div>
      <Button
        size="sm"
        variant={filter.updates ? "secondary" : "outline"}
        aria-pressed={filter.updates}
        onClick={() => filter.change({ query: filter.query, updates: !filter.updates })}
      >
        <span
          aria-hidden
          className={`grid size-4 place-items-center rounded border ${filter.updates ? "border-primary bg-primary text-primary-foreground" : "border-muted-foreground"}`}
        >
          {filter.updates && <Check className="size-3" strokeWidth={3} />}
        </span>
        {t("catalog.updates")}
      </Button>
      <span role="status" className="text-muted-foreground ml-auto text-xs tabular-nums">
        {count} / {total}
      </span>
    </div>
  )
}

export function CatalogEmpty({ filter }: Pick<Props, "filter">) {
  const { t } = useTranslation()
  return (
    <div className="text-muted-foreground flex flex-col items-center gap-3 rounded-lg border border-dashed py-10 text-sm">
      {t("catalog.noResults")}
      <Button size="sm" variant="outline" onClick={() => filter.change(empty)}>
        {t("catalog.reset")}
      </Button>
    </div>
  )
}

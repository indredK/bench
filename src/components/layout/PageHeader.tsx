/** Shared navigation and actions. Keep the page name available to assistive technology. */
import type { ReactNode } from "react"

import { cn } from "@/lib/utils"

export interface PageNavItem<T extends string = string> {
  id: T
  label: string
  icon: ReactNode
  /** 右上角计数/提示（如「可更新 2」）；0 / undefined 不显示。 */
  badge?: number
}

export function PageHeader({
  title,
  nav,
  actions,
  className,
}: {
  title: string
  /** 页内导航，传 `<PageTabs />`。 */
  nav?: ReactNode
  /** 右侧操作区。 */
  actions?: ReactNode
  className?: string
}) {
  const heading = <h1 className="sr-only">{title}</h1>
  if (!nav && !actions) return heading
  return (
    <header className={cn("flex h-12 shrink-0 items-center gap-2 border-b xl:gap-4", className)}>
      {heading}
      {nav ? <div className="flex h-full min-w-0 flex-1 items-stretch">{nav}</div> : null}
      {actions ? <div className="ml-auto flex shrink-0 items-center gap-2">{actions}</div> : null}
    </header>
  )
}

/** 标题栏内的页内导航：下划线 Tab，选中项底线压住标题栏的分隔线。 */
export function PageTabs<T extends string>({
  items,
  value,
  onChange,
  ariaLabel,
}: {
  items: PageNavItem<T>[]
  value: T
  onChange: (id: T) => void
  ariaLabel: string
}) {
  return (
    <div
      role="tablist"
      aria-label={ariaLabel}
      className="flex h-full min-w-0 items-stretch gap-1 overflow-x-auto overflow-y-hidden"
    >
      {items.map((item) => {
        const active = item.id === value
        return (
          <button
            key={item.id}
            title={item.label}
            type="button"
            role="tab"
            aria-selected={active}
            tabIndex={active ? 0 : -1}
            onKeyDown={(event) => {
              const index = items.indexOf(item)
              const next = {
                ArrowRight: (index + 1) % items.length,
                ArrowLeft: (index + items.length - 1) % items.length,
                Home: 0,
                End: items.length - 1,
              }[event.key]
              if (typeof next !== "number") return
              event.preventDefault()
              event.currentTarget.parentElement
                ?.querySelectorAll<HTMLButtonElement>('[role="tab"]')
                [next]?.focus()
              onChange(items[next].id)
            }}
            onClick={() => onChange(item.id)}
            className={cn(
              "relative flex w-28 shrink-0 items-center justify-center gap-1.5 border-b-2 px-1 text-xs font-medium whitespace-nowrap transition-colors xl:w-32 [&_svg]:size-3.5 [&_svg]:shrink-0",
              active
                ? "border-primary text-primary"
                : "text-muted-foreground hover:text-foreground hover:border-border border-transparent",
            )}
          >
            {item.icon}
            <span className="truncate">{item.label}</span>
            {!!item.badge ? (
              <span
                aria-hidden={!item.badge}
                className="bg-primary text-primary-foreground inline-flex shrink-0 items-center justify-center rounded-full px-1 text-[10px] leading-4 font-semibold aria-hidden:invisible"
              >
                {item.badge > 99 ? "99+" : item.badge}
              </span>
            ) : null}
          </button>
        )
      })}
    </div>
  )
}

/** 页面骨架：标题栏固定，主体占满剩余高度。 */
export function PageShell({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div
      data-slot="page-shell"
      className={cn("flex h-full min-h-0 min-w-0 flex-col gap-3", className)}
    >
      {children}
    </div>
  )
}

/** 页面主体：唯一的滚动容器；内容放得下时不出现滚动条。 */
export function PageBody({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <div className={cn("min-h-0 flex-1 [scrollbar-gutter:stable] overflow-y-auto", className)}>
      {children}
    </div>
  )
}

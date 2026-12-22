/**
 * SettingGroup / 设置分组: group container; 分组容器.
 */
import type { ReactNode } from "react"
import { ExternalLink } from "lucide-react"
import { cn } from "@/lib/utils"

interface SettingGroupProps {
  title: string
  children: ReactNode
  className?: string
  contentClassName?: string
  onTitleClick?: () => void
}

export function SettingGroup({
  title,
  children,
  className,
  contentClassName,
  onTitleClick,
}: SettingGroupProps) {
  return (
    <div className={cn("space-y-1", className)}>
      <h3 className="text-muted-foreground mb-2 text-xs font-semibold tracking-wider uppercase">
        {onTitleClick ? (
          <button
            type="button"
            className="hover:text-foreground flex items-center gap-1.5"
            onClick={onTitleClick}
          >
            {title}
            <ExternalLink size={13} />
          </button>
        ) : (
          title
        )}
      </h3>
      <div className={cn("bg-card space-y-0 rounded-lg border p-3", contentClassName)}>
        {children}
      </div>
    </div>
  )
}

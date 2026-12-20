import { useState, type ReactNode } from "react"
import { createPortal } from "react-dom"
import { X } from "lucide-react"
import { useTranslation } from "react-i18next"

/** Keep region feedback outside scrolling panels and transformed page transitions. */
export function FloatingNotice({
  children,
  dismissible = true,
}: {
  children: ReactNode
  dismissible?: boolean
}) {
  const { t } = useTranslation()
  const [hidden, setHidden] = useState(false)
  if (hidden) return null
  return createPortal(
    <div className="bg-popover text-popover-foreground pointer-events-auto flex shrink-0 items-start gap-1 rounded-lg border p-2 shadow-lg">
      <div className="min-w-0 flex-1 self-center [overflow-wrap:anywhere] [&>*]:mb-0">
        {children}
      </div>
      {dismissible && (
        <button
          type="button"
          className="hover:bg-muted rounded p-1"
          aria-label={t("common.close")}
          onClick={() => setHidden(true)}
        >
          <X size={14} />
        </button>
      )}
    </div>,
    document.getElementById("page-notices") ?? document.body,
  )
}

const MAX_RELEASE_NOTES_LENGTH = 20_000

/** A GitHub release body doubles as latest.json.notes. Only explicit level-two
 * language headings select a section. Keep preambles and shared sections. */
export function selectReleaseNotes(body: string | null | undefined, language: string) {
  const text = body?.trim().slice(0, MAX_RELEASE_NOTES_LENGTH * 3) ?? ""
  const preferred = /^zh(?:-|$)/i.test(language) ? "zh" : "en"
  const sections: { language: "zh" | "en" | null; lines: string[] }[] = []
  let section: (typeof sections)[number] = { language: null, lines: [] }
  sections.push(section)
  let fence = ""
  for (const line of text.split(/\r?\n/)) {
    const delimiter = /^ {0,3}(`{3,}|~{3,})/.exec(line)?.[1]
    if (delimiter) {
      if (!fence) fence = delimiter
      else if (delimiter.startsWith(fence) && line.trim() === delimiter) fence = ""
    }
    if (!fence && /^##\s+/.test(line)) {
      const heading = line.slice(2).trim().toLowerCase()
      const lang = /^(?:中文|简体中文|zh|zh-cn|zh-hans)$/.test(heading)
        ? "zh"
        : /^(?:english|en|en-us|en-gb)$/.test(heading)
          ? "en"
          : null
      section = { language: lang, lines: [] }
      sections.push(section)
      if (lang) continue
    }
    section.lines.push(line)
  }

  const hasText = (lang: string) =>
    sections.some((item) => item.language === lang && item.lines.some((line) => line.trim()))
  const chosen = hasText(preferred) ? preferred : preferred === "zh" ? "en" : "zh"
  const localized = hasText(chosen)
  const notes = localized
    ? sections
        .filter((item) => !item.language || item.language === chosen)
        .flatMap((item) => item.lines)
        .join("\n")
        .trim()
    : text
  return {
    text: notes.slice(0, MAX_RELEASE_NOTES_LENGTH),
    fallback: localized && chosen !== preferred ? chosen : null,
    truncated:
      notes.length > MAX_RELEASE_NOTES_LENGTH ||
      (body?.trim().length ?? 0) > MAX_RELEASE_NOTES_LENGTH * 3,
  }
}

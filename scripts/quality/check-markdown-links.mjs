#!/usr/bin/env node
// Vendored by bench-quality-cli (feature: markdown).
//
// Zero-dependency cross-platform markdown link checker. lefthook passes the
// staged markdown files as arguments (`{staged_files}`); this script
//   - ignores paths that no longer exist (deletions reach us from the
//     changed-path dispatcher, never from lefthook's file list),
//   - falls back to git change discovery when called without arguments,
//   - supports `--all` for a full sweep (used after a doc is deleted/renamed),
//   - reads `.markdown-link-check.json` (`ignorePatterns`, `replacementPatterns`)
//     and checks local relative targets without external parser dependencies,
//   - ignores fenced code blocks, inline code spans, and HTML comments, and
//   - never inspects a stale list: candidates come from git, NUL separated.
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { gitOutput, stagedChanges } from "./git-changes.mjs";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");

const DEFAULT_CONFIG = {
  ignorePatterns: [{ pattern: "^https?://" }, { pattern: "^mailto:" }, { pattern: "^#" }],
  replacementPatterns: [],
};

// URI schemes that are never local filesystem paths (in addition to ignorePatterns).
const NON_FILE_SCHEME_RE = /^[a-zA-Z][a-zA-Z0-9+.-]*:/;

function allTrackedMarkdown(cwd) {
  return gitOutput(["ls-files", "-z", "*.md"], { cwd }).split("\0").filter(Boolean);
}

export function collectCandidates({ cwd = repoRoot, args = [] } = {}) {
  const all = args.includes("--all");
  const explicit = args.filter((argument) => !argument.startsWith("--"));
  if (all) return allTrackedMarkdown(cwd);
  if (explicit.length > 0) return explicit;
  return stagedChanges({ cwd, filter: "ACMR" })
    .filter((change) => change.path.endsWith(".md"))
    .map((change) => change.path);
}

/** Load and compile `.markdown-link-check.json` patterns. */
export function loadLinkCheckConfig(configPath) {
  let raw = DEFAULT_CONFIG;
  if (configPath && existsSync(configPath)) {
    raw = JSON.parse(readFileSync(configPath, "utf8"));
  }
  const ignorePatterns = (raw.ignorePatterns ?? DEFAULT_CONFIG.ignorePatterns)
    .filter((entry) => entry && typeof entry.pattern === "string")
    .map((entry) => new RegExp(entry.pattern));
  const replacementPatterns = (raw.replacementPatterns ?? [])
    .filter((entry) => entry && typeof entry.pattern === "string" && typeof entry.replacement === "string")
    .map((entry) => ({ regex: new RegExp(entry.pattern), replacement: entry.replacement }));
  return { ignorePatterns, replacementPatterns };
}

/**
 * Strip fenced code blocks (``` / ~~~), HTML comments, and inline code spans
 * while preserving line breaks so reported line numbers stay accurate.
 */
function stripNonLinkRegions(markdown) {
  const lines = markdown.split(/\r?\n/);
  let fenceChar = null;
  let fenceLength = 0;

  const withoutFences = lines.map((line) => {
    if (fenceChar === null) {
      const open = /^\s{0,3}(`{3,}|~{3,})/.exec(line);
      if (open) {
        fenceChar = open[1][0];
        fenceLength = open[1].length;
        return "";
      }
      return line;
    }
    const closeRe = new RegExp(`^\\s{0,3}${fenceChar}{${fenceLength},}\\s*$`);
    if (closeRe.test(line)) {
      fenceChar = null;
      fenceLength = 0;
    }
    return "";
  });

  // Preserve newlines inside HTML comments.
  let text = withoutFences.join("\n").replace(/<!--[\s\S]*?-->/g, (match) => match.replace(/[^\n]/g, " "));

  // Strip inline code spans (`...`, ``...``, etc.) while preserving newlines.
  let result = "";
  let index = 0;
  while (index < text.length) {
    if (text[index] === "`") {
      let tickEnd = index;
      while (tickEnd < text.length && text[tickEnd] === "`") tickEnd += 1;
      const tickLen = tickEnd - index;
      const closeToken = "`".repeat(tickLen);
      let search = tickEnd;
      let found = -1;
      while (search < text.length) {
        const candidate = text.indexOf(closeToken, search);
        if (candidate === -1) break;
        const before = candidate > 0 ? text[candidate - 1] : "";
        const after = candidate + tickLen < text.length ? text[candidate + tickLen] : "";
        if (before !== "`" && after !== "`") {
          found = candidate;
          break;
        }
        search = candidate + 1;
      }
      if (found !== -1) {
        const span = text.slice(index, found + tickLen);
        result += span.replace(/[^\n]/g, " ");
        index = found + tickLen;
        continue;
      }
    }
    result += text[index];
    index += 1;
  }

  return result;
}

/**
 * Parse a markdown link destination starting right after `](`.
 * Supports `<destination with spaces>`, balanced parentheses like `foo_(bar).md`,
 * and optional link titles (`"title"`, `'title'`, `(title)`).
 */
function readInlineDestination(text, startIndex) {
  let index = startIndex;
  while (index < text.length && (text[index] === " " || text[index] === "\t")) index += 1;
  if (index >= text.length || text[index] === ")") return null;

  if (text[index] === "<") {
    const endAngle = text.indexOf(">", index + 1);
    if (endAngle === -1) return null;
    const target = text.slice(index + 1, endAngle).trim();
    const closeParen = text.indexOf(")", endAngle + 1);
    if (closeParen === -1) return null;
    return { target, endIndex: closeParen + 1 };
  }

  let depth = 0;
  let cursor = index;
  while (cursor < text.length) {
    const ch = text[cursor];
    if (ch === "\\" && cursor + 1 < text.length) {
      cursor += 2;
      continue;
    }
    if (ch === "(") {
      depth += 1;
    } else if (ch === ")") {
      if (depth === 0) {
        return { target: text.slice(index, cursor).trim(), endIndex: cursor + 1 };
      }
      depth -= 1;
    } else if (ch === " " || ch === "\t" || ch === "\n" || ch === "\r") {
      // Destination ended; optional title may follow before closing ')'.
      const target = text.slice(index, cursor).trim();
      const closeParen = text.indexOf(")", cursor);
      if (closeParen === -1) return null;
      return { target, endIndex: closeParen + 1 };
    }
    cursor += 1;
  }
  return null;
}

/**
 * Extract link targets with 1-based line numbers from markdown content.
 * Covers inline links/images, reference link definitions, and HTML href/src attributes.
 */
export function extractMarkdownLinks(markdown) {
  const cleaned = stripNonLinkRegions(markdown);
  const links = [];

  const lineOf = (offset) => {
    let line = 1;
    for (let i = 0; i < offset; i += 1) {
      if (cleaned.charCodeAt(i) === 10) line += 1;
    }
    return line;
  };

  // 1. Reference link definitions: [label]: destination "optional title"
  const lines = cleaned.split("\n");
  for (let i = 0; i < lines.length; i += 1) {
    const match = /^\s{0,3}\[[^\]]+\]:\s*(?:<([^>\r\n]+)>|([^\s]+))/.exec(lines[i]);
    if (match) {
      const target = (match[1] ?? match[2] ?? "").trim();
      if (target) links.push({ target, line: i + 1 });
    }
  }

  // 2. Inline markdown links and images: [text](dest) and ![alt](dest)
  // Find every `](` not preceded by an odd number of backslashes.
  let pos = 0;
  while (pos < cleaned.length) {
    const marker = cleaned.indexOf("](", pos);
    if (marker === -1) break;
    let backslashes = 0;
    for (let k = marker - 1; k >= 0 && cleaned[k] === "\\"; k -= 1) backslashes += 1;
    if (backslashes % 2 === 1) {
      pos = marker + 2;
      continue;
    }
    const parsed = readInlineDestination(cleaned, marker + 2);
    if (parsed && parsed.target) {
      links.push({ target: parsed.target, line: lineOf(marker) });
      pos = parsed.endIndex;
    } else {
      pos = marker + 2;
    }
  }

  // 3. HTML tags with href="..." / src="..."
  const tagRe = /<[a-zA-Z][^>]*>/g;
  for (const tagMatch of cleaned.matchAll(tagRe)) {
    const tagText = tagMatch[0];
    const tagLine = lineOf(tagMatch.index);
    const attrRe = /\b(?:href|src)\s*=\s*(?:"([^"]*)"|'([^']*)')/gi;
    for (const attrMatch of tagText.matchAll(attrRe)) {
      const target = (attrMatch[1] ?? attrMatch[2] ?? "").trim();
      if (target) links.push({ target, line: tagLine });
    }
  }

  return links;
}

function resolveLocalTarget(rawTarget, { cwd, fileDir, config }) {
  const trimmed = rawTarget.trim();
  if (!trimmed) return { skipped: true };

  if (config.ignorePatterns.some((pattern) => pattern.test(trimmed))) {
    return { skipped: true };
  }

  let transformed = trimmed;
  let replaced = false;
  for (const { regex, replacement } of config.replacementPatterns) {
    const next = transformed.replace(regex, replacement);
    if (next !== transformed) {
      transformed = next;
      replaced = true;
    }
  }

  if (!transformed || config.ignorePatterns.some((pattern) => pattern.test(transformed))) {
    return { skipped: true };
  }

  // Ignore non-filesystem schemes (e.g. data:, tel:, javascript:, vscode:).
  // Allow Windows drive paths only if someone explicitly wrote one, though repo links are POSIX.
  if (NON_FILE_SCHEME_RE.test(transformed) && !/^[a-zA-Z]:[\\/]/.test(transformed)) {
    return { skipped: true };
  }

  const withoutFragment = transformed.split("#")[0].split("?")[0];
  if (!withoutFragment) return { skipped: true };

  let decoded = withoutFragment;
  try {
    decoded = decodeURIComponent(withoutFragment);
  } catch {
    // Keep raw path when percent-encoding is malformed.
  }

  // Check relative to the markdown file's directory first.
  const fromFile = path.resolve(fileDir, decoded);
  if (existsSync(fromFile)) return { skipped: false, alive: true };

  // When a replacementPattern normalized a leading `/` (repo-root style link),
  // also check relative to the repository root.
  if (replaced || trimmed.startsWith("/")) {
    const fromRoot = path.resolve(cwd, decoded.replace(/^\/+/, ""));
    if (existsSync(fromRoot)) return { skipped: false, alive: true };
  }

  return { skipped: false, alive: false, target: trimmed };
}

export function checkMarkdownLinks({ cwd = repoRoot, args = [], quiet = false } = {}) {
  const configPath = path.join(cwd, ".markdown-link-check.json");
  const candidates = [...new Set(collectCandidates({ cwd, args }))].sort();
  const existing = candidates.filter((candidate) => existsSync(path.join(cwd, candidate)));
  const skipped = candidates.filter((candidate) => !existing.includes(candidate));
  if (existing.length === 0) {
    if (!quiet) console.log("Markdown link check: no markdown files to inspect.");
    return { ok: true, checked: 0, skipped, failures: [] };
  }

  const config = loadLinkCheckConfig(existsSync(configPath) ? configPath : null);
  const failures = [];

  for (const file of existing) {
    const fullPath = path.join(cwd, file);
    const fileDir = path.dirname(fullPath);
    const content = readFileSync(fullPath, "utf8");
    const links = extractMarkdownLinks(content);
    const dead = [];

    for (const { target, line } of links) {
      const outcome = resolveLocalTarget(target, { cwd, fileDir, config });
      if (!outcome.skipped && !outcome.alive) {
        dead.push(`  ✖ line ${line}: ${outcome.target} (not found)`);
      }
    }

    if (dead.length > 0) {
      failures.push({ file, status: 1, output: dead.join("\n") });
    } else if (!quiet) {
      console.log(`  ✔ ${file}`);
    }
  }

  return { ok: failures.length === 0, checked: existing.length, skipped, failures };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const result = checkMarkdownLinks({ args: process.argv.slice(2) });
  for (const failure of result.failures) {
    console.error(`\n${failure.file} (exit ${failure.status}):`);
    console.error(failure.output);
  }
  if (!result.ok) {
    console.error(
      `\nMarkdown link check failed: ${result.failures.length}/${result.checked} file(s) contain dead links.`,
    );
    process.exit(1);
  }
  console.log(
    `Markdown link check passed: ${result.checked} file(s) inspected${result.skipped.length ? `, ${result.skipped.length} missing path(s) ignored` : ""}.`,
  );
}

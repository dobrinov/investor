// The little Markdown a model writes, as safe HTML: bold, bullets, headings
// tables and links. Everything is escaped first; output keeps its line breaks for
// `white-space: pre-wrap`, except inside tables.

const escape = (text: string) => text.replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]!)

// Web links only, as [text](https://…) or a bare address; the app opens
// them in the browser. Trailing punctuation stays outside the link.
const LINK = /\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)|(https?:\/\/[^\s<]*[^\s<.,;:!?)\]])/g
const anchor = (href: string, label: string) => `<a href="${href}" class="md-link" target="_blank" rel="noopener noreferrer">${label}</a>`
const links = (text: string) => text.replace(LINK, (_, label: string | undefined, href: string | undefined, bare: string | undefined) => (bare ? anchor(bare, bare) : anchor(href!, label!)))

const inline = (text: string) => links(text).replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>').replace(/`([^`]+)`/g, '<code>$1</code>')

const cells = (line: string) =>
  line
    .trim()
    .replace(/^\|/, '')
    .replace(/\|$/, '')
    .split('|')
    .map((c) => c.trim())

const isRule = (line: string) => /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/.test(line)

function table(rows: string[]): string {
  const [head, , ...body] = rows
  const numeric = (c: string) => /^[-+−]?[\d\s.,  ]+%?$/.test(c) && /\d/.test(c)
  const th = cells(head).map((c) => `<th>${inline(c)}</th>`).join('')
  const tr = body.map((r) => `<tr>${cells(r).map((c) => `<td${numeric(c) ? ' class="n"' : ''}>${inline(c)}</td>`).join('')}</tr>`).join('')
  return `<div class="md-table"><table><thead><tr>${th}</tr></thead><tbody>${tr}</tbody></table></div>`
}

export function markdown(text: string): string {
  const lines = escape(text).split('\n')
  const out: string[] = []
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]
    // A table: a row of cells, then a rule like |---|---|.
    if (line.trim().startsWith('|') && i + 1 < lines.length && isRule(lines[i + 1])) {
      const rows = [line, lines[i + 1]]
      let j = i + 2
      while (j < lines.length && lines[j].trim().startsWith('|')) rows.push(lines[j++])
      out.push(table(rows))
      i = j - 1
      continue
    }
    const heading = /^#{1,4}\s+(.*)$/.exec(line)
    if (heading) {
      out.push(`<strong>${inline(heading[1])}</strong>`)
      continue
    }
    out.push(inline(line.replace(/^(\s*)[-*] /, '$1• ')))
  }
  // No line break right before or after a table.
  return out.join('\n').replace(/\n?(<div class="md-table">[\s\S]*?<\/div>)\n?/g, '$1')
}

/** A question the model asks, answered on its own, with choices or not. */
export interface Question {
  question: string
  options: string[]
}

/** The questions in a ```questions block: a list, or {"questions": [...]}. */
export function questions(json: string): Question[] | null {
  try {
    const data = JSON.parse(json) as unknown
    const list = Array.isArray(data) ? data : (data as { questions?: unknown })?.questions
    if (!Array.isArray(list)) return null
    const out = list
      .map((q) => (typeof q === 'string' ? { question: q, options: [] } : { question: String((q as Question)?.question ?? ''), options: Array.isArray((q as Question)?.options) ? (q as Question).options.map(String).filter(Boolean).slice(0, 6) : [] }))
      .filter((q) => q.question.trim())
    return out.length ? out : null
  } catch {
    return null
  }
}

export const QUESTIONS_GUIDE = `When you need answers from the person (more than one question, or a question with clear choices), put the questions in a fenced block instead of a numbered list: three backticks and the word questions, then JSON like [{"question": "What is it for?", "options": ["Retirement", "A house in 5 years"]}, {"question": "How much can you add each month?"}], then three backticks. Keep each question short and give the context before the block; "options" are optional short answers they can pick (they can always write their own). Ask at most four at a time. Their answers come back as one message.`

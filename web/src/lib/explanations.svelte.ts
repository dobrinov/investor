// Why prices moved, as Claude found it. Kept while the app is open, never in
// the file, and tied to the two prices compared: new prices need a new look.
import type { Explanation } from './claude'
import type { PriceChange } from './positioning'

const found = $state<Record<string, Explanation>>({})

const keyOf = (c: PriceChange) => [c.symbol, c.currency, c.from.date, c.from.price, c.to.date, c.to.price].join('|')

export const explanationOf = (c: PriceChange): Explanation | undefined => found[keyOf(c)]

export function keepExplanations(changes: PriceChange[], list: Explanation[]): void {
  for (const c of changes) {
    const e = list.find((x) => x.symbol === c.symbol)
    if (e) found[keyOf(c)] = e
  }
}

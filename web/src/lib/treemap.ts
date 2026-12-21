// A squarified treemap: rectangles whose areas follow the values, kept as
// close to square as possible (Bruls, Huizing and van Wijk, 2000).

export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

function worst(row: number[], side: number): number {
  const sum = row.reduce((a, b) => a + b, 0)
  const max = Math.max(...row)
  const min = Math.min(...row)
  return Math.max((side * side * max) / (sum * sum), (sum * sum) / (side * side * min))
}

/** Lays out `values` (any order, all positive) in `box`; rectangles come back in the same order. */
export function squarify(values: number[], box: Rect): Rect[] {
  const total = values.reduce((a, b) => a + b, 0)
  const out: Rect[] = values.map(() => ({ x: box.x, y: box.y, w: 0, h: 0 }))
  if (total <= 0 || box.w <= 0 || box.h <= 0) return out
  const scale = (box.w * box.h) / total
  const order = values.map((v, i) => ({ i, a: v * scale })).filter((x) => x.a > 0).sort((p, q) => q.a - p.a)
  let free = { ...box }
  let k = 0
  while (k < order.length) {
    const side = Math.min(free.w, free.h)
    const row = [order[k]]
    k++
    while (k < order.length && worst([...row, order[k]].map((r) => r.a), side) <= worst(row.map((r) => r.a), side)) {
      row.push(order[k])
      k++
    }
    const sum = row.reduce((s, r) => s + r.a, 0)
    if (free.w >= free.h) {
      // A column on the left.
      const w = sum / free.h
      let y = free.y
      for (const r of row) {
        const h = r.a / w
        out[r.i] = { x: free.x, y, w, h }
        y += h
      }
      free = { x: free.x + w, y: free.y, w: free.w - w, h: free.h }
    } else {
      // A row along the top.
      const h = sum / free.w
      let x = free.x
      for (const r of row) {
        const w = r.a / h
        out[r.i] = { x, y: free.y, w, h }
        x += w
      }
      free = { x: free.x, y: free.y + h, w: free.w, h: free.h - h }
    }
  }
  return out
}

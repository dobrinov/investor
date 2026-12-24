# Contract: What Is Sent to Claude

This is the source for the consent screen. A change here raises the consent list version.

| Request | Web | Sent | Never sent |
|---|---|---|---|
| `read` | yes | today's date; each security's symbol, name, ISIN, currency and kind | shares, dates bought, gains, period, amounts |
| `advise` | no | findings; per holding: kind, share, purchase dates with the share bought on each, gain in percent, selling cost in percent; share of cash at brokers; money in bank accounts compared with the holdings, in whole percent (also in `simulate`, `summarise` and `ask`); whether money is added each month, yes or no (also in those three); the outlook before: its date, verdict, reason, findings and dates; period; tax country; current conditions; accepted instruction additions | amounts, units, account, broker or bank names, the person's name, file name |
| `scenarios` | no | as `advise`, with the outlook just made (verdict, both periods, dates, drivers) in place of the one before | as `advise` |
| `simulate` | no | findings; shares; the control limits; what the person typed | as `advise` |
| `summarise` | no | each simulation's inputs, and its results in percent of the starting value | as `advise` |
| `ask` | no | the item asked about with its reasons; findings; shares; what the person typed | as `advise` |
| `look_up` | yes | only the question shown to and approved by the person | everything else |
| `settle` | yes | the question, rule and settle date of due predictions, shown to and approved by the person first | everything else |
| `improve` | no | log entries without amounts, conversations or typed text | as `advise` |

Rules:

1. The core builds the data for every request. The caller cannot add fields.
2. A request with web access is never given data from the `advise` row.
3. Answers are JSON. Symbols neither held nor named by a finding, unknown finding ids, shares that do not add up, dates out of range and texts over 1200 characters are refused with a reason.
4. Answers without web access cite finding ids. An address in their text is shown as plain text.
5. One automatic retry sends the reason for refusal back. After that the person sees the error.

## Answer: `read`

```json
{"findings":[{"id":"f1","text":"The ECB decides on rates on 4 February 2027.","url":"https://example.org/calendar","symbols":["BONDX"],"kind":"date","date":"2027-02-04"}],
 "costs":[{"symbol":"BONDX","percent":"0.07","finding":"f2"}],
 "history":[{"symbol":"WORLD","question":"positive over 1 year","rate":0.74,"years":54,"finding":"f3"}]}
```

## Answer: `advise`

```json
{"verdict":"…",
 "suggestions":[{"symbol":"WORLD","share":55,"why":"…","with_others":[{"symbol":"BONDX","why":"…"}],
   "short":{"question":"Higher in 12 months?","start":74,"years":54,"history":"f3","adjustments":[{"why":"…","points":-6,"findings":["f1"]}]},
   "long":{"question":"…","start":93,"years":54,"adjustments":[]}}],
 "dates":[{"finding":"f1","outcomes":[{"text":"Rates rise","chance":80,"effects":[{"symbol":"BONDX","direction":"hurts","size":"small"}]},{"text":"No change","chance":20,"effects":[]}]}],
 "predictions":[{"question":"…","settles":"2027-03-18","rule":"…","start":60,"years":26,"adjustments":[],"against":["…"],"change_mind":"…"}],
 "notes":[{"kind":"warning","text":"…","symbols":["BONDX"],"findings":["f1"]}]}
```

Since 0.21.0 the answer also has `ahead` (`short` and `long`, each `{title, text}`), `changes` (`{direction: better, worse or same, text}`, dropped when there was no outlook before), `drivers` (2 to 6 of `{title, why, act, from_year, to_year, findings, outcomes}`), `act` on each date `decides` on each view and `aim` on each suggestion (the share to reach with added money; `share` is what trades made now should reach).

Claude does not send the final chance, the action, the cost or the effect on the mix. The core works them out.

## Answer: `scenarios`

```json
{"periods":[{"months":12,"events":[{"text":"The ECB raises rates","date":"2027-02-04","chance":60,"shift_yes":[0,0,0.4,0.2,0,0],"shift_no":[0,0,-0.5,0,0,0]}],
  "scenarios":[{"name":"…","set":["yes"],"chance":60,"summary":"…"}]}]}
```

Both periods are needed. Refused: two scenarios of a period that can both come true, chances of a period above 100%, scenarios with an event that add up to more than the event's own chance (2 points of rounding allowed), and days outside the period. The app sets the mix and works out the results.

## Answer: `simulate`

```json
{"simulations":[{"name":"Rates rise","shares":{"WORLD":60,"BONDX":20,"":20},"months":12,"parts":3,"commission":"2","gap":0.1,
  "conditions":[{"text":"The ECB raises rates by March","date":"2027-03-18","chance":80,"set":"yes","shift_yes":[0,0,1,0.3,0,0],"shift_no":[0,0,-0.4,0,0,0]}],"joint":80}]}
```

`summarise` answers with `{"summaries":[{"id","text"}],"pick":{"id","why"}}`.

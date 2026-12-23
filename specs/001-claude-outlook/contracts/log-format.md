# Contract: `{name}.invest.log`

UTF-8 JSON Lines. One entry per line, ending in a line break. Lines are only added. Unknown fields and kinds are kept and ignored, so later versions can add to them.

**Not encrypted.** It shows which securities are held and in what shares.

Every line has `v` (format version, 1), `id`, `kind`, `made` (UTC time), `app`, `model` and `instructions`.

| `kind` | Written when | Adds |
|---|---|---|
| `outlook` | an outlook is made | `verdict`, `knew`, `findings` |
| `prediction` | each prediction, and each short and long view | fields below |
| `suggestion` | each suggestion | `symbol`, `share_now`, `share_suggested`, `action`, `cost`, `why`, `with_others`, `outlook` |
| `simulation` | Claude sets up or summarises one, if switched on | `inputs`, `likelihood`, `results` in percent, `summary`, `picked`, `why` |
| `talk` | a question is answered, if switched on | `about`, `question`, `answer` |
| `accepted` | a suggestion is added to a plan | `suggestion` |
| `outcome` | the person confirms how a prediction ended | `prediction`, `result` (yes, no, void), `evidence`, `url`, `review` |
| `instructions` | an instruction change is accepted or undone | `number`, `text`, `why`, `entries` |

A prediction line, wrapped here for reading:

```json
{"v":1,"id":"p-2027-01-02-03","kind":"prediction","made":"2027-01-02T09:14:00Z",
 "app":"0.20.0","model":"claude-opus-5-6","instructions":"0.20.0+0",
 "outlook":"o-2027-01-02","question":"Will the ECB deposit rate be above 2.75% on 18 March 2027?",
 "settles":"2027-03-18","rule":"The deposit rate on the ECB's key rates page that day is above 2.75%.",
 "start":60,"start_why":"…","years_of_record":26,
 "adjustments":[{"why":"Markets expect a rise","points":18,"findings":["f1"]},{"why":"little data","points":-0.2}],
 "chance":77.8,
 "read":[{"id":"f1","text":"…","url":"https://example.org/rates","read_on":"2027-01-02"}],
 "against":["…"],"change_mind":"…",
 "knew":{"horizon_years":10,"shares":{"WORLD":60,"BONDX":25,"":15}}}
```

- Percentages are written as people read them (`77.8`), with up to two decimals.
- With amounts switched on, `knew` also has `amounts` in the base currency, written by the app. Claude is still not sent them.
- Views longer than 12 months have `"scored": false`.
- A line that cannot be read is skipped, counted and reported. It is never removed.
- The example's numbers are invented.

# Quickstart: Checking That It Works

Use only the example portfolio. Never test with a real file in the repository.

## Automatic checks

```sh
cargo test
cargo clippy --all-targets
cd web && pnpm build && pnpm check && pnpm e2e
```

## By hand, on the website (`cd web && pnpm dev`, then `/app/`)

1. Open the example, then Positioning. The outlook button explains that it needs the desktop app.
2. Open "New simulation", set it up yourself, change a share and the commission. The range and cost table follow, and the costs add up.
3. Copy it, change the period, and compare the two. Save, reopen the file: both tabs and the same figures are there.

## By hand, in the desktop app with Claude Code

1. Save the example as `example.invest`. Ask for an outlook with 10 years. The list of what is sent appears first.
2. Each holding has a suggestion and the suggested shares add up to 100%. Open a page behind one of the dates.
3. No `example.invest.log` exists. Switch the log on, ask again, and open the file in a text editor.
4. Ask about one suggestion. Ask Claude for a scenario, then change a control it set.
5. Cancel an outlook halfway. The earlier one is still there.
6. Rename the log and reopen. The app says there is no earlier log.

## Privacy check

Put a stand-in `claude` first on the PATH that saves its arguments and input. Run every kind of request in [claude-requests.md](contracts/claude-requests.md) and compare each with its row there.

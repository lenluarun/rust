# Good first issue drafts

| Issue | Acceptance criteria |
| --- | --- |
| Add a go test profile | Match `go test`, retain failed test names and Go source locations, and pass both fixture checks. |
| Add kubectl apply support | Collapse consecutive unchanged resources, retain warnings and rejected resources, and cover a mixed deployment. |
| Add terraform plan support | Keep resource actions and plan totals, protect provider errors, and snapshot a no-change plan. |
| Add JSON report output | Support `report --json` with stable command, day and total fields. Parse its stdout in a CLI test. |
| Add a preview diff | Mark omitted lines in `test --diff`, preserve input order and test an empty input. |
| Add pnpm install support | Drop repetitive progress, keep peer dependency warnings and verify a lockfile failure fixture. |
| Add a PowerShell hook | Print reviewable functions with quoted argument forwarding, and validate an argument containing spaces on Windows. |
| Add a just profile | Preserve failing recipe names and locations, match the executable basename, and include two fixture snapshots. |
| Show saved percentage in reports | Handle zero input and negative savings, and verify the displayed rounding with tests. |
| Add a profile configuration example for Maven | Retain compiler locations and the test summary. Include an example configuration and a replayable fixture. |

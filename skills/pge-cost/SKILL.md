---
name: pge-cost
description: Estimate continuous device energy costs and fetch PG&E residential rates with pge-cost.
author: alexgorbatchev
metadata:
  created_on: 2026-10-14 15:57
  last_modified: 2026-12-16 05:38
  status: current
---

# pge-cost

`pge-cost --watts WATTS --plan PLAN`, or the same command as `pge-cost cost estimate`, estimates a device's continuous 24/7 energy cost from local data, without network requests.

```sh
AGENT=1 pge-cost --watts 1000 --plan E1 --tier 2 --year 2028
pge-cost rates fetch --db rates.json
pge-cost cost estimate --watts 150 --plan EV2 --db rates.json
```

## Calculation options

- `--watts`: float64, required; finite and greater than zero.
- `--plan`: string, required, case-insensitive. Plans are `E-1`, `E-TOU-C`, `E-TOU-D`, `EV2`, `E-ELEC`, `EV-B`; aliases: E1; ETOUC, TOUC, TOU-C; ETOUD, TOUD, TOU-D; EV2A, EV2-A, EV-2A; EELEC, ELEC; EVB.
- `--tier`: int32, default 2; E-1 accepts 1 or 2, other plans ignore it.
- `--year`: int32, default 2026, 1 through 9999. It selects calendar weights (TOU hours, holidays, leap days), not historical tariffs.
- `--db`: path, default `rates.json` in the working directory. A missing file selects the bundled rates dated 2026-06-03; an unreadable file or malformed JSON is an error.

With `AGENT=1` (`true`, `yes`), stdout is one JSON object: `plan_id`, `plan_name`, `watts`, `effective_rate` ($/kWh), `daily_energy_kwh`, `daily_cost`, `monthly_cost`, `annual_cost`, `annual_hours`, `year`, `database` (`embedded` or the file path), `embedded`, `last_updated`. Monthly cost is annual cost divided by 12; daily cost is 24 hours at the annual weighted rate. Human output shows tables.

TOU hours are counted in America/Los_Angeles, including daylight-saving gaps and repeated hours. Holidays (New Year's, Presidents, Memorial, Independence, Labor, Veterans, Thanksgiving, Christmas) move from Saturday to Friday and Sunday to Monday; the Friday rule is unconfirmed against PG&E's residential calendar. The estimate is the marginal energy rate only: fixed charges, credits, taxes, baseline allocations, CARE/FERA discounts, and actual tier transitions are excluded.

## Rate updates

`pge-cost fetch` and `pge-cost rates fetch` are the same command. It downloads PG&E's workbook, parses and validates all six plans, and atomically replaces the destination; a failed download, parse, validation, or cancellation leaves the existing file intact. It has a 90-second deadline, no retries, follows redirects, and uses system proxy settings.

- `--db`: path, default `rates.json`; parents are created. A symlink's target is replaced and the link kept; other non-regular files are refused. A replaced file keeps its permissions.
- `--url`: string, default `https://www.pge.com/assets/rates/tariffs/res-inclu-tou-current.xlsx`; absolute HTTP(S) without credentials. The workbook needs exactly one active `Res Inclu TOU_...-Present` and one `ElecVehicle&Tech_...-Present` worksheet.

`last_updated` is the local fetch date, not the tariff's effective date. Agent stdout is one JSON object with `source`, `output`, `last_updated`, and the full `plans` map.

## Exit codes

0 success; 1 missing argument, invalid value, or data, network, filesystem, calculation, or output failure; 2 unknown option, unexpected argument, or unparsable value; 130 cancelled. Errors print once on stderr. If writing stdout fails after a rates update, the saved file stays updated.

## Generated commands

`pge-cost cost` and `pge-cost rates` require a subcommand. `pge-cost help [COMMAND]...` prints root or command help; `--help`, `-h` is a bool, default false, on every command. `--version`, `-v` (bool, default false) prints the raw version. `pge-cost completion <shell>` prints a completion script. `pge-cost skill` prints the install command and skill URL; `pge-cost skill install <dir>` fetches the skill with Git, creates missing parents, rejects an existing `<dir>/pge-cost`, and prints `installed: <path>`.

## Contributing fixes

When you verify a bug in this tool or a mismatch between this skill and the tool, fix it in
<https://github.com/alexgorbatchev/pge-cost-cli> with a regression test that fails without the fix, and open a
pull request. Use a minimal sanitized reproduction; keep raw logs, transcripts, credentials, private
endpoints and caller data out of the pull request.

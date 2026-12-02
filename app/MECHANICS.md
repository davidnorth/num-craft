# Numi clone — mechanics sheet

This is the working sheet for the Rust/egui rebuild in `app/`. It records what
was read from the original program, what was measured with the reference
engine, and what is a design choice where the evidence left a gap.

## Where the evidence came from

- The app: `/Applications/Numi.app` (Numi 3.35).
- The calculator engine:
  `/Applications/Numi.app/Contents/Frameworks/NumiUI.framework/Versions/A/NumiUI`
  (arm64 slice, SHA-256 `1c6547…50032`). Opened with the craft-anything
  `core_target_open`; functions below were read with
  `native_function_pseudocode`.
- The app executable: `/Applications/Numi.app/Contents/MacOS/Numi`
  (arm64 slice, SHA-256 `3cab45…be9c3`). Its sample-document strings were used
  to confirm the `sum … - 4%` syntax.
- The exact names, formats and messages live in the engine's localized
  resources:
  `/Applications/Numi.app/Contents/Resources/NumiEngine_NumiEngine.bundle/Contents/Resources/en.lproj/*.strings`
  (`Operations`, `Percent`, `Dates`, `Length`, `Weight`, `Volume`, `Area`,
  `Time`, `Data`, `Temperature`, `Angle`, `Scales`, `Numbers`).
- Behaviour probes: the reference `numi-cli` in `checks/cli/` was run with the
  same expressions at `-p 4`. It returned `0.9449 ″` for `24mm in inches` and
  the percentage examples listed below.
- The attached screenshot (`attachments/picture-1.png`) for the window layout,
  colours and default sample document.

Deep mode note: this Ghidra build has no macOS decompiler, so the craft-anything
built-in lifter produced register-level pseudo-C. The addresses, strings and
call relationships are exact; arithmetic that the lifter could not name was
checked against the reference engine.

## Function map (arm64 NumiUI framework)

| Address | What it does |
| --- | --- |
| `0x47478` | `sub_47478` — “Units initialization”. Builds the unit manager and calls the category builders below, in this order: length, area, volume, data, temperature, angle, time, weight, percent, dates. |
| `0x47b78` | Length table. Builds `meter` (format `m`), `inch` (`″`), `mile` (`mi.`), `foot` (`ft`), `yard` (`yd`), `point` (`pt`), `cable`, `league`, `furlong`, `nautical_mile` (`n.m.`) and `chain`. The inch factor `0.0254` is built in this function. |
| `0x4b0a4` | Area table: `ping` (`píng`), `acre`, `hectare` (`ha`), `are` (`a`), plus squared length units formatted with `%@²`. |
| `0x4c374` | Volume table: `litre` (`L`), `cup`, `tablespoon` (`tbsp.`), `teaspoon` (`tsp.`), `quart` (`qt.`), `pint`, `gallon` (`gal.`), cubic inch (`c.i.`, `CI`, `cui`, `cu inch`), cubic centimetre (`cc`, `ccm`); cubic length units formatted `%@³`. |
| `0x4e5b8` | Data table: `bit` (`b`) and `byte` (`B`), with SI and IEC prefix tables. |
| `0x4fa8c` | Temperature table. Builds Celsius, Fahrenheit and Kelvin and wires the converter objects used by `sub_b2b44`, `sub_b2b68`, `sub_b3e30`, `sub_b3e54`. |
| `0x50600` | Angle table: `radian` (`rad`) and `degree` (`°`, also `arcdegree`). |
| `0x50d88` | Time table: `second` … `year`. |
| `0x5297c` | Weight table: `gram`, `tonne`, `stone`, `carat`, `pound`, `centner`, `ounce`. |
| `0x548d0` | Percent unit. Variants and format come from `Percent.strings`; output format is `%%`. |
| `0x54c8c` | Date unit (`date` string at `0xed790`). |
| `0x43b6c` | Date/function token registry. Registers `today`, `tomorrow`, `yesterday`, `local_time`, `current_time`, and also the `sum`, `avg` and `prev` tokens (keys `sum.variants`, `avg.variants`, `prev.variants`). |
| `0x447d8` | Percent operation registry. Reads `percent_of`, `percent_on`, `percent_off`, `as_a_percent_of/off/on` and `percent_*_what_is`; installs `PercentOfOperation`, `PercentOnOperation`, `PercentOffOperation`, `AsAPercentOf/Off/OnOperation`, `Percent*WhatOperation`, `PercentageAddition/Multiplication/SubtractionOperation`. |
| `0x46be4` | Scale registry: `thousand` = 10³, `million` = 10⁶, `billion` = 10⁹ (`Scales.strings`). |
| `0x865c4` | Assignment registry, reading `assignment.variants` (`equal`, `is`). |
| `0x96c40` | `NumiEngineNumberFormatter.stringFrom(decimal:in:maxFraction:minFraction:)`. The single place where a number becomes text; supports decimal, binary, octal, hex and scientific numeral systems. |
| `0x570ec` | `Calculator.calculateMultiline(text:context:cancellationCheckBlock:)`. |
| `0x57b24` | `Calculator.calculate(text:context:mixInGlobalContext:debug:)`. |
| `0x3c588` | UI-side grand-total formatting; references the string `grand_total_formatted` at `0xfea60`. |
| `0x5f8d0` / `0x5fa8c` / `0x5fbd4` | `Context.grandTotalFormatted` setter / getter / modify. The value is stored under the key `grand_total_formatted`. |

Other useful strings: `SumToken` at `0xefbcb` / class at `0xfab60`;
`DecimalUnitEvaluator` at `0xee960`; `ExplicitUnitConversionMatcher` at
`0xf04e0`; `FahnerneitToKelvinUnitConverter` at `0xf12f0`; the app's sample
document containing `sum in USD - 4%` at `0x1000bf080` in the main executable.

## Exact keyword variants (from en.lproj/Operations.strings)

| Rule | Values |
| --- | --- |
| Assignment | `equal`, `is` |
| Conversion | `in`, `into`, `as`, `to` |
| Plus | `with`, `plus`, `and` |
| Minus | `minus`, `without`, `subtract` |
| Multiply | `times`, `multiplied by`, `multiply`, `mul`, `mult` |
| Divide | `divide`, `divide by`, `divided by` |
| Sum | `sum`, `total` |
| Average | `average`, `avg` |
| Previous line | `prev` |
| Square root | `sqrt`, `square root` |
| Cubic root | `cbrt`, `cubic root`, `cube root`, `cubed root` |

## Percent forms (from en.lproj/Percent.strings and function `0x447d8`)

Percent unit variants: `%`, `percent`, `percents`, `pct`, `pct.`.

| Form | Formula | Reference-engine check |
| --- | --- | --- |
| `p% of x` | `x × p/100` | `20% of 30` = `6` |
| `p% from x` | `x × p/100` (`from` is a `percent_of` variant) | `20% from 30` = `6` |
| `x + p%` | `x × (1 + p/100)` | `200 + 10%` = `220` |
| `x - p%` | `x × (1 - p/100)` | `200 - 10%` = `180` |
| `p% on x` | `x × (1 + p/100)` | `5% on 30` = `31.5` |
| `p% off x` | `x × (1 - p/100)` | `6% off 40` = `37.6` |
| `a as a percent of b` | `a/b × 100 %` | `200 as a percent of 50` = `400 %` |
| `a as a percent off b` | `(1 - a/b) × 100 %` | `20 as a percent off 50` = `60 %` |
| `a as a percent decrease of b` | `(1 - a/b) × 100 %` | `20 as a percent decrease of 50` = `60 %` |
| `a as a percent on b` | `(a/b - 1) × 100 %` | `20 as a percent on 50` = `-60 %` |
| `a as a percent increase of b` | `(a/b - 1) × 100 %` | `20 as a percent increase of 50` = `-60 %` |
| `p% of what is x` | `x / (p/100)` | `20% of what is 30` = `150` |
| `p% off what is x` | `x / (1 - p/100)` | `20% off what is 30` = `37.5` |
| `p% on what is x` | `x / (1 + p/100)` | `20% on what is 30` = `25` |

The “what is” result keeps the unit of the right-hand value; the
`as a percent` results are percentages.

## Rules implemented

### Lines and variables

- The document is evaluated top to bottom.
- `name = expression` stores a value and shows the value on the right. The
  original's word forms `name equal expression` and `name is expression` also
  work (`0x865c4`, `Operations.strings`).
- Variable names may contain letters, digits and `_`, and must not start with
  a digit.
- Text before a colon is a label (`Price: $10`); the part after the colon is
  evaluated and the label is not part of the expression.
- `#` at the start of a line is a header (no result). `//` starts a comment.
  Text in double quotes is treated as a comment.
- A bare `x`/`×` between numbers or parentheses means multiply
  (`25x(6+4)`), as in the reference screenshots.

### Inline results, sums and the total

- Every evaluated line with a value shows that value at the right edge.
- `sum` (or `total`) adds the numeric results above it **until a blank line**
  (`SumToken`, `0xefbcb`; token registered by `0x43b6c`). Blank lines carry no
  result, so no sum appears on them.
- `average` / `avg` does the same and divides by the number of values.
- A sum line may carry trailing operations. The app's own sample document
  (`0x1000bf080` in the main executable) uses
  `sum in USD - 4%`, so the accumulated value is converted and then reduced
  by 4 %.
- `prev` is the previous successful result.
- The bottom strip is always visible and shows `Total: …`. The total is the
  sum of all numeric line results in the document. Sum/average lines are not
  counted a second time (design choice; see the open question below).
- When any value has a unit, the total is converted to the unit of the last
  unit-bearing value. The attached document therefore totals `355.1949 ″`.

### Formatting

- `0x96c40` is `NumiEngineNumberFormatter.stringFrom(decimal:in:maxFraction:minFraction:)`:
  the engine formats through `NSDecimalNumber` and takes both a maximum and a
  minimum fraction length. The app uses at most 4 decimal places and a minimum
  of 0, then trailing zeros disappear.
- This is the precision that makes the attached document show `0.9449` and
  `355.1949`.
- Integers are shown without a decimal point. Negative zero is shown as `0`.
- Unit results are `number + space + unit symbol`; percent results are
  `number + space + %` (`percent.format = "%%"`).
- Unit symbols come from the English catalogue, e.g. inch `″`, foot `ft`,
  mile `mi.`, litre `L`, tablespoon `tbsp.`, degree `°`.

### Unit arithmetic

Every unit is a linear map to a base unit:

```
base = value * factor + offset
value = (base - offset) / factor
```

Temperature uses a non-zero offset; every other implemented unit has
`offset = 0`.

- `a + b`: the unit of the right operand wins if it has one; otherwise the
  left operand's unit is kept. Both sides are converted through the base unit.
- `a - b`: same rule.
- `a * b` / `a / b`: a plain number keeps the other side's unit; a percent is
  treated as `p/100`.
- `in`, `into`, `to`, `as`: convert the left value to the named target unit.
  An unknown target (including a currency) leaves the value unchanged.
- Case-sensitive catalogue symbols are kept: `B` is byte while `b` is bit;
  `CD` is carat; `T.` is tablespoon while `t.` is teaspoon.

## Unit catalogue (exact English names)

These are the keys installed by the category builders above. Units not listed
are not standalone names in the original; the clone also accepts the common
`mm`, `cm`, `km` forms as a convenience (they are SI-prefixed metres).

| Dimension | Units and output formats |
| --- | --- |
| Length (`0x47b78`) | metre `m`; inch `″`; mile `mi.`; foot `ft`; yard `yd`; point `pt`; cable; league; furlong; nautical mile `n.m.`; chain |
| Area (`0x4b0a4`) | ping `píng`; acre; hectare `ha`; are `a`; any length squared, format `%@²` |
| Volume (`0x4c374`) | litre `L`; cup; tablespoon `tbsp.`; teaspoon `tsp.`; quart `qt.`; pint; gallon `gal.`; cubic inch; cubic centimetre `cc`; any length cubed, format `%@³` |
| Data (`0x4e5b8`) | bit `b`; byte `B`; SI prefixes (kB, MB, GB, TB…) and IEC prefixes (KiB, MiB, GiB…) |
| Temperature (`0x4fa8c`) | Celsius `°C` (`C`, `celsius`); Fahrenheit `°F` (`F`, `fahrenheit`, `fahrenheits`); Kelvin `K` |
| Angle (`0x50600`) | radian `rad`; degree `°` (`degree`, `degrees`, `arcdegree`) |
| Time (`0x50d88`) | second `s`; minute `min`; hour `h`; day `day`; week `w`; month `mon.`; year `yr` |
| Weight (`0x5297c`) | gram `g`; tonne `t`; stone `st`; carat `ct` (`CD`); pound `lb`; centner; ounce `oz` |
| Percent (`0x548d0`) | `%`, `percent`, `percents`, `pct`, `pct.` |
| Dates (`0x54c8c`, `0x43b6c`) | `date`; `today`; `tomorrow`; `yesterday`; `local`, `local timezone`, `local time zone`; `time`, `now` |

## Unit factors used

All factors below are the ordinary exact definitions. The ones marked
“engine” were also checked against the reference engine's displayed answer.

| Dimension | Unit | Factor to base | Check |
| --- | --- | --- | --- |
| Length | metre | 1 m | base |
| Length | millimetre | 0.001 m | `24mm in inches` |
| Length | centimetre | 0.01 m | `5 ft in cm` |
| Length | kilometre | 1000 m | `1 mile in km` |
| Length | inch | 0.0254 m | constant in `0x47b78`; `1 inch in mm` = 25.4 |
| Length | foot | 0.3048 m | `5 ft in cm` = 152.40 |
| Length | yard | 0.9144 m | definition |
| Length | mile | 1609.344 m | `1 mile in km` = 1.609344 |
| Length | nautical mile | 1852 m | definition |
| Mass | kilogram | 1 kg | base |
| Mass | gram | 0.001 kg | definition |
| Mass | pound | 0.45359237 kg | `1 lb in kg` = 0.453592 |
| Mass | ounce | 0.028349523125 kg | definition |
| Mass | stone | 6.35029318 kg | definition |
| Mass | tonne | 1000 kg | definition |
| Mass | carat | 0.0002 kg | definition |
| Volume | litre | 1 L | base |
| Volume | millilitre | 0.001 L | definition |
| Volume | US gallon | 3.785411784 L | `1 gallon in litres` = 3.785412 |
| Volume | US quart | 0.946352946 L | definition |
| Volume | US pint | 0.473176473 L | definition |
| Volume | US cup | 0.2365882365 L | definition |
| Volume | tablespoon | 0.01478676478125 L | definition |
| Volume | teaspoon | 0.00492892159375 L | definition |
| Volume | cubic inch | 0.016387064 L | `30 cubic inches` symbolic check |
| Time | second | 1 s | base |
| Time | minute | 60 s | `1 hour in minutes` |
| Time | hour | 3600 s | definition |
| Time | day | 86400 s | `1 week in days` |
| Time | week | 604800 s | definition |
| Time | month | 2628000 s (year/12) | wiki: month = 1/12 year |
| Time | year | 31536000 s (365 days) | wiki: year = 365 days |
| Data | byte | 1 B | base |
| Data | bit | 0.125 B | `1 byte in bits` = 8 |
| Data | kB / MB / GB / TB | 1000ⁿ B | wiki: multiples of 1000 |
| Data | KiB / MiB / GiB | 1024ⁿ B | wiki: kibibytes |
| Area | square metre | 1 m² | base |
| Area | acre | 4046.8564224 m² | `1 acre in m2` |
| Area | hectare | 10000 m² | `1 hectare in acres` |
| Area | square inch | 0.00064516 m² | definition |
| Area | square foot | 0.09290304 m² | definition |
| Angle | radian | 1 rad | base |
| Angle | degree | π/180 rad | `45 degrees in radians` |
| Temperature | Celsius | K = C + 273.15 | `100 C in F` = 212 |
| Temperature | Fahrenheit | K = (F + 459.67) × 5/9 | `32 F in C` = 0 |
| Temperature | Kelvin | K | definition |
| Speed | m/s | 1 m/s | base |
| Speed | km/h | 1/3.6 m/s | definition |
| Speed | mph | 0.44704 m/s | definition |
| Percent | % | p/100 in arithmetic | `20% of 30` = 6 |

## Scale words

`Scales.strings` and `0x46be4` register three multipliers:

| Word | Factor |
| --- | --- |
| `thousand`, `thousands`, `th.`, `th`, `k` | 10³ |
| `million`, `millions`, `M` | 10⁶ |
| `billion`, `billions`, `milliard`, `milliards` | 10⁹ |

## UI values measured from the reference picture

The window is drawn from scratch (no native titlebar) so the layout matches the
attached picture. The picture is a 2x capture: the window occupies 1177 × 1113
px, i.e. 588 × 556 points. Values below were read from pixel positions and
histograms of `reference/picture-1.png`.

| Value | Measurement | Status |
| --- | --- | --- |
| Window | 588 × 556 logical px (1177 × 1113 at 2x) | measured |
| Background | `#212226` | exact, most common window pixel |
| Text | `#e4e7e9` | exact, most common glyph pixel |
| Result green | `#9dd14e` | exact, most common result pixel |
| Variable blue | `#81c2ea` | exact, most common variable pixel |
| Muted title | `#5c5c60` | exact |
| Header amber | `#d19a66` | estimated from the Softpedia sample |
| Title strip | 34 px, centred “Numi”, traffic lights at the left, + and ☰ at the right | measured |
| Bottom strip | 39 px, gear, Activate pill, always-visible total, copy arrow | measured |
| Editor left padding | 40 px | measured |
| Result right padding | 37 px | measured |
| Editor font | monospace 14 px, 26 px line height | measured (glyph ink 281 px for 18 chars; rows 52 px apart at 2x) |
| Total font | 13.5 px proportional | measured (ink 207 px at 2x) |
| Traffic lights | `#ff5f57`, `#febc2e`, `#28c840` | standard macOS colours |
| Corner radius | 10 px | measured |
| Screenshot | 1176 × 1112 px, transparent rounded corners | window at 2x |

The default document is the one in the reference picture:

```
76.25+85+76+61+42
24mm in inches
x = 5

y = 2
x+y
```

One difference remains: in the reference picture the gap around the blank line
is three line heights, while a blank egui line is two. The reference document
may simply contain two empty lines; the clone keeps one, as typed.

## Packaging

`make-app.sh` builds the release binary and wraps it as `Numi Clone.app` with
its own icon, Info.plist and ad-hoc signature. `install.command` copies that
bundle to `/Applications`. The clone is deliberately named differently from
the original so installing it cannot overwrite `Numi.app`.

## Deliberately not in this version

- Currency conversion. The person asked to skip it for now. Currency symbols
  and ISO codes are stripped so `$10` still behaves as `10`, but no exchange
  rates are used.
- Live time-zone conversion and full date arithmetic. The date tokens were
  located (`0x54c8c`, `0x43b6c`, `Dates.strings`) but no date value type is
  implemented yet.
- The reference app's plugin JavaScript API.

## Known small differences

- `sqrt` in the reference engine prints with four fixed decimals (`sqrt 16` =
  `4.0000`), and that minimum survives into arithmetic (`2 + sqrt 16` =
  `6.0000`). The clone trims it to `4` and `6`. This is cosmetic; the value is
  identical.
- The reference data-unit conversion has inconsistencies in the CLI checks
  (`1 GB in MB` = `1`, `500 MB in GB` = error) and its year unit reports
  `1 year in days` = `2555 day`. The clone uses the ordinary definitions
  (1000 MB in a GB, 365 days in a year) rather than reproducing those bugs.
- The reference picture's blank-line gap is one line taller than the clone's
  (see above).

## Open question

- Does the original bottom Total include the result of a `sum` line (which
  would count the same values twice)? The storage key `grand_total_formatted`
  and its accessors (`0x5f8d0`, `0x5fa8c`, `0x5fbd4`) were located; a second
  look at the callers (`native_xrefs_list` on `0x5f8d0` finds no static
  references, and `0x570ec` / `0x5e728` only format and store the value through
  Swift's indirect dispatch) still does not expose the writer. It is marked
  unverified/estimated. The clone excludes sum/average lines to avoid double
  counting; that value is marked `estimated` in `mechanics.json`.

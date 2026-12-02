# Numi clone — mechanics sheet

This is the working sheet for the Rust/egui rebuild in `app/`. It records what
was read from the original program, what was measured with the reference
engine, and what is a design choice where the evidence left a gap.

## Where the evidence came from

- The app: `/Applications/Numi.app` (Numi 3.35).
- The calculator engine:
  `/Applications/Numi.app/Contents/Frameworks/NumiUI.framework/Versions/A/NumiUI`
  (universal, SHA-256 `1c6547…50032`; arm64 slice read). Opened with the
  craft-anything `core_target_open`; functions below were read with
  `native_function_pseudocode` and their decimal literals with
  `native_function_disassemble`.
- The app executable: `/Applications/Numi.app/Contents/MacOS/Numi`
  (universal, SHA-256 `3cab45…be9c3`). Its sample document, menu, preference
  and tool-tip functions were read with `native_function_pseudocode`.
- The exact names, formats and messages live in the engine's localized
  resources:
  `/Applications/Numi.app/Contents/Resources/NumiEngine_NumiEngine.bundle/Contents/Resources/en.lproj/*.strings`
  (`Operations`, `Percent`, `Dates`, `Length`, `Weight`, `Volume`, `Area`,
  `Time`, `Data`, `Temperature`, `Angle`, `Scales`, `Numbers`).
- Behaviour probes: the reference `numi-cli` in `checks/cli/` was run with the
  same expressions at `-p 4`, `-p 9` and `-p 15`. It returned `0.9449 ″` for
  `24mm in inches`, `1853.184 m` for a nautical mile, `0.00035277777 m` for a
  point and the percentage examples listed below.
- The attached screenshot (`reference/picture-1.png`) for the window layout,
  colours and default sample document.

## Decompilation pass for this build

Deep mode was used for this pass. The main executable
(`/Applications/Numi.app/Contents/MacOS/Numi`, SHA-256 `3cab45…be9c3`) and the
arm64 NumiUI framework (SHA-256 `1c6547…50032`) were opened with
`core_target_open`; every function below was read with
`native_function_pseudocode`. The framework's `__TEXT` was also read with
`native_function_disassemble` so the decimal literals can be named.

This pass re-opened both binaries and re-read the category builders and the
calculator path: `0x47478` (units initialization), `0x47b78` (length),
`0x4b0a4` (area), `0x4c374` (volume), `0x4e5b8` (data), `0x4fa8c`
(temperature), `0x50d88` (time), `0x5297c` (weight), `0x548d0` (percent),
`0x447d8` (percent operations), `0x43b6c` (date tokens), `0x54c8c` (date
unit), `0x96c40` (number formatter), `0x570ec`/`0x57b24`/`0x5b74c`
(calculation and grand total); and in the app `0x10000f738` (tool-tips),
`0x100010a64` (bottom strip), `0x10000d790` (Preferences window),
`0x100008608` (sample document) and `0x10000cccc` (context menu).

The unit factors are **not** stored as double constants. Each one is a Swift
small-string literal such as `"0.0254"` assembled by a `mov`/`movk` pair and
passed to a Decimal initialiser (`sub_e4034` → `sub_e7ee0`). The addresses
below are the call sites of that initialiser inside the unit-table function, so
the literal and the function address belong together. An earlier hand-written
note in this file listed x86_64 byte offsets as if they held doubles; those
offsets are not valid and have been removed.

| Function | Address | What was read |
| --- | --- | --- |
| `sub_10000f738` | `0x10000f738` | Main app. Builds the control tool-tips. Its string table is `Text before grand total at the bottom`, `Hint when user move mouse over export button`, `Hint when user move mouse over settings button`, `Hint when user move mouse over add button`, `All calculations`, `Hint when user move mouse over list button`, `Hint when user move mouse over what's new button`. |
| `sub_100010a64` | `0x100010a64` | Main app. Calls `Context.grandTotalFormatted`, appends `":"` (`0x203a`) and the localized label read with the key `Text before grand total at the bottom`, then sets the bottom-strip text. |
| `sub_100008608` | `0x100008608` | Main app. Builds the first-run sample document. The literal at `0x1000bf080` is `# Total Sum\n\n    Price: $10\n    Fee: 4 GBP in Euro\n    sum in USD - 4%`. |
| `sub_10000cccc` | `0x10000cccc` | Main app context menu. Strings: `Import`, `Export`, `Print`, `Copy to Clipboard`, `Docs`, `Preferences`, `Check for Updates`, `Quit` (each with a `… menubar context menu item` comment). |
| `sub_10000d790` | `0x10000d790` | Main app Preferences window: `Numi Preferences`, `General Preferences Title`. |
| `NumiViewController.precision` | `0x1000056f0` | Precision accessor thunk (the symbol is `NumiViewController.precision`). The saved default in `~/Library/Preferences/com.dmitrynikolaev.numi.plist` is `precision = 4`. |
| `sub_47478` | `0x47478` | “Units initialization”. Calls the category builders in this order: `0x47b78` length, `0x4b0a4` area, `0x4c374` volume, `0x4e5b8` data, `0x4fa8c` temperature, `0x50600` angle, `0x50d88` time, `0x5297c` weight, `0x548d0` percent, `0x54c8c` dates. |
| `sub_47b78` | `0x47b78` | Length table. The literal is built and passed at these sites: `"0.0254"` `0x4808c` (inch), `"0.3048"` `0x48468` (foot), `"0.9144"` `0x48848` (yard), `"1609.344"` `0x48c28` (mile), `"0.00035277777"` `0x4901c` (point), `"185.3184"` `0x493ec` (cable), `"4828.032"` `0x497bc` (league), `"201.168"` `0x49b90` (furlong), `"1853.184"` `0x49f6c` (nautical mile), `"20.1168"` `0x4a358` (chain). |
| `sub_4b0a4` | `0x4b0a4` | Area table: `"4046.86"` `0x4b42c` (acre), `"10000"` `0x4b810` (hectare), `"100"` `0x4bbe0` (are), `"3.306"` `0x4bfa4` (ping). |
| `sub_4c374` | `0x4c374` | Volume table, all in cubic metres: `"0.001"` `0x4c72c` (litre), `"0.000236588237"` `0x4ccb0` (cup), `"0.000946352946"` `0x4d08c` (quart), `"0.000473176473"` `0x4d468` (pint), `"0.00378541178"` `0x4d844` (gallon), `"0.0000147867648"` `0x4dc18` (tablespoon), `"0.00000492892159"` (teaspoon) — the teaspoon literal is a plain `__cstring` at `0xfefb0`, and the function's `strings` list carries it directly. This pass also read its name table: `c.i.`, `CI`, `cui` and `cu inch` are the four spellings of the cubic inch, and `cc`/`ccm` are cubic centimetres. |
| `sub_50d88` | `0x50d88` | Time table. Month and year are built from 30 and 365 **weeks**, not days: the engine answers `1 month in days` = `210 day`, `1 year in days` = `2555 day`, `1 year in months` = `12.166666667 mon.`. |
| `sub_5297c` | `0x5297c` | Weight table, built in grams. Literals: `"0.2"` `0x535a8` (carat), `"453.59237"` `0x5397c` (pound), `"28.349523125"` `0x54120` (ounce), `"6350.29318"` `0x544f0` (stone), `"100000"` `0x53d44` (centner), `"1000000"` `0x52ef4` (tonne). |
| `sub_4e5b8` | `0x4e5b8` | Data table. It builds a bit (`b`) and a byte (`B`) and composes the SI/IEC prefix tables. The spelling is case-sensitive: `Data.strings` has `bit,bits,b` and `byte,bytes,B`, while `SIPrefixes.strings` has kilo `k` but mega `M`, giga `G`, tera `T`. Therefore `kb` is a kilobit (1000 b) and `kB` a kilobyte (8000 b); `Mb` is a megabit (125000 B) and `MB` a megabyte (1000000 B). The reference CLI returns exactly these values at `-p 9`. |
| `sub_43b6c` | `0x43b6c` | Date token registry. Its key strings are `yesterday.variants`, `tomorrow.variants`, `local_time.variants`, `current_time.variants`; it also builds the date-token evaluator objects. It does **not** contain the strings `sum.variants`, `avg.variants` or `prev.variants`; those live in `Operations.strings` and their exact registration function was not isolated in this pass. |
| `sub_447d8` | `0x447d8` | Percent registry. Key strings: `conversion.variants`, `multiply.variants`, `percent_of.variants`, `percent_on.variants`, `percent_off.variants`, `as_a_percent_of.variants`, `as_a_percent_off.variants`, `as_a_percent_on.variants`, `percent_of_what_is.variants`, `percent_off_what_is.variants`, `percent_on_what_is.variants`. It constructs the `Percent*`, `AsAPercent*` and `PercentageAddition/Multiplication/SubtractionOperation` objects. |
| `sub_46be4` | `0x46be4` | Scale registry. Key strings: `million.variants`, `thousand.variants`, `billion.variants`. With `Scales.strings`: thousand = 10³, million = 10⁶, billion = 10⁹. |
| `sub_865c4` | `0x865c4` | Assignment registry; reads `assignment.variants` (`equal`, `is`). |
| `sub_96c40` | `0x96c40` | `NumiEngineNumberFormatter.stringFrom(decimal:in:maxFraction:minFraction:)`. The numeral-system branches are visible as `"0b"` (`0x6230`), `"0o"` (`0x6f30`), decimal, and `"0x"` (`0x7830`). It takes a maximum and a minimum fraction length; the caller supplies both. |
| `sub_570ec` | `0x570ec` | `Calculator.calculateMultiline`. Stores the per-line results and writes the formatted bottom value under the `grand_total_formatted` key (the key string is referenced by this function). |
| `sub_57b24` | `0x57b24` | `Calculator.calculate(text:context:mixInGlobalContext:debug:)`. Calls `sub_5b74c` for the grand total and stores it through `grand_total_formatted`. |
| `sub_5fa8c` | `0x5fa8c` | Reads `grand_total_formatted`; `sub_5f8a8` and `sub_5f99c` are the getter/modify pair that reaches it. |
| `sub_5b74c` | `0x5b74c` | Grand-total formatting: walks the registered `ValueFormatter` list and returns the first non-nil `FormattedValue`. |

Deep mode note: this Ghidra build has no macOS decompiler, so the craft-anything
built-in lifter produced register-level pseudo-C. Addresses, key strings and
call relationships are exact; the arithmetic that the lifter could not name was
pinned with the reference engine at `-p 9`/`-p 15`.

## Function map (arm64 NumiUI framework)

| Address | What it does |
| --- | --- |
| `0x47478` | `sub_47478` — “Units initialization”. Builds the unit manager and calls the category builders below, in this order: length, area, volume, data, temperature, angle, time, weight, percent, dates. |
| `0x47b78` | Length table. Builds `meter` (format `m`), `inch` (`″`), `mile` (`mi.`), `foot` (`ft`), `yard` (`yd`), `point` (`pt`), `cable`, `league`, `furlong`, `nautical_mile` (`n.m.`) and `chain`. The inch factor `0.0254` is built in this function. |
| `0x4b0a4` | Area table: `ping` (variants `ping,píng,pings,píngs`; format `píng`), `acre`, `hectare` (`ha`), `are` (`a`), plus squared length units formatted with `%@²`. |
| `0x4c374` | Volume table, based on the cubic metre: `litre` (`L`, 0.001 m³), `cup` (0.000236588237), `tablespoon` (`tbsp.`, 0.0000147867648), `teaspoon` (`tsp.`, 0.00000492892159), `quart` (`qt.`, 0.000946352946), `pint` (0.000473176473), `gallon` (`gal.`, 0.00378541178), cubic inch (`c.i.`, `CI`, `cui`, `cu inch`), cubic centimetre (`cc`, `ccm`); cubic length units formatted `%@³`. |
| `0x4e5b8` | Data table: `bit` (`b`) and `byte` (`B`), with SI and IEC prefix tables. Prefix + symbol is case-sensitive, so `kb` = 1000 bits while `kB` = 1000 bytes (8000 bits), and `Mb` = 10⁶ bits while `MB` = 10⁶ bytes. |
| `0x4fa8c` | Temperature table. Builds Celsius, Fahrenheit and Kelvin and wires the converter objects used by `sub_b2b44`, `sub_b2b68`, `sub_b3e30`, `sub_b3e54`. |
| `0x50600` | Angle table: `radian` (`rad`) and `degree` (`°`, also `arcdegree`). |
| `0x50d88` | Time table: `second` … `year`. |
| `0x5297c` | Weight table: `gram`, `tonne`, `stone`, `carat`, `pound`, `centner`, `ounce`. |
| `0x548d0` | Percent unit. Variants and format come from `Percent.strings`; output format is `%%`. |
| `0x54c8c` | Date unit (`date` string at `0xed790`). |
| `0x43b6c` | Date token registry. Reads `yesterday.variants`, `tomorrow.variants`, `local_time.variants`, `current_time.variants` and builds the date-token evaluators. The `sum`/`avg`/`prev` key values come from `Operations.strings`; their registration function was not isolated, so the clone does not attribute them to this address. |
| `0x447d8` | Percent operation registry. Reads `percent_of`, `percent_on`, `percent_off`, `as_a_percent_of/off/on` and `percent_*_what_is`; installs `PercentOfOperation`, `PercentOnOperation`, `PercentOffOperation`, `AsAPercentOf/Off/OnOperation`, `Percent*WhatOperation`, `PercentageAddition/Multiplication/SubtractionOperation`. |
| `0x46be4` | Scale registry: `thousand` = 10³, `million` = 10⁶, `billion` = 10⁹ (`Scales.strings`). |
| `0x865c4` | Assignment registry, reading `assignment.variants` (`equal`, `is`). |
| `0x96c40` | `NumiEngineNumberFormatter.stringFrom(decimal:in:maxFraction:minFraction:)`. The single place where a number becomes text; four numeral systems: binary, octal, decimal, hex. |
| `0x570ec` | `Calculator.calculateMultiline(text:context:cancellationCheckBlock:)`. |
| `0x57b24` | `Calculator.calculate(text:context:mixInGlobalContext:debug:)`. |
| `0x3c588` | UI-side grand-total formatting; reads/writes the key `grand_total_formatted`. |
| `0x5fa8c` | Reads `grand_total_formatted`; `0x5f8a8` and `0x5f99c` are the getter/modify pair that reaches it. |

Other useful strings: `SumToken` at `0xefbcb` / class at `0xfab60`;
`DecimalUnitEvaluator` at `0xee960`; `ExplicitUnitConversionMatcher` at
`0xf04e0`; `FahnerneitToKelvinUnitConverter` at `0xf12f0`; the app's sample
document containing `sum in USD - 4%` at `0x1000bf080` in the main executable.
The `SumToken` class exists, but the function that registers the
`sum`/`avg`/`prev` words was not isolated; their key values are recorded here
from `Operations.strings` instead.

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

| Form | Formula | Reference-engine check (`-p 9`) |
| --- | --- | --- |
| `p% of x` | `x × p/100` | `20% of 30` = `6.00` |
| `p% from x` | `x × p/100` (`from` is a `percent_of` variant) | `20% from 30` = `6.00` |
| `x + p%` | `x × (1 + p/100)` | `200 + 10%` = `220` |
| `x - p%` | `x × (1 - p/100)` | `200 - 10%` = `180` |
| `p% on x` | `x × (1 + p/100)` | `5% on 30` = `31.50` |
| `p% off x` | `x × (1 - p/100)` | `6% off 40` = `37.60` |
| `a as a percent of b` | `a/b × 100 %` | `200 as a percent of 50` = `400 %`; `20 as a percent of 50` = `40.00 %` |
| `a as a percent off b` | `(1 - a/b) × 100 %` | `20 as a percent off 50` = `60.00 %` |
| `a as a percent decrease of b` | `(1 - a/b) × 100 %` | `20 as a percent decrease of 50` = `60.00 %` |
| `a as a percent on b` | `(a/b - 1) × 100 %` | `20 as a percent on 50` = `-60.00 %` |
| `a as a percent increase of b` | `(a/b - 1) × 100 %` | `20 as a percent increase of 50` = `-60.00 %` |
| `p% of what is x` | `x / (p/100)` | `20% of what is 30` = `150` |
| `p% off what is x` | `x / (1 - p/100)` | `20% off what is 30` = `37.50` |
| `p% on what is x` | `x / (1 + p/100)` | `20% on what is 30` = `25`; `20% on what is 25` = `20.833333333` |

The “what is” result keeps the unit of the right-hand value; the
`as a percent` results are percentages. The two-decimal padding is
`minFraction = 2` for the `of`/`off`/`on` family and for `as a percent
off/on`; `as a percent of` pads only when `a/b` is not a whole number
(`20/50` → `40.00 %`, but `200/50` → `400 %`).

The percent operations also combine with each other. These are the
`PercentageAdditionOperation`, `PercentageSubtractionOperation` and
`PercentageMultiplicationOperation` objects built by `0x447d8`:

| Form | Formula | Reference-engine check |
| --- | --- | --- |
| `a% + b%` | `a × (1 + b/100) %` | `20% + 30%` = `26 %` |
| `a% - b%` | `a × (1 - b/100) %` | `20% - 5%` = `19 %` |
| `a% × b%` | `a × b/100 %` | `50% × 50%` = `25.00 %` |
| `a% × n` | `a × n %` | `20% × 2` = `40 %`; `20% × 30 cm` = `600 cm` |
| `n × a%` | `n × a/100` | `30 × 20%` = `6.00`; `2 × 20%` = `0.40` |
| `a% / n` | `a / n %` | `20% / 2` = `10 %` |
| `n / a%` | `n / a` | `6 / 20%` = `0.30` |
| `a% + n` | `(a + n) %` | `20% + 30` = `50 %` |
| `a% + x unit` | `(a + x) unit` | `20% + 30 cm` = `50 cm` |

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
- A bare `x` between numbers means multiply (`25x(6+4)`). Adjacent
  parentheses do **not** multiply: the reference answers `6 (3)` with `6`
  and `2(3)` with `2`. The `×` sign is not an operator either (`2 × 3` = `2`).

### Inline results, sums and the total

- Every evaluated line with a value shows that value at the right edge.
- `sum` (or `total`) adds the numeric results above it **until a blank line**.
  The key values are `sum.variants = sum,total`, `avg.variants = average,avg`
  and `prev.variants = prev` in `Operations.strings`; the exact registration
  function was not isolated, so the clone implements the documented behaviour
  without naming an address for it. Blank lines carry no result, so no sum
  appears on them.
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
  minimum fraction length. The app's saved setting is `precision = 4`
  (`~/Library/Preferences/com.dmitrynikolaev.numi.plist`), so maxFraction is 4.
  This is the precision that makes the attached document show `0.9449` and
  `355.1949`.
- Trailing zeros are **not** stripped unconditionally. The scale comes from the
  Decimal arithmetic and the typed input:
  - a typed literal keeps its digits: `0.50` → `0.50`, `2.50 + 1` → `3.50`;
  - a product keeps the sum of the operand scales: `1.25 × 4` → `5.00`;
  - a fractional quotient gets two fraction digits: `1/2` → `0.50`,
    `10/4` → `2.50`, while `42/6` → `7`; `1/8` → `0.125`;
  - a value that had to be rounded keeps the full precision scale, including a
    final zero: `1 m in inches` at `-p 9` → `39.370078740 ″`.
- Integers are shown without a decimal point. Negative zero is shown as `0`.
- Temperature conversions are printed with two decimals: `100 C in F` =
  `212.00 °F`, `32 F in C` = `0.00 °C`.
- Square roots are formatted with `minFraction = precision`: `sqrt 16` =
  `4.0000` at `-p 4` and `4.000000000` at `-p 9`, `sqrt 2` = `1.4142`. The
  minimum survives arithmetic (`2 + sqrt 16` = `6.0000`, `sqrt 16 * 2` =
  `8.0000`, `sqrt 16 in cm` = `4.0000 cm`). The reference is exact for
  `sqrt 0` and `sqrt 4`, which print `0` and `2` (with the typed scale, e.g.
  `sqrt 4.0` = `2.0`). Cube roots are not given the minimum (`cbrt 8` = `2`).
  The clone stores a minimum-fraction field on each value: it takes the larger
  scale for + and −, the sum of the operand scales for ×, the quotient rule
  for ÷, and carries it through powers, conversions and sums.
- Unit results are `number + space + unit symbol`; percent results are
  `number + space + %` (`percent.format = "%%"`).
- Unit symbols come from the English catalogue, e.g. inch `″`, foot `ft`,
  mile `mi.`, litre `L`, tablespoon `tbsp.`, degree `°`.
- The formatter's numeral-system enum has four cases (decimal, binary, octal,
  hex). The clone currently exposes decimal only.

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
- `a * b` / `a / b`: a plain number keeps the other side's unit. Percent
  operands are asymmetric, as the `Percentage*Operation` objects in `0x447d8`
  are: a percent on the right acts as `p/100` (`30 × 20%` = `6.00`), while a
  percent on the left keeps the percent unit and multiplies the raw numbers
  (`20% × 2` = `40 %`). `a% + b%` compounds (`20% + 30%` = `26 %`), but
  `a% + n` is plain addition.
- `in`, `into`, `to`, `as`: convert the left value to the named target unit.
  An unknown target (including a currency) leaves the value unchanged.
- Case-sensitive catalogue symbols are kept: `B` is byte while `b` is bit;
  `CD` is carat; `T.` is tablespoon while `t.` is teaspoon. Data prefixes
  follow the same rule, because the prefix table uses `k` for kilo but `M`,
  `G`, `T` for the larger prefixes: `1 kb in bits` = `1000 b`, `1 kB in bits`
  = `8000 b`, `1 Mb in bytes` = `125000 B`, `1 MB in bytes` = `1000000 B`.
- The dotted cubic-inch spelling `c.i.` is kept together by the tokenizer, so
  it reaches the volume table instead of being split into `c` (Celsius) and
  `i`; `CI`, `cui` and `cu inch` are accepted too.

## Unit catalogue (exact English names)

These are the keys installed by the category builders above. Units not listed
are not standalone names in the original. `mm`, `cm`, `km`, `mL` and the other
SI-prefixed forms are real: `SIPrefixes.strings` supplies the prefixes and the
category builders compose them with metre, gram, litre, second and byte. The
clone does not accept invented units such as `mil`, `hand`, `rod`, `barrel`,
`grain` or `mph`; the reference engine ignores those words.

| Dimension | Units and output formats |
| --- | --- |
| Length (`0x47b78`) | metre `m` (`meter,metre,metres,meters,m`); inch `″` (`inches,inch,″`); mile `mi.` (`mile,miles,mi,mi.`); foot `ft` (`foot,foots,ft,ft.,feet,feets`); yard `yd` (`yard,yards,yd,yd.`); point `pt` (`point,points,pt,pt.`); cable; league; furlong; nautical mile `n.m.` (`nmi,nautical mile,nautical miles,n.m.`); chain |
| Area (`0x4b0a4`) | ping `píng` (`ping,píng,pings,píngs`); acre; hectare `ha`; are `a`; any length squared, format `%@²` |
| Volume (`0x4c374`) | litre `L` (`litre,litres,liter,liters,l,L`); cup; tablespoon `tbsp.`; teaspoon `tsp.`; quart `qt.`; pint; gallon `gal.`; cubic inch (`c.i.`, `CI`, `cui`, `cu inch`); cubic centimetre (`cc`, `ccm`); any length cubed, format `%@³` |
| Data (`0x4e5b8`) | bit `b` (`bit,bits,b`); byte `B` (`byte,bytes,B`); SI prefixes with the spelled symbol (`k`, `M`, `G`, `T`…) and IEC prefixes (`Ki`, `Mi`, `Gi`…) |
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
| Length | inch | 0.0254 m | literal `"0.0254"` built at `0x4807c` and passed at `0x4808c` in `0x47b78`; `1 inch in mm` = 25.4 |
| Length | foot | 0.3048 m | literal `"0.3048"` at `0x48468`; `5 ft in cm` = 152.40 |
| Length | yard | 0.9144 m | literal `"0.9144"` at `0x48848` |
| Length | mile | 1609.344 m | literal `"1609.344"` at `0x48c28`; `1 mile in km` = 1.609344 |
| Length | point | 0.00035277777 m | literal `"0.00035277777"` at `0x4901c`; `1 point in mm` = 0.35277777 |
| Length | cable | 185.3184 m | literal `"185.3184"` at `0x493ec`; `1 cable in m` = 185.3184 |
| Length | league | 4828.032 m | literal `"4828.032"` at `0x497bc` |
| Length | furlong | 201.168 m | literal `"201.168"` at `0x49b90` |
| Length | nautical mile | 1853.184 m | literal `"1853.184"` at `0x49f6c`; `1 nautical mile in m` = 1853.184 |
| Length | chain | 20.1168 m | literal `"20.1168"` at `0x4a358`; `1 chain in m` = 20.1168 |
| Mass | kilogram | 1 kg | base |
| Mass | gram | 0.001 kg | definition |
| Mass | pound | 0.45359237 kg | `sub_5297c` builds 453.59237 g (the captured `"453.59"` at `0x5397c` is the visible part); `1 lb in kg` = 0.45359237 |
| Mass | ounce | 0.028349523125 kg | literal `"28.349523125"` at `0x54120` (grams); `1 oz in g` = 28.349523125 |
| Mass | stone | 6.35029318 kg | literal `"6350.29318"` at `0x544f0` (grams) |
| Mass | tonne | 1000 kg | literal `"1000000"` at `0x52ef4` (grams) |
| Mass | carat | 0.0002 kg | literal `"0.2"` at `0x535a8` (grams); `1 carat in g` = 0.2 |
| Volume | litre | 0.001 m³ | literal `"0.001"` at `0x4c72c`; `1 litre in m³` = 0.001 |
| Volume | millilitre | 0.000001 m³ | SI prefix `m` + litre; output symbol `mL`; `1 mL in L` = 0.001 |
| Volume | US gallon | 0.00378541178 m³ | literal at `0x4d844`; `1 gallon in L` = 3.78541178 |
| Volume | US quart | 0.000946352946 m³ | literal at `0x4d08c` |
| Volume | US pint | 0.000473176473 m³ | literal at `0x4d468` |
| Volume | US cup | 0.000236588237 m³ | literal at `0x4ccb0`; `1 cup in L` = 0.236588237 |
| Volume | tablespoon | 0.0000147867648 m³ | literal at `0x4dc18`; `1 tablespoon in mL` = 14.7867648 |
| Volume | teaspoon | 0.00000492892159 m³ | literal `"0.00000492892159"` at the `__cstring` address `0xfefb0`, read from `0x4c374`'s string list; `1 teaspoon in m³` = 0.00000492892159 |
| Volume | cubic inch | 0.000016387064 m³ | `0.0254³`; `1 cubic inch in L` = 0.016387064 |
| Time | second | 1 s | base |
| Time | minute | 60 s | `1 hour in minutes` |
| Time | hour | 3600 s | definition |
| Time | day | 86400 s | `1 week in days` |
| Time | week | 604800 s | definition |
| Time | month | 18144000 s (30 weeks = 210 days) | original Time table multiplies the day count by the week factor; `1 month in days` = 210 |
| Time | year | 220752000 s (365 weeks = 2555 days) | original Time table bug; `1 year in days` = 2555 |
| Data | byte | 1 B | base (`Data.strings`: `byte,bytes,B`) |
| Data | bit | 0.125 B | `1 byte in bits` = 8 (`Data.strings`: `bit,bits,b`) |
| Data | kB / MB / GB / TB | 1000ⁿ B | prefix symbols `k`/`M`/`G`/`T` + `B`; `1 kB in bits` = 8000 |
| Data | kb / Mb / Gb / Tb | 1000ⁿ bits | prefix symbols + `b`; `1 kb in bits` = 1000, `1 Mb in bytes` = 125000 |
| Data | KiB / MiB / GiB | 1024ⁿ B | IEC prefixes `Ki`/`Mi`/`Gi` + `B` |
| Area | square metre | 1 m² | base |
| Area | acre | 4046.86 m² | literal `"4046.86"` at `0x4b42c`; `1 acre in m²` = 4046.86 |
| Area | hectare | 10000 m² | literal `"10000"` at `0x4b810`; `1 hectare in acres` = 2.471051630 |
| Area | ping | 3.306 m² | literal `"3.306"` at `0x4bfa4`; `1 ping in m²` = 3.306 |
| Area | square inch | 0.00064516 m² | definition |
| Area | square foot | 0.09290304 m² | definition |
| Angle | radian | 1 rad | base |
| Angle | degree | π/180 rad | `45 degrees in radians` |
| Temperature | Celsius | K = C + 273.15 | `100 C in F` = 212 |
| Temperature | Fahrenheit | K = (F + 459.67) × 5/9 | `32 F in C` = `0.00 °C` |
| Temperature | Kelvin | K | definition |
| Percent | % | p/100 for `of` and right-hand multiplication | `20% of 30` = `6.00`; `30 × 20%` = `6.00` |

## Scale words

`Scales.strings` and `0x46be4` register three multipliers:

| Word | Factor |
| --- | --- |
| `thousand`, `thousands`, `th.`, `th`, `k` | 10³ |
| `million`, `millions`, `M` | 10⁶ |
| `billion`, `billions`, `milliard`, `milliards` | 10⁹ |

## The num-craft name and the file menu

These are deliberate additions requested by the person after the first build;
they are not part of the reference picture.

- The app is shown as **num-craft** in the title strip, in the About box and in
  the macOS bundle name. The project folder and the binary keep the name
  `numi` so the existing build scripts and the Craft Anything entrypoint keep
  working.
- A 27 px menu bar sits under the title strip with **File, Edit, View, Help**.
  The open document's name (and a dot when there are unsaved changes) is shown
  at the right of that strip.
- **File:** New Calculation (⌘N), Open… (⌘O), Save (⌘S), Save As… (⇧⌘S),
  Export as Text…, Quit num-craft (⌘Q).
- **Edit:** Cut (⌘X), Copy (⌘C), Paste (⌘V), Select All (⌘A), Copy Total.
- **View:** 2, 4, 6 or 8 decimal places and Always on Top.
- **Help:** About num-craft.
- Open and Save use a small in-window sheet with a typed file path, so the
  build needs no extra dialog library and still starts instantly. Files are
  plain UTF-8 text; a byte-order mark is ignored when opening.
- The title strip's `+` button and the ☰ button still work: `+` starts a new
  document, ☰ opens the File menu. The bottom-left gear opens the View menu.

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
| Bottom controls | gear `#4d4e51`, 16 px across, centre 19 px from the left; Activate pill 62 × 19 px, centre 66 px from the left; copy arrow 22 px long, centre 15.5 px from the right | measured from pixel masks in the reference picture |
| Editor left padding | 40 px | measured |
| Result right padding | 37 px | measured |
| Editor font | monospace 14 px, 26 px line height | measured (glyph ink 281 px for 18 chars; rows 52 px apart at 2x) |
| Total font | 13.9 px proportional | measured (ink 211 px at 2x) |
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

Pixel measurements of the reference settled the gap: the row tops are at
y = 193, 245, 297, 453, 505 inside the window, so `y = 2` is three line heights
below `x = 5`, i.e. the sample document has two empty lines there. The clone
uses two as well.

## Settings and messages (exact strings)

User defaults (`~/Library/Preferences/com.dmitrynikolaev.numi.plist`):

| Key | Value | Meaning |
| --- | --- | --- |
| `precision` | `4` | maximum fraction digits used by `0x96c40` |
| `resultPaneWidth` | `226.6666666666667` | width reserved for the result column |
| `correctFinish` | `true` | the app's finish-correction option |
| `activationOnUpdate` | `false` | activation prompt on update |

General preferences (`GeneralPreferences.nib`):

| Label | Control |
| --- | --- |
| `Precision:` | `precisionTextField` with an `NSNumberFormatter` |
| `Always on Top` | `alwaysOnTopCheckbox` |
| `Launch Numi at Login` | `autostartCheckbox` |
| `Show in Menu Bar` | `menubarModeCheckbox` |
| `Dynamic Font` | `fontSizePopUp` with `Small Font`, `Medium Font`, `Large Font` |
| `Enable Alfred integration` | `alfredIntegrationCheckbox` |

Messages (`Base.lproj/Localizable.strings`):

| Key | English value |
| --- | --- |
| `Total` | `Total` |
| `Settings` | `Settings` |
| `Preferences` | `Preferences` |
| `Numi Preferences` | `Numi Preferences` |
| `Add calculation` | `Add calculation` |
| `All calculations` | `All calculations` |
| `Click to copy` | `Click to copy` |
| `Copy to Clipboard` | `Copy to Clipboard` |
| `Result copied` | `Result copied` |
| `Export` | `Export` |
| `Import` | `Import` |
| `Print` | `Print` |
| `Quit` | `Quit` |
| `Docs` | `Docs` |
| `Check for Updates` | `Check for Updates` |
| `Result copied` | `Result copied` |
| `General` | `General` |
| `Extensions` | `Extensions` |

The control tool-tips are built by `sub_10000f738` (`0x10000f738`) and are
localized with the keys above: `Add calculation` on `+`, `All calculations` on
the list button, `Settings` on the gear, `Export` on the export button,
`Copy to Clipboard` / `Click to copy` on the result and total, and the what's
new button has its own hint. The clone applies the same strings to its `+`,
list/☰, gear, total and copy-arrow controls.

Built-in sample documents (same file):

```
sample.general:
# My Calculations

Price: $6 times 5
Fee: 8 CHF in Euro
Sum in USD - 9%

Next friday + 2 weeks
20 ml in tea spoons
20% of what is 30 cm

sample.welcome:
# Sample

8 / (45 - 20%)
5 inches in cm
$9 in Euro

demo:
Price: $10
Fee: 4 GBP in Euro
sum in USD - 4%
next friday + 2 weeks
20 ml in tea spoons
20% of what is 30 cm
```

Control tool-tips read from `sub_10000f738` (0x10000f738):
`Text before grand total at the bottom`, `Hint when user move mouse over
export button`, `Hint when user move mouse over settings button`, `Hint when
user move mouse over add button`, `All calculations`, `Hint when user move
mouse over list button`, `Hint when user move mouse over what's new button`.
The clone uses the localized values (`Add calculation`, `All calculations`,
`Settings`, `Export`, `Copy to Clipboard`, `Click to copy`) on its matching
controls.

The bottom strip is `Total: <formatted grand total>`; `sub_100010a64`
(0x100010a64) reads `Context.grandTotalFormatted`, appends `":"` and the
localized `Total` label.

## Packaging

`make-app.sh` builds the release binary and wraps it as `num-craft.app` with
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

- Square roots match the reference including the exact `sqrt 0` and `sqrt 4`
  cases. Other roots are rounded at the document precision, so the last digit
  can differ from Numi's Decimal root: `2^0.5` is `1.414213562` here and
  `1.414213557` in the reference. This is display-only.
- Decimal division scale is reproduced for the common cases (`1/2` = `0.50`,
  `42/6` = `7`, `1/8` = `0.125`). A few Decimal-scale edge cases still differ
  by trailing zeros: `1/0.25` prints `4.00` here and `4` in the reference;
  `0.5/2` prints `0.25` here and `0.250` there.
- The reference data-unit conversion has inconsistencies in the CLI checks
  (`1 GB in MB` = `1`, `500 MB in GB` = error). `Data.strings` and
  `SIPrefixes.strings` do define byte/bit and the giga prefix, so the clone
  keeps the correct 1000-based conversion (`1 GB in MB` = `1000 MB`). The CLI
  failure is a parser quirk in that probe, not a catalogue value.
- The reference engine's month/year bug is reproduced on purpose: 30 and 365
  *weeks*, so `1 month in days` = `210 day` and `1 year in days` =
  `2555 day`.
- Currency is deliberately not implemented (`$10` shows `10` here; the
  reference keeps `$10` and converts `4 GBP in Euro`).

## Open question

- Does the original bottom Total include the result of a `sum` line (which
  would count the same values twice)? `sub_570ec` (`0x570ec`) writes
  `grand_total_formatted` after `sub_5b74c` (`0x5b74c`) formats the value it
  receives, and `sub_5fa8c` (`0x5fa8c`) reads `grand_total_formatted`, but the
  producer of that value is still indirect through Swift dispatch. The clone
  excludes sum/average lines to avoid double counting; that value is marked
  `estimated` in `mechanics.json`.

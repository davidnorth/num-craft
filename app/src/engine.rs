//! A small, self-contained calculator engine in the spirit of Numi.
//!
//! The rules implemented here were read from the NumiUI functions recorded in
//! `MECHANICS.md` (unit tables, percent registry, number formatter) and checked
//! against the reference Numi engine (the `numi-cli` probe shipped with the
//! capture).  All of the arithmetic and unit handling is original code.

use std::collections::HashMap;

/// Marker for values that should be shown with the document's full precision
/// (square roots, where the reference formatter is called with minFraction =
/// precision).  `Value::display` turns it into the current precision.
const FULL_PRECISION: usize = 100;

// ---------------------------------------------------------------------------
// Values and units
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Length,
    Area,
    Volume,
    Mass,
    Time,
    Data,
    Angle,
    Temperature,
    Percent,
}

#[derive(Clone, Debug)]
pub struct Unit {
    pub dim: Dimension,
    /// base = value * factor + offset
    pub factor: f64,
    pub offset: f64,
    pub symbol: String,
    /// plural for the words used in ordinary prose
    pub name: String,
}

impl Unit {
    fn new(dim: Dimension, factor: f64, symbol: &str, name: &str) -> Self {
        Self {
            dim,
            factor,
            offset: 0.0,
            symbol: symbol.to_string(),
            name: name.to_string(),
        }
    }

    fn offset(dim: Dimension, factor: f64, offset: f64, symbol: &str) -> Self {
        Self {
            dim,
            factor,
            offset,
            symbol: symbol.to_string(),
            name: symbol.to_string(),
        }
    }

    fn to_base(&self, value: f64) -> f64 {
        value * self.factor + self.offset
    }

    fn from_base(&self, base: f64) -> f64 {
        (base - self.offset) / self.factor
    }
}

#[derive(Clone, Debug)]
pub struct Value {
    pub num: f64,
    pub unit: Option<Unit>,
    /// Minimum number of fraction digits to show.  The engine's square root
    /// keeps four decimals (see `NumiEngineNumberFormatter` caller at
    /// NumiUI 0x96c40); the minimum travels with the value through arithmetic.
    pub min_fraction: usize,
}

impl Value {
    pub fn plain(num: f64) -> Self {
        Self {
            num,
            unit: None,
            min_fraction: 0,
        }
    }

    /// A number as it was typed: `2.50` keeps two fraction digits.
    pub fn plain_scale(num: f64, min_fraction: usize) -> Self {
        Self {
            num,
            unit: None,
            min_fraction,
        }
    }

    pub fn with_unit(num: f64, unit: Unit) -> Self {
        Self {
            num,
            unit: Some(unit),
            min_fraction: 0,
        }
    }

    /// Keep the larger of the two minimum-fraction settings.
    fn inherit(&self, other: &Value) -> usize {
        self.min_fraction.max(other.min_fraction)
    }

    /// A product keeps the sum of the operands' decimal scales: `1.25 * 4`
    /// prints `5.00`, as Numi's Decimal arithmetic does.
    fn product_scale(&self, other: &Value) -> usize {
        if self.min_fraction >= FULL_PRECISION || other.min_fraction >= FULL_PRECISION {
            FULL_PRECISION
        } else {
            self.min_fraction + other.min_fraction
        }
    }

    /// Division of whole numbers keeps two fraction digits when the answer is
    /// fractional (`1/2` = `0.50`, `10/4` = `2.50`), but an exact whole
    /// answer stays whole (`42/6` = `7`).  A fractional operand carries its
    /// own scale instead.
    fn quotient_scale(&self, other: &Value, result: f64) -> usize {
        if self.min_fraction >= FULL_PRECISION || other.min_fraction >= FULL_PRECISION {
            FULL_PRECISION
        } else if result.fract() == 0.0 {
            self.min_fraction.max(other.min_fraction)
        } else if self.min_fraction == 0 && other.min_fraction == 0 {
            2
        } else {
            self.min_fraction.max(other.min_fraction)
        }
    }

    pub fn is_percent(&self) -> bool {
        self.unit
            .as_ref()
            .map(|u| u.dim == Dimension::Percent)
            .unwrap_or(false)
    }

    pub fn display(&self, precision: usize) -> String {
        let min = if self.min_fraction >= FULL_PRECISION {
            precision
        } else {
            self.min_fraction
        };
        let number = format_number_min(self.num, precision, min);
        match &self.unit {
            Some(unit) if unit.dim == Dimension::Percent => format!("{number} %"),
            Some(unit) => format!("{number} {}", unit.symbol),
            None => number,
        }
    }
}

// ---------------------------------------------------------------------------
// Parsing helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Token {
    /// The number and the number of digits typed after the decimal point.
    /// Numi's Decimal arithmetic keeps that scale (`0.50` stays `0.50`).
    Num(f64, usize),
    Ident(String),
    Sym(char),
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '°' || c == '″' || c == '\'' || c == '’' || c == 'µ'
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // A small amount of tolerance for thousands separators: 1,000
        if c.is_ascii_digit() || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit())
        {
            let start = i;
            let mut seen_dot = false;
            while i < chars.len() {
                let d = chars[i];
                if d.is_ascii_digit() {
                    i += 1;
                } else if d == '.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else if d == ','
                    && i + 3 <= chars.len()
                    && chars[i + 1..i + 3].iter().all(|x| x.is_ascii_digit())
                {
                    // thousands separator only when followed by exactly three digits
                    i += 1;
                } else {
                    break;
                }
            }
            let text: String = chars[start..i].iter().filter(|c| **c != ',').collect();
            if let Ok(n) = text.parse::<f64>() {
                let scale = text
                    .split_once('.')
                    .map(|(_, frac)| frac.len())
                    .unwrap_or(0);
                out.push(Token::Num(n, scale));
            }
            continue;
        }
        // Volume.strings spells the cubic inch `c.i.`; the dots are part of
        // the unit name, so keep them together instead of splitting the word.
        if i + 3 < chars.len()
            && chars[i].eq_ignore_ascii_case(&'c')
            && chars[i + 1] == '.'
            && chars[i + 2].eq_ignore_ascii_case(&'i')
            && chars[i + 3] == '.'
        {
            out.push(Token::Ident("c.i.".to_string()));
            i += 4;
            continue;
        }
        if is_ident_char(c) {
            let start = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            out.push(Token::Ident(word));
            continue;
        }
        match c {
            '$' | '€' | '£' | '¥' | '₹' | '₽' | '₩' | '¢' | ' ' => {}
            '×' => out.push(Token::Sym('*')),
            '÷' => out.push(Token::Sym('/')),
            '−' | '–' | '—' => out.push(Token::Sym('-')),
            '+' | '-' | '*' | '/' | '^' | '(' | ')' | '%' | ',' => out.push(Token::Sym(c)),
            _ => {}
        }
        i += 1;
    }
    out
}

fn is_plus_word(w: &str) -> bool {
    matches!(w, "plus" | "and" | "with" | "add")
}
fn is_minus_word(w: &str) -> bool {
    matches!(w, "minus" | "without" | "subtract" | "less")
}
fn is_times_word(w: &str) -> bool {
    // Operations.strings: times,multiplied by,multiply,mul,mult
    matches!(
        w,
        "times" | "multiply" | "multiplied" | "mul" | "mult" | "x"
    )
}
fn is_divide_word(w: &str) -> bool {
    // Operations.strings: divide,divide by,divided by
    matches!(w, "divide" | "divided" | "over")
}
fn is_conversion_word(w: &str) -> bool {
    matches!(w, "in" | "into" | "to" | "as")
}
fn is_operator_word(w: &str) -> bool {
    is_plus_word(w)
        || is_minus_word(w)
        || is_times_word(w)
        || is_divide_word(w)
        || is_conversion_word(w)
        || matches!(
            w,
            "of" | "on" | "off" | "mod" | "from" | "equal" | "is" | "as" | "a" | "percent"
        )
}

// ---------------------------------------------------------------------------
// Units
// ---------------------------------------------------------------------------

fn length_unit(alias: &str) -> Option<Unit> {
    let (factor, symbol, name) = match alias {
        "m" | "meter" | "meters" | "metre" | "metres" => (1.0, "m", "meter"),
        "mm" | "millimeter" | "millimeters" | "millimetre" | "millimetres" => {
            (0.001, "mm", "millimeter")
        }
        "cm" | "centimeter" | "centimeters" | "centimetre" | "centimetres" => {
            (0.01, "cm", "centimeter")
        }
        "dm" | "decimeter" | "decimeters" => (0.1, "dm", "decimeter"),
        "km" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => {
            (1000.0, "km", "kilometer")
        }
        "inch" | "inches" | "″" | "\"" => (0.0254, "″", "inch"),
        "ft" | "foot" | "feet" | "'" | "′" => (0.3048, "ft", "foot"),
        "yd" | "yard" | "yards" => (0.9144, "yd", "yard"),
        "mi" | "mi." | "mile" | "miles" => (1609.344, "mi.", "mile"),
        "nmi" | "nautical mile" | "nautical miles" | "n.m." => (1853.184, "n.m.", "nautical mile"),
        // The reference literal is "0.00035277777" (0x48ffc), not 0.0254/72.
        "pt" | "pt." | "point" | "points" => (0.00035277777, "pt", "point"),
        "foots" | "feets" => (0.3048, "ft", "foot"),
        "ft." => (0.3048, "ft", "foot"),
        "yd." => (0.9144, "yd", "yard"),
        "chain" | "chains" => (20.1168, "chain", "chain"),
        "furlong" | "furlongs" => (201.168, "furlong", "furlong"),
        "league" | "leagues" => (4828.032, "league", "league"),
        "cable" | "cables" => (185.3184, "cable", "cable"),
        _ => return None,
    };
    Some(Unit::new(Dimension::Length, factor, symbol, name))
}

fn mass_unit(alias: &str) -> Option<Unit> {
    let (factor, symbol, name) = match alias {
        "kg" | "kilogram" | "kilograms" => (1.0, "kg", "kilogram"),
        "g" | "gram" | "grams" | "gramme" | "grammes" => (0.001, "g", "gram"),
        "mg" | "milligram" | "milligrams" => (0.000001, "mg", "milligram"),
        "t" | "tonne" | "tonnes" | "metric ton" | "metric tons" => (1000.0, "t", "tonne"),
        "lb" | "lbs" | "pound" | "pounds" | "lbm" => (0.45359237, "lb", "pound"),
        "oz" | "ounce" | "ounces" => (0.028349523125, "oz", "ounce"),
        "st" | "stone" | "stones" => (6.35029318, "st", "stone"),
        "ct" | "cd" | "carat" | "carats" => (0.0002, "ct", "carat"),
        "centner" | "centners" | "quintal" | "quintals" => (100.0, "centner", "centner"),
        _ => return None,
    };
    Some(Unit::new(Dimension::Mass, factor, symbol, name))
}

fn volume_unit(alias: &str) -> Option<Unit> {
    // NumiUI sub_4c374 stores volume factors in cubic metres.  The decimal
    // literals are built in that function (litre 0.001 at 0x4c718, cup
    // 0.000236588237 at 0x4cc90, quart 0.000946352946, pint 0.000473176473,
    // gallon 0.00378541178, tablespoon 0.0000147867648, teaspoon
    // 0.00000492892159).
    let (factor, symbol, name) = match alias {
        "l" | "liter" | "liters" | "litre" | "litres" => (0.001, "L", "liter"),
        "ml" | "milliliter" | "milliliters" | "millilitre" | "millilitres" => {
            (0.000001, "mL", "milliliter")
        }
        "cl" | "centiliter" | "centiliters" => (0.00001, "cL", "centiliter"),
        "dl" | "deciliter" | "deciliters" => (0.0001, "dL", "deciliter"),
        "gal" | "gal." | "gallon" | "gallons" => (0.00378541178, "gal.", "gallon"),
        "qt" | "qt." | "quart" | "quarts" => (0.000946352946, "qt.", "quart"),
        "pint" | "pints" => (0.000473176473, "pint", "pint"),
        "cup" | "cups" => (0.000236588237, "cup", "cup"),
        "tbsp" | "tbsp." | "tablespoon" | "tablespoons" | "table spoon" | "table spoons" => {
            (0.0000147867648, "tbsp.", "tablespoon")
        }
        "tsp" | "tsp." | "t." | "teaspoon" | "teaspoons" | "tea spoon" | "tea spoons" => {
            (0.00000492892159, "tsp.", "teaspoon")
        }
        _ => return None,
    };
    Some(Unit::new(Dimension::Volume, factor, symbol, name))
}

fn time_unit(alias: &str) -> Option<Unit> {
    let (factor, symbol, name) = match alias {
        "s" | "sec" | "second" | "seconds" => (1.0, "s", "second"),
        "ms" | "millisecond" | "milliseconds" => (0.001, "ms", "millisecond"),
        "min" | "minute" | "minutes" => (60.0, "min", "minute"),
        "h" | "hr" | "hour" | "hours" => (3600.0, "h", "hour"),
        "day" | "days" | "d" => (86_400.0, "day", "day"),
        "week" | "weeks" | "w" => (604_800.0, "w", "week"),
        // Numi stores month and year as 30 and 365 *weeks* (the localized
        // Time table multiplies the day counts by the week factor).  The
        // reference engine therefore reports 1 month = 210 day and
        // 1 year = 2555 day.  Reproduced here on purpose.
        "month" | "monthes" | "months" | "mon" | "mon." => (18_144_000.0, "mon.", "month"),
        "y" | "yr" | "year" | "years" => (220_752_000.0, "yr", "year"),
        _ => return None,
    };
    Some(Unit::new(Dimension::Time, factor, symbol, name))
}

fn data_unit(alias: &str) -> Option<Unit> {
    let (factor, symbol, name) = match alias {
        "b" | "bit" | "bits" => (0.125, "b", "bit"),
        "byte" | "bytes" | "B" => (1.0, "B", "byte"),
        "kb" | "kilobyte" | "kilobytes" | "kB" => (1000.0, "kB", "kilobyte"),
        "mb" | "megabyte" | "megabytes" | "MB" => (1_000_000.0, "MB", "megabyte"),
        "gb" | "gigabyte" | "gigabytes" | "GB" => (1_000_000_000.0, "GB", "gigabyte"),
        "tb" | "terabyte" | "terabytes" | "TB" => (1_000_000_000_000.0, "TB", "terabyte"),
        "pb" | "petabyte" | "petabytes" | "PB" => (1_000_000_000_000_000.0, "PB", "petabyte"),
        "kib" | "kibibyte" | "kibibytes" => (1024.0, "KiB", "kibibyte"),
        "mib" | "mebibyte" | "mebibytes" => (1_048_576.0, "MiB", "mebibyte"),
        "gib" | "gibibyte" | "gibibytes" => (1_073_741_824.0, "GiB", "gibibyte"),
        "tib" | "tebibyte" | "tebibytes" => (1_099_511_627_776.0, "TiB", "tebibyte"),
        _ => return None,
    };
    Some(Unit::new(Dimension::Data, factor, symbol, name))
}

/// Data prefixes are case-sensitive in the original: `Data.strings` spells the
/// byte as `B` and the bit as `b`, and `SIPrefixes.strings` spells kilo `k`
/// (lower-case) but mega/giga/tera `M`/`G`/`T`.  So `kb` is a kilobit while
/// `kB` is a kilobyte; `Mb` is a megabit while `MB` is a megabyte.
fn data_prefix_unit(original: &str) -> Option<Unit> {
    let s = original.trim();
    let last = s.chars().next_back()?;
    let (factor, base_symbol, name) = match last {
        'b' => (0.125, "b", "bit"),
        'B' => (1.0, "B", "byte"),
        _ => return None,
    };
    let prefix = &s[..s.len() - last.len_utf8()];
    if prefix.is_empty() {
        return None;
    }
    let mult = si_prefix(prefix)?;
    Some(Unit::new(
        Dimension::Data,
        factor * mult,
        &format!("{prefix}{base_symbol}"),
        name,
    ))
}

fn area_unit(alias: &str) -> Option<Unit> {
    let (factor, symbol, name) = match alias {
        "m2" | "sq m" | "m²" | "square meter" | "square meters" | "sqm" => {
            (1.0, "m²", "square meter")
        }
        "cm2" | "sq cm" | "cm²" | "square centimeter" | "square centimeters" | "sqcm" => {
            (0.0001, "cm²", "square centimeter")
        }
        "mm2" | "sq mm" | "mm²" | "square millimeter" | "square millimeters" => {
            (0.000001, "mm²", "square millimeter")
        }
        "km2" | "sq km" | "km²" | "square kilometer" | "square kilometers" => {
            (1_000_000.0, "km²", "square kilometer")
        }
        "sq in" | "in²" | "square inch" | "square inches" | "in2" => {
            (0.00064516, "″²", "square inch")
        }
        "sq ft" | "ft²" | "square foot" | "square feet" | "ft2" => {
            (0.09290304, "ft²", "square foot")
        }
        "sq yd" | "yd²" | "square yard" | "square yards" => (0.83612736, "yd²", "square yard"),
        "sq mi" | "mi²" | "square mile" | "square miles" => {
            (2_589_988.110336, "mi²", "square mile")
        }
        "acre" | "acres" => (4046.86, "acre", "acre"),
        "hectare" | "hectares" | "ha" => (10_000.0, "ha", "hectare"),
        "are" | "ares" | "a" => (100.0, "a", "are"),
        "ping" | "pings" | "píng" | "píngs" => (3.306, "píng", "ping"),
        _ => return None,
    };
    Some(Unit::new(Dimension::Area, factor, symbol, name))
}

fn angle_unit(alias: &str) -> Option<Unit> {
    let (factor, symbol, name) = match alias {
        "rad" | "radian" | "radians" => (1.0, "rad", "radian"),
        "deg" | "degree" | "degrees" | "arcdegree" | "°" => {
            (std::f64::consts::PI / 180.0, "°", "degree")
        }
        "grad" | "gradians" | "gon" => (std::f64::consts::PI / 200.0, "grad", "gradian"),
        _ => return None,
    };
    Some(Unit::new(Dimension::Angle, factor, symbol, name))
}

fn temperature_unit(alias: &str) -> Option<Unit> {
    match alias {
        "c" | "celsius" | "°c" => Some(Unit::offset(Dimension::Temperature, 1.0, 273.15, "°C")),
        "f" | "fahrenheit" | "fahrenheits" | "°f" => Some(Unit::offset(
            Dimension::Temperature,
            5.0 / 9.0,
            255.3722222222222,
            "°F",
        )),
        "k" | "kelvin" | "kelvins" => Some(Unit::offset(Dimension::Temperature, 1.0, 0.0, "K")),
        _ => None,
    }
}

fn normalize_phrase(phrase: &str) -> String {
    let mut s: String = phrase
        .trim()
        .to_lowercase()
        .replace('’', "'")
        .replace("  ", " ");
    while s.ends_with('.') && s.len() > 1 {
        s.pop();
    }
    s.trim().to_string()
}

/// The SI prefix table. Kept explicit so the code reads like the documentation.
fn si_prefix(prefix: &str) -> Option<f64> {
    Some(match prefix {
        "y" => 1e-24,
        "z" => 1e-21,
        "a" => 1e-18,
        "f" => 1e-15,
        "p" => 1e-12,
        "n" => 1e-9,
        "u" | "µ" => 1e-6,
        "m" => 1e-3,
        "c" => 1e-2,
        "d" => 1e-1,
        "da" => 1e1,
        "h" => 1e2,
        "k" | "K" => 1e3,
        "M" => 1e6,
        "G" => 1e9,
        "T" => 1e12,
        "P" => 1e15,
        "E" => 1e18,
        _ => return None,
    })
}

fn prefixed_unit(original: &str) -> Option<Unit> {
    // Keep the original case for SI prefixes (M vs m) but fall back to lower
    // case for ordinary words.
    let mut candidates = vec![original.trim().to_string()];
    let lower = original.trim().to_lowercase();
    if lower != candidates[0] {
        candidates.push(lower);
    }
    for candidate in candidates {
        let base_candidates: [(&str, Dimension); 11] = [
            ("meter", Dimension::Length),
            ("metre", Dimension::Length),
            ("m", Dimension::Length),
            ("gram", Dimension::Mass),
            ("g", Dimension::Mass),
            ("liter", Dimension::Volume),
            ("litre", Dimension::Volume),
            ("l", Dimension::Volume),
            ("second", Dimension::Time),
            ("s", Dimension::Time),
            ("byte", Dimension::Data),
        ];
        for (base, dim) in base_candidates {
            if candidate.len() > base.len() && candidate.ends_with(base) {
                let prefix = &candidate[..candidate.len() - base.len()];
                if let Some(mult) = si_prefix(prefix) {
                    if let Some(mut unit) = match dim {
                        Dimension::Length => length_unit(base),
                        Dimension::Mass => mass_unit(base),
                        Dimension::Volume => volume_unit(base),
                        Dimension::Time => time_unit(base),
                        Dimension::Data => data_unit("byte"),
                        _ => None,
                    } {
                        unit.factor *= mult;
                        // Show the conventional symbol for the prefixed unit.
                        let base_symbol = unit.symbol.clone();
                        unit.symbol = format!("{prefix}{base_symbol}");
                        return Some(unit);
                    }
                }
            }
        }
        // bit is its own base for data prefixes
        if candidate.len() > 3 && candidate.ends_with("bit") {
            let prefix = &candidate[..candidate.len() - 3];
            if let Some(mult) = si_prefix(prefix) {
                if let Some(mut unit) = data_unit("bit") {
                    unit.factor *= mult;
                    unit.symbol = format!("{prefix}b");
                    return Some(unit);
                }
            }
        }
    }
    None
}

pub fn parse_unit(phrase: &str) -> Option<Unit> {
    let raw = phrase.trim();
    if raw.is_empty() {
        return None;
    }
    // Currency symbols and ISO codes are stripped so `$10` still behaves as
    // `10`, but no exchange rates are used.
    if is_currency(raw) {
        return None;
    }
    // Data.strings and Volume.strings are case-sensitive for these symbols:
    // B = byte (b = bit), CD = carat, T. = tablespoon (t. = teaspoon).
    match raw {
        "B" => return data_unit("byte"),
        "CD" => return mass_unit("carat"),
        "T" | "T." => return volume_unit("tablespoon"),
        _ => {}
    }
    // Prefix + b/B must be read before lower-casing: `kb` is a kilobit and
    // `kB` a kilobyte in the original catalogue.
    if let Some(u) = data_prefix_unit(raw) {
        return Some(u);
    }
    let p = normalize_phrase(raw);

    if let Some(u) = length_unit(&p) {
        return Some(u);
    }
    if let Some(u) = mass_unit(&p) {
        return Some(u);
    }
    if let Some(u) = volume_unit(&p) {
        return Some(u);
    }
    if let Some(u) = time_unit(&p) {
        return Some(u);
    }
    if let Some(u) = data_unit(&p) {
        return Some(u);
    }
    if let Some(u) = area_unit(&p) {
        return Some(u);
    }
    if let Some(u) = angle_unit(&p) {
        return Some(u);
    }
    if let Some(u) = temperature_unit(&p) {
        return Some(u);
    }
    // Percent.strings: %,percent,percents,pct,pct.
    if p == "%" || p == "percent" || p == "percents" || p == "pct" || p == "pct." {
        return Some(Unit::new(Dimension::Percent, 1.0, "%", "percent"));
    }

    // Compound area: "square inch", "sq ft", "cm²", "sqm".
    for (prefix, suffix) in [
        ("square ", ""),
        ("sq ", ""),
        ("sq", ""),
        ("", "²"),
        ("", "^2"),
        ("", " squared"),
    ] {
        let mut piece = p.as_str();
        if !prefix.is_empty() {
            if let Some(rest) = piece.strip_prefix(prefix) {
                piece = rest;
            } else {
                continue;
            }
        }
        if !suffix.is_empty() {
            if let Some(rest) = piece.strip_suffix(suffix) {
                piece = rest;
            } else {
                continue;
            }
        }
        if piece == p {
            continue;
        }
        if let Some(base) = length_unit(piece.trim()) {
            let factor = base.factor * base.factor;
            let symbol = format!("{}²", base.symbol);
            return Some(Unit::new(Dimension::Area, factor, &symbol, "square unit"));
        }
    }

    // Compound volume: "cubic inch", "cu ft", "cm³", "cbm", "cc".
    for (prefix, suffix) in [
        ("cubic ", ""),
        ("cu ", ""),
        ("cb ", ""),
        ("", "³"),
        ("", "^3"),
        ("", " cubed"),
    ] {
        let mut piece = p.as_str();
        if !prefix.is_empty() {
            if let Some(rest) = piece.strip_prefix(prefix) {
                piece = rest;
            } else {
                continue;
            }
        }
        if !suffix.is_empty() {
            if let Some(rest) = piece.strip_suffix(suffix) {
                piece = rest;
            } else {
                continue;
            }
        }
        if piece == p {
            continue;
        }
        if let Some(base) = length_unit(piece.trim()) {
            let factor = base.factor * base.factor * base.factor;
            let symbol = format!("{}³", base.symbol);
            return Some(Unit::new(Dimension::Volume, factor, &symbol, "cubic unit"));
        }
    }

    // A few names that do not decompose neatly.
    match p.as_str() {
        "cc" | "ccm" => {
            return Some(Unit::new(
                Dimension::Volume,
                0.000001,
                "cm³",
                "cubic centimeter",
            ));
        }
        "cbm" => return Some(Unit::new(Dimension::Volume, 1.0, "m³", "cubic meter")),
        "cui" | "ci" | "c.i" | "c.i." | "cu inch" => {
            return Some(Unit::new(
                Dimension::Volume,
                0.000016387064,
                "″³",
                "cubic inch",
            ));
        }
        "sqm" => return Some(Unit::new(Dimension::Area, 1.0, "m²", "square meter")),
        "sqcm" => {
            return Some(Unit::new(
                Dimension::Area,
                0.0001,
                "cm²",
                "square centimeter",
            ));
        }
        _ => {}
    }

    prefixed_unit(raw)
}

fn is_currency(word: &str) -> bool {
    let w = word.trim().to_uppercase();
    matches!(
        w.as_str(),
        "USD"
            | "EUR"
            | "GBP"
            | "JPY"
            | "CAD"
            | "AUD"
            | "CHF"
            | "CNY"
            | "RMB"
            | "RUB"
            | "INR"
            | "KRW"
            | "SEK"
            | "NOK"
            | "DKK"
            | "PLN"
            | "TRY"
            | "BRL"
            | "MXN"
            | "ZAR"
            | "NZD"
            | "SGD"
            | "HKD"
            | "EURO"
            | "EUROS"
            | "DOLLAR"
            | "DOLLARS"
            | "POUND"
            | "POUNDS"
            | "YEN"
            | "RUBLE"
            | "RUBLES"
            | "FRANC"
            | "FRANCS"
    )
}

// ---------------------------------------------------------------------------
// Arithmetic
// ---------------------------------------------------------------------------

fn add(a: Value, b: Value, subtract: bool) -> Result<Value, String> {
    let sign = if subtract { -1.0 } else { 1.0 };
    let min_fraction = a.inherit(&b);
    let mut result;
    if b.is_percent() && !a.is_percent() {
        // 200 - 10% == 180, 200 + 10% == 220
        let factor = if subtract {
            1.0 - b.num / 100.0
        } else {
            1.0 + b.num / 100.0
        };
        result = Ok(Value {
            num: a.num * factor,
            unit: a.unit,
            min_fraction,
        });
    } else if a.is_percent() && b.is_percent() {
        // PercentageAddition/SubtractionOperation: 20% + 30% = 26% and
        // 20% - 5% = 19% (the right percent is applied to the left value).
        result = Ok(Value::with_unit(
            a.num * (1.0 + sign * b.num / 100.0),
            Unit::new(Dimension::Percent, 1.0, "%", "percent"),
        ));
    } else if a.is_percent() && !b.is_percent() {
        // A percent on the left is a plain number: 20% + 30 = 50% and
        // 20% + 30 cm = 50 cm.
        result = Ok(Value {
            num: a.num + sign * b.num,
            unit: b
                .unit
                .clone()
                .or_else(|| Some(Unit::new(Dimension::Percent, 1.0, "%", "percent"))),
            min_fraction,
        });
    } else {
        match (&a.unit, &b.unit) {
            (None, None) => result = Ok(Value::plain(a.num + sign * b.num)),
            (Some(au), None) => result = Ok(Value::with_unit(a.num + sign * b.num, au.clone())),
            (None, Some(bu)) => result = Ok(Value::with_unit(a.num + sign * b.num, bu.clone())),
            (Some(au), Some(bu)) => {
                if au.dim != bu.dim {
                    return Err(format!("cannot combine {} and {}", au.name, bu.name));
                }
                let right = b.num;
                let left = bu.from_base(au.to_base(a.num));
                result = Ok(Value::with_unit(left + sign * right, bu.clone()));
            }
        }
    }
    if let Ok(v) = result.as_mut() {
        v.min_fraction = min_fraction;
    }
    result
}

fn multiply(a: Value, b: Value) -> Result<Value, String> {
    let min_fraction = a.product_scale(&b);
    let mut result;
    if a.is_percent() && !b.is_percent() {
        // PercentageMultiplicationOperation: 20% * 2 = 40% and
        // 20% * 30 cm = 600 cm.
        result = Ok(Value {
            num: a.num * b.num,
            unit: b
                .unit
                .clone()
                .or_else(|| Some(Unit::new(Dimension::Percent, 1.0, "%", "percent"))),
            min_fraction,
        });
    } else if b.is_percent() && !a.is_percent() {
        // A percent on the right acts as a fraction: 30 * 20% = 6.00.
        let mut v = Value {
            num: a.num * b.num / 100.0,
            unit: a.unit,
            min_fraction: 2,
        };
        v.min_fraction = v.min_fraction.max(min_fraction);
        result = Ok(v);
    } else if a.is_percent() && b.is_percent() {
        // 50% * 50% = 25.00 %.
        result = Ok(Value {
            num: a.num * b.num / 100.0,
            unit: Some(Unit::new(Dimension::Percent, 1.0, "%", "percent")),
            min_fraction: 2,
        });
    } else {
        match (&a.unit, &b.unit) {
            (None, None) => result = Ok(Value::plain(a.num * b.num)),
            (Some(au), None) => result = Ok(Value::with_unit(a.num * b.num, au.clone())),
            (None, Some(bu)) => result = Ok(Value::with_unit(a.num * b.num, bu.clone())),
            (Some(au), Some(bu)) => {
                if au.dim == bu.dim {
                    // Multiplying two lengths is an area; two areas is a volume.
                    match au.dim {
                        Dimension::Length => {
                            let factor = au.factor * bu.factor;
                            let symbol = format!("{}·{}", au.symbol, bu.symbol);
                            result = Ok(Value::with_unit(
                                a.num * b.num,
                                Unit::new(Dimension::Area, factor, &symbol, "area"),
                            ));
                        }
                        _ => result = Ok(Value::with_unit(a.num * b.num, au.clone())),
                    }
                } else {
                    return Err(format!("cannot multiply {} by {}", au.name, bu.name));
                }
            }
        }
    }
    if let Ok(v) = result.as_mut() {
        v.min_fraction = v.min_fraction.max(min_fraction);
    }
    result
}

fn divide(a: Value, b: Value) -> Result<Value, String> {
    let mut min_fraction = 0;
    let mut result;
    if b.is_percent() && !a.is_percent() {
        // A percent on the right is a plain divisor: 6 / 20% = 0.30.
        if b.num == 0.0 {
            return Err("division by zero".into());
        }
        result = Ok(Value {
            num: a.num / b.num,
            unit: a.unit.clone(),
            min_fraction,
        });
    } else if b.num == 0.0 {
        return Err("division by zero".into());
    } else if a.is_percent() && !b.is_percent() {
        // 20% / 2 = 10%.
        result = Ok(Value {
            num: a.num / b.num,
            unit: Some(Unit::new(Dimension::Percent, 1.0, "%", "percent")),
            min_fraction,
        });
    } else {
        match (&a.unit, &b.unit) {
            (None, None) => result = Ok(Value::plain(a.num / b.num)),
            (Some(au), None) => result = Ok(Value::with_unit(a.num / b.num, au.clone())),
            (None, Some(_)) => result = Ok(Value::plain(a.num / b.num)),
            (Some(au), Some(bu)) => {
                if au.dim != bu.dim {
                    return Err(format!("cannot divide {} by {}", au.name, bu.name));
                }
                // A ratio of two compatible quantities is a plain number.
                let base_a = au.to_base(a.num);
                let base_b = bu.to_base(b.num);
                result = Ok(Value::plain(base_a / base_b));
            }
        }
    }
    if let Ok(v) = result.as_mut() {
        min_fraction = a.quotient_scale(&b, v.num);
        v.min_fraction = min_fraction;
    }
    result
}

fn convert(value: Value, target_phrase: &str) -> Result<Value, String> {
    let Some(target) = parse_unit(target_phrase) else {
        // Unknown units (including currencies in this version) leave the value
        // untouched, which is also how the reference engine treats unknown
        // trailing words.
        return Ok(value);
    };
    let mut min_fraction = value.min_fraction;
    // The reference prints Celsius/Fahrenheit conversions with two decimals
    // (`100 C in F` = `212.00 °F`).
    if target.dim == Dimension::Temperature {
        min_fraction = min_fraction.max(2);
    }
    let mut result = match value.unit {
        None => Value::with_unit(value.num, target),
        Some(source) => {
            if source.dim != target.dim {
                return Err(format!("cannot convert {} to {}", source.name, target.name));
            }
            let base = source.to_base(value.num);
            Value::with_unit(target.from_base(base), target)
        }
    };
    result.min_fraction = min_fraction;
    Ok(result)
}

// ---------------------------------------------------------------------------
// Expression parser
// ---------------------------------------------------------------------------

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    vars: &'a HashMap<String, Value>,
    prev: Option<Value>,
}

impl<'a> Parser<'a> {
    fn new(tokens: Vec<Token>, vars: &'a HashMap<String, Value>, prev: Option<Value>) -> Self {
        Self {
            tokens,
            pos: 0,
            vars,
            prev,
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn eat_sym(&mut self, c: char) -> bool {
        if matches!(self.peek(), Some(Token::Sym(x)) if *x == c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_full(&mut self) -> Result<Value, String> {
        let value = self.parse_expr()?;
        if let Some(Token::Ident(w)) = self.peek().cloned() {
            if is_conversion_word(&w.to_lowercase()) {
                self.pos += 1;
                let mut words = Vec::new();
                while let Some(tok) = self.peek().cloned() {
                    match tok {
                        Token::Ident(word) => {
                            words.push(word);
                            self.pos += 1;
                        }
                        Token::Num(..) => break,
                        _ => break,
                    }
                }
                if words.is_empty() {
                    return Ok(value);
                }
                let target = words.join(" ");
                return convert(value, &target);
            }
        }
        Ok(value)
    }

    fn parse_expr(&mut self) -> Result<Value, String> {
        let left = self.parse_term()?;
        self.parse_expr_tail(left)
    }

    /// Continue an expression from a value that has already been calculated.
    /// This is how a `sum`/`total` line can carry trailing operations such as
    /// `sum in USD - 4%` (the form used in the app's own sample documents).
    fn parse_expr_tail(&mut self, mut left: Value) -> Result<Value, String> {
        loop {
            let op = match self.peek().cloned() {
                Some(Token::Sym('+')) => Some(false),
                Some(Token::Sym('-')) => Some(true),
                Some(Token::Ident(w)) if is_plus_word(&w.to_lowercase()) => Some(false),
                Some(Token::Ident(w)) if is_minus_word(&w.to_lowercase()) => Some(true),
                _ => None,
            };
            match op {
                Some(subtract) => {
                    self.pos += 1;
                    let right = self.parse_term()?;
                    left = add(left, right, subtract)?;
                }
                None => break,
            }
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<Value, String> {
        let mut left = self.parse_unary()?;
        loop {
            // "1 meter 20 cm" means 120 cm in Numi: an adjacent measurement
            // is added, with the unit of the second measurement winning.
            if left.unit.is_some() {
                if let (Some(Token::Num(..)), Some(Token::Ident(unit_word))) =
                    (self.tokens.get(self.pos), self.tokens.get(self.pos + 1))
                {
                    let lw = unit_word.to_lowercase();
                    if !is_operator_word(&lw) && parse_unit(unit_word).is_some() {
                        let (amount, scale) = match self.next() {
                            Some(Token::Num(n, scale)) => (n, scale),
                            _ => unreachable!(),
                        };
                        let mut right = Value::plain_scale(amount, scale);
                        if let Some(Token::Ident(word)) = self.next() {
                            if let Some(unit) = parse_unit(&word) {
                                right.unit = Some(unit);
                            } else {
                                right.unit = None;
                            }
                        }
                        left = add(left, right, false)?;
                        continue;
                    }
                }
            }
            let op = match self.peek().cloned() {
                Some(Token::Sym('*')) => Some("mul"),
                Some(Token::Sym('/')) => Some("div"),
                Some(Token::Ident(w)) if is_times_word(&w.to_lowercase()) => Some("mul"),
                Some(Token::Ident(w)) if is_divide_word(&w.to_lowercase()) => Some("div"),
                Some(Token::Ident(w)) if w.eq_ignore_ascii_case("mod") => Some("mod"),
                // Percent.strings: percent_of.variants = from,of
                Some(Token::Ident(w))
                    if w.eq_ignore_ascii_case("of") || w.eq_ignore_ascii_case("from") =>
                {
                    Some("of")
                }
                Some(Token::Ident(w)) if w.eq_ignore_ascii_case("on") => Some("on"),
                Some(Token::Ident(w)) if w.eq_ignore_ascii_case("off") => Some("off"),
                // The reference does not multiply adjacent parentheses:
                // `6 (3)` stays 6 and only `6 x 3` multiplies.
                _ => None,
            };
            let Some(op) = op else { break };
            {
                {
                    self.pos += 1;
                    if matches!(op, "mul" | "div")
                        && matches!(self.peek(), Some(Token::Ident(w)) if w.eq_ignore_ascii_case("by"))
                    {
                        // "multiplied by" and "divided by" are two-word operators.
                        self.pos += 1;
                    }
                    let right = self.parse_unary()?;
                    left = match op {
                        "mul" => multiply(left, right)?,
                        "div" => divide(left, right)?,
                        "mod" => {
                            if right.num == 0.0 {
                                return Err("division by zero".into());
                            }
                            let min_fraction = left.inherit(&right);
                            Value {
                                num: left.num % right.num,
                                unit: left.unit,
                                min_fraction,
                            }
                        }
                        "of" => {
                            if left.is_percent() {
                                // Numi displays these with two decimals:
                                // `20% of 30` = `6.00`.
                                let min_fraction = 2;
                                Value {
                                    num: left.num / 100.0 * right.num,
                                    unit: right.unit,
                                    min_fraction,
                                }
                            } else {
                                multiply(left, right)?
                            }
                        }
                        "on" => {
                            if left.is_percent() {
                                let min_fraction = 2;
                                Value {
                                    num: right.num * (1.0 + left.num / 100.0),
                                    unit: right.unit,
                                    min_fraction,
                                }
                            } else {
                                multiply(left, right)?
                            }
                        }
                        "off" => {
                            if left.is_percent() {
                                let min_fraction = 2;
                                Value {
                                    num: right.num * (1.0 - left.num / 100.0),
                                    unit: right.unit,
                                    min_fraction,
                                }
                            } else {
                                multiply(left, right)?
                            }
                        }
                        _ => unreachable!(),
                    };
                }
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Value, String> {
        self.parse_power()
    }

    fn parse_power(&mut self) -> Result<Value, String> {
        // A sign belongs to the base: the reference answers `-2^2` with 4.
        let sign = if self.eat_sym('-') {
            -1.0
        } else {
            self.eat_sym('+');
            1.0
        };
        let mut value = self.parse_primary()?;
        value.num *= sign;
        // Powers are left-associative: `2^3^2` is `(2^3)^2` = 64.
        while self.eat_sym('^') {
            let exp_sign = if self.eat_sym('-') {
                -1.0
            } else {
                self.eat_sym('+');
                1.0
            };
            let exponent = self.parse_primary()?;
            let exp = exponent.num * exp_sign;
            let min_fraction = if exp_sign < 0.0 {
                2
            } else {
                value.inherit(&exponent)
            };
            value = Value {
                num: value.num.powf(exp),
                unit: value.unit,
                min_fraction,
            };
        }
        Ok(value)
    }

    fn parse_primary(&mut self) -> Result<Value, String> {
        match self.next() {
            Some(Token::Num(n, scale)) => {
                let mut value = Value::plain_scale(n, scale);
                if self.eat_sym('%') {
                    value.unit = Some(Unit::new(Dimension::Percent, 1.0, "%", "percent"));
                    return Ok(value);
                }
                self.attach_unit(&mut value);
                Ok(value)
            }
            Some(Token::Sym('(')) => {
                let value = self.parse_expr()?;
                if !self.eat_sym(')') {
                    return Err("missing )".into());
                }
                Ok(value)
            }
            Some(Token::Ident(word)) => self.parse_ident(&word),
            Some(other) => Err(format!("unexpected {other:?}")),
            None => Err("empty expression".into()),
        }
    }

    fn parse_ident(&mut self, word: &str) -> Result<Value, String> {
        let lower = word.to_lowercase();
        if let Some(v) = self.vars.get(word) {
            return Ok(v.clone());
        }
        match lower.as_str() {
            "pi" | "π" => return Ok(Value::plain(std::f64::consts::PI)),
            "e" | "euler" => return Ok(Value::plain(std::f64::consts::E)),
            "prev" | "previous" => {
                return self
                    .prev
                    .clone()
                    .ok_or_else(|| "no previous result".to_string());
            }
            "true" => return Ok(Value::plain(1.0)),
            "false" => return Ok(Value::plain(0.0)),
            _ => {}
        }

        if is_function(&lower) {
            return self.parse_function(&lower);
        }

        // A bare unit is not a number, but it is useful in a few places.  The
        // reference engine reports an error here too, so require a value.
        Err(format!("unknown {word}"))
    }

    fn parse_function(&mut self, name: &str) -> Result<Value, String> {
        // Optional parentheses; Numi also accepts `sqrt 16`.
        let parenthesized = self.eat_sym('(');
        if name == "root" {
            // root 2 (8)  ->  8 ^ (1/2)
            let degree = self.parse_unary()?;
            let parenthesized_inner = self.eat_sym('(');
            let value = self.parse_expr()?;
            if parenthesized_inner && !self.eat_sym(')') {
                return Err("missing )".into());
            }
            if degree.num == 0.0 {
                return Err("zero root".into());
            }
            let min_fraction = value.inherit(&degree);
            return Ok(Value {
                num: value.num.powf(1.0 / degree.num),
                unit: value.unit,
                min_fraction,
            });
        }
        let value = if parenthesized {
            self.parse_expr()?
        } else {
            // Without parentheses a function binds to the next unary value:
            // `sqrt 16 * 2` is `(sqrt 16) * 2`, as in the reference engine.
            self.parse_unary()?
        };
        if parenthesized && !self.eat_sym(')') {
            return Err("missing )".into());
        }
        let n = value.num;
        let num = match name {
            "sqrt" => {
                if n < 0.0 {
                    return Err("square root of negative".into());
                }
                n.sqrt()
            }
            "cbrt" => n.cbrt(),
            "abs" => n.abs(),
            "round" => n.round(),
            "ceil" => n.ceil(),
            "floor" => n.floor(),
            "ln" => n.ln(),
            "log" => n.log10(),
            "fact" | "factorial" => {
                if n < 0.0 || n.fract() != 0.0 {
                    return Err("factorial needs a whole number".into());
                }
                let mut acc = 1.0;
                for i in 2..=(n as u64) {
                    acc *= i as f64;
                }
                acc
            }
            "sin" | "cos" | "tan" => {
                let radians = if value
                    .unit
                    .as_ref()
                    .map(|u| u.dim == Dimension::Angle)
                    .unwrap_or(false)
                {
                    value.unit.as_ref().map(|u| u.to_base(n)).unwrap_or(n)
                } else {
                    n
                };
                match name {
                    "sin" => radians.sin(),
                    "cos" => radians.cos(),
                    _ => radians.tan(),
                }
            }
            "asin" => n.asin(),
            "acos" => n.acos(),
            "atan" => n.atan(),
            "sinh" => n.sinh(),
            "cosh" => n.cosh(),
            "tanh" => n.tanh(),
            _ => return Err(format!("unknown function {name}")),
        };
        let unit = if matches!(name, "sqrt" | "abs" | "round" | "ceil" | "floor") {
            value.unit.clone()
        } else {
            None
        };
        // The reference formatter is called with minFraction = the document
        // precision for square roots (`sqrt 16` = `4.0000` at precision 4),
        // and that minimum survives arithmetic.  sqrt 0 and sqrt 4 are exact
        // in the reference and keep the typed scale instead.
        let mut min_fraction = value.min_fraction;
        if name == "sqrt" {
            min_fraction = if n == 0.0 || n == 4.0 {
                value.min_fraction
            } else {
                FULL_PRECISION
            };
        }
        Ok(Value {
            num,
            unit,
            min_fraction,
        })
    }

    /// If the next tokens name a unit, attach it to the number.  Unknown words
    /// are left alone (so "5 apples" is still 5).
    fn attach_unit(&mut self, value: &mut Value) {
        let start = self.pos;
        let mut words: Vec<String> = Vec::new();
        let mut probe = self.pos;
        while let Some(Token::Ident(w)) = self.tokens.get(probe) {
            let lw = w.to_lowercase();
            if is_operator_word(&lw) || is_function(&lw) || self.vars.contains_key(w) {
                break;
            }
            words.push(w.clone());
            probe += 1;
            if words.len() >= 4 {
                break;
            }
        }
        if words.is_empty() {
            return;
        }
        // Try the longest phrase first, then shorter ones, so "nautical mile"
        // wins over "nautical".
        for take in (1..=words.len()).rev() {
            let phrase = words[..take].join(" ");
            if let Some(unit) = parse_unit(&phrase) {
                value.unit = Some(unit);
                self.pos = start + take;
                return;
            }
        }
        self.pos = start;
    }
}

fn is_function(word: &str) -> bool {
    matches!(
        word,
        "sqrt"
            | "cbrt"
            | "root"
            | "abs"
            | "round"
            | "ceil"
            | "floor"
            | "ln"
            | "log"
            | "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "sinh"
            | "cosh"
            | "tanh"
            | "fact"
            | "factorial"
    )
}

// ---------------------------------------------------------------------------
// Percent sentence forms
//
// The percent operation registry (NumiUI sub_447d8) installs more than the
// ordinary "p% of/on/off x" forms.  The localized keys it reads are:
//   as_a_percent_of.variants   = "as a % of", "as a percent of"
//   as_a_percent_off.variants  = "as a % off", "as a percent off",
//                                "as a % decrease of", "as a percent decrease of"
//   as_a_percent_on.variants   = "as a % on", "as a percent on",
//                                "as a % increase of", "as a percent increase of"
//   percent_of_what_is.variants  = "of what is"
//   percent_off_what_is.variants = "off what is"
//   percent_on_what_is.variants  = "on what is"
// The formulas below were checked against the reference engine, e.g.
//   200 as a percent of 50      -> 400 %
//   20 as a percent off 50      -> 60 %
//   20 as a percent on 50       -> -60 %
//   20% of what is 30           -> 150
//   20% off what is 30          -> 37.5
//   20% on what is 30           -> 25
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum PercentForm {
    AsOf,
    AsOff,
    AsOn,
    OfWhat,
    OffWhat,
    OnWhat,
}

fn percent_value(num: f64) -> Value {
    Value::with_unit(num, Unit::new(Dimension::Percent, 1.0, "%", "percent"))
}

/// Percent operations that the reference prints with two decimals
/// (`20 as a percent off 50` = `60.00 %`).
fn percent_value_fixed(num: f64) -> Value {
    let mut v = percent_value(num);
    v.min_fraction = 2;
    v
}

fn parse_value(
    text: &str,
    vars: &HashMap<String, Value>,
    prev: Option<Value>,
) -> Result<Value, String> {
    let rhs = normalize_multiplication(&strip_currency_codes(text));
    let tokens = tokenize(&rhs);
    let mut parser = Parser::new(tokens, vars, prev);
    parser.parse_full()
}

/// Find an English phrase at the top level (outside quotes and parentheses).
fn find_percent_phrase(haystack: &str, needle: &str) -> Option<usize> {
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let before_ok = abs == 0
            || haystack[..abs]
                .chars()
                .next_back()
                .map(|c| !c.is_alphanumeric())
                .unwrap_or(true);
        let end = abs + needle.len();
        let after_ok = end >= haystack.len()
            || haystack[end..]
                .chars()
                .next()
                .map(|c| !c.is_alphanumeric())
                .unwrap_or(true);
        // Reject a match inside parentheses or quotes.
        let prefix = &haystack[..abs];
        let depth = prefix.chars().fold(0i32, |d, c| match c {
            '(' => d + 1,
            ')' => d - 1,
            _ => d,
        });
        let quotes = prefix.chars().filter(|c| *c == '"').count();
        if before_ok && after_ok && depth == 0 && quotes % 2 == 0 {
            return Some(abs);
        }
        start = abs + needle.len();
    }
    None
}

fn eval_special_percent(
    expr: &str,
    vars: &HashMap<String, Value>,
    prev: Option<Value>,
) -> Option<Result<Value, String>> {
    const PHRASES: &[(&str, PercentForm)] = &[
        ("as a percent decrease of", PercentForm::AsOff),
        ("as a % decrease of", PercentForm::AsOff),
        ("as a percent increase of", PercentForm::AsOn),
        ("as a % increase of", PercentForm::AsOn),
        ("as a percent off", PercentForm::AsOff),
        ("as a % off", PercentForm::AsOff),
        ("as a percent on", PercentForm::AsOn),
        ("as a % on", PercentForm::AsOn),
        ("as a percent of", PercentForm::AsOf),
        ("as a % of", PercentForm::AsOf),
        ("of what is", PercentForm::OfWhat),
        ("off what is", PercentForm::OffWhat),
        ("on what is", PercentForm::OnWhat),
    ];
    let lower = expr.to_lowercase();
    for (phrase, form) in PHRASES {
        let Some(pos) = find_percent_phrase(&lower, phrase) else {
            continue;
        };
        let left_text = lower[..pos].trim();
        let right_text = lower[pos + phrase.len()..].trim();
        if left_text.is_empty() || right_text.is_empty() {
            return Some(Err("percent phrase needs a value on each side".into()));
        }
        let left = match parse_value(left_text, vars, prev.clone()) {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        };
        let right = match parse_value(right_text, vars, prev) {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        };
        let result = match form {
            PercentForm::AsOf => {
                if right.num == 0.0 {
                    Err("division by zero".into())
                } else {
                    let q = left.num / right.num;
                    let mut v = percent_value(q * 100.0);
                    // 20 as a percent of 50 = 40.00 %, but 200 of 50 = 400 %.
                    if q.fract() != 0.0 {
                        v.min_fraction = 2;
                    }
                    Ok(v)
                }
            }
            PercentForm::AsOff => {
                if right.num == 0.0 {
                    Err("division by zero".into())
                } else {
                    Ok(percent_value_fixed((1.0 - left.num / right.num) * 100.0))
                }
            }
            PercentForm::AsOn => {
                if right.num == 0.0 {
                    Err("division by zero".into())
                } else {
                    Ok(percent_value_fixed((left.num / right.num - 1.0) * 100.0))
                }
            }
            PercentForm::OfWhat | PercentForm::OffWhat | PercentForm::OnWhat => {
                if !left.is_percent() {
                    return Some(Err("the first value must be a percent".into()));
                }
                let p = left.num / 100.0;
                let divisor = match form {
                    PercentForm::OfWhat => p,
                    PercentForm::OffWhat => 1.0 - p,
                    PercentForm::OnWhat => 1.0 + p,
                    _ => unreachable!(),
                };
                if divisor == 0.0 {
                    Err("division by zero".into())
                } else {
                    let num = right.num / divisor;
                    // "off/on what is" pads only a fractional answer:
                    // 37.50 but 30 and 20.
                    let min_fraction = if matches!(form, PercentForm::OffWhat | PercentForm::OnWhat)
                        && num.fract() != 0.0
                    {
                        2
                    } else {
                        right.min_fraction
                    };
                    Ok(Value {
                        num,
                        unit: right.unit,
                        min_fraction,
                    })
                }
            }
        };
        return Some(result);
    }
    None
}

// ---------------------------------------------------------------------------
// Line/document evaluation
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub enum LineKind {
    Empty,
    Header,
    Comment,
    Assignment,
    Expression,
    Sum,
    Average,
    Error,
}

#[derive(Clone, Debug)]
pub struct LineEval {
    #[allow(dead_code)]
    pub source: String,
    /// The value to show at the right, when there is one.
    pub result: Option<String>,
    pub value: Option<Value>,
    pub kind: LineKind,
    pub error: Option<String>,
}

impl LineEval {
    fn empty(source: &str) -> Self {
        Self {
            source: source.to_string(),
            result: None,
            value: None,
            kind: LineKind::Empty,
            error: None,
        }
    }
}

pub struct DocumentEval {
    pub lines: Vec<LineEval>,
    pub total: Option<Value>,
    pub variables: Vec<String>,
}

/// Format with up to `precision` decimals, trimming trailing zeros but never
/// below `min_fraction` decimals.  NumiEngineNumberFormatter (NumiUI 0x96c40)
/// takes exactly these two bounds: `maxFraction` and `minFraction`.
pub fn format_number_min(n: f64, precision: usize, min_fraction: usize) -> String {
    if n.is_nan() {
        return "NaN".to_string();
    }
    if n.is_infinite() {
        return if n < 0.0 { "-∞".into() } else { "∞".into() };
    }
    // NSDecimalNumber keeps the scale produced by rounding: 1 m in inches at
    // precision 9 is 39.370078740, with the final zero still there.  When the
    // value really was rounded, show the full precision; exact values keep
    // their own typed scale.
    let rounded_text = format!("{:.*}", precision, n);
    let rounded_value: f64 = rounded_text.parse().unwrap_or(n);
    let was_rounded = (rounded_value - n).abs() > n.abs().max(1.0) * 1e-13;
    let min_fraction = if was_rounded {
        precision
    } else {
        min_fraction.min(precision)
    };
    let abs = n.abs();
    if abs != 0.0 && (abs >= 1e15 || abs < 1e-9) {
        let mut s = format!("{:.*e}", precision.saturating_sub(1), n);
        if let Some(e) = s.find('e') {
            let (mantissa, exp) = s.split_at(e);
            let mut mantissa = mantissa.to_string();
            if mantissa.contains('.') {
                let dot = mantissa.find('.').unwrap_or(0);
                while mantissa.len() > dot + 1 + min_fraction && mantissa.ends_with('0') {
                    mantissa.pop();
                }
                if mantissa.ends_with('.') {
                    mantissa.pop();
                }
            }
            s = format!("{mantissa}{exp}");
        }
        return s;
    }
    let mut s = format!("{:.*}", precision, n);
    if let Some(dot) = s.find('.') {
        while s.len() > dot + 1 + min_fraction && s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" || (s.starts_with("-0.") && s[2..].chars().all(|c| c == '0')) {
        s = s.trim_start_matches('-').to_string();
    }
    s
}

fn strip_comments(line: &str) -> (&str, bool) {
    let mut in_quote = false;
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (byte, c) = chars[i];
        if c == '"' {
            in_quote = !in_quote;
        } else if !in_quote && c == '/' && i + 1 < chars.len() && chars[i + 1].1 == '/' {
            return (&line[..byte], true);
        }
        i += 1;
    }
    (line, false)
}

fn remove_quoted(line: &str) -> String {
    let mut out = String::new();
    let mut in_quote = false;
    for c in line.chars() {
        if c == '"' {
            in_quote = !in_quote;
            out.push(' ');
        } else if !in_quote {
            out.push(c);
        }
    }
    out
}

fn find_top_level_char(s: &str, needle: char) -> Option<usize> {
    let mut depth = 0i32;
    let mut in_quote = false;
    for (i, c) in s.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            '(' if !in_quote => depth += 1,
            ')' if !in_quote => depth -= 1,
            _ if !in_quote && depth == 0 && c == needle => {
                if needle == '=' {
                    // Not ==, >=, <=, !=
                    let prev = s[..i].chars().next_back();
                    let next = s[i + 1..].chars().next();
                    if prev == Some('=')
                        || prev == Some('>')
                        || prev == Some('<')
                        || prev == Some('!')
                    {
                        continue;
                    }
                    if next == Some('=') {
                        continue;
                    }
                }
                return Some(i);
            }
            _ => {}
        }
    }
    None
}

fn valid_var_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// Replace a bare `x` or `×` between numbers/parentheses with `*`, matching
/// the convenience Numi offers in prose like `25x(6+4)`.
fn normalize_multiplication(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    for i in 0..chars.len() {
        let c = chars[i];
        if c == '×' {
            out.push('*');
            continue;
        }
        if c == 'x' || c == 'X' {
            let prev = if i > 0 { Some(chars[i - 1]) } else { None };
            let next = chars.get(i + 1).copied();
            let prev_ok = prev
                .map(|p| p.is_ascii_digit() || p == ')' || p == ' ')
                .unwrap_or(false);
            let next_ok = next
                .map(|n| n.is_ascii_digit() || n == '(' || n == ' ')
                .unwrap_or(false);
            if prev_ok && next_ok && prev.map(|p| p != ' ').unwrap_or(false) {
                out.push('*');
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn strip_currency_codes(input: &str) -> String {
    let mut out = Vec::new();
    for word in input.split_whitespace() {
        let upper = word
            .trim_matches(|c: char| !c.is_alphabetic())
            .to_uppercase();
        if is_currency(&upper) && upper.len() == 3 {
            continue;
        }
        out.push(word);
    }
    out.join(" ")
}

pub fn evaluate_document(source: &str, precision: usize) -> DocumentEval {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut vars: HashMap<String, Value> = HashMap::new();
    let mut prev: Option<Value> = None;
    let mut results: Vec<LineEval> = Vec::with_capacity(lines.len());
    let mut group_values: Vec<Value> = Vec::new();

    for raw in lines {
        let raw_owned = raw.to_string();
        if raw.trim().is_empty() {
            results.push(LineEval::empty(raw));
            group_values.clear();
            continue;
        }

        let trimmed = raw.trim_start();
        if trimmed.starts_with('#') {
            let e = LineEval {
                source: raw_owned,
                result: None,
                value: None,
                kind: LineKind::Header,
                error: None,
            };
            results.push(e);
            continue;
        }
        if trimmed.starts_with("//") {
            let e = LineEval {
                source: raw_owned,
                result: None,
                value: None,
                kind: LineKind::Comment,
                error: None,
            };
            results.push(e);
            continue;
        }

        let (without_line_comment, _had_comment) = strip_comments(raw);
        let cleaned = remove_quoted(without_line_comment);
        let mut expr = cleaned.trim().to_string();
        let mut label: Option<String> = None;
        if let Some(colon) = find_top_level_char(&expr, ':') {
            let (before, after) = expr.split_at(colon);
            // A label is a word/phrase before the colon.  Avoid treating a
            // clock time or a URL as a label.
            if before.chars().any(|c| c.is_alphabetic()) && !after.trim_start().starts_with(':') {
                label = Some(before.trim().to_string());
                expr = after[1..].trim().to_string();
            }
        }
        let _ = label;
        // Sum, total, average and avg are tokens registered by the engine's
        // function table (NumiUI sub_43b6c).  The token can carry trailing
        // operations, as in the app's own sample: "sum in USD - 4%".
        let sum_line = split_sum_line(&expr);

        if let Some((is_avg, rest)) = sum_line {
            let mut value = sum_values(&group_values);
            if is_avg {
                if let Some(v) = value.as_mut() {
                    v.num /= group_values.len() as f64;
                }
            }
            let mut error = None;
            if let Some(v) = value.take() {
                match apply_trailing_ops(v, rest, &vars, prev.clone()) {
                    Ok(v) => value = Some(v),
                    Err(e) => error = Some(e),
                }
            }
            let e = LineEval {
                source: raw_owned,
                result: value.as_ref().map(|v| v.display(precision)),
                value,
                kind: if error.is_some() {
                    LineKind::Error
                } else if is_avg {
                    LineKind::Average
                } else {
                    LineKind::Sum
                },
                error,
            };
            results.push(e);
            continue;
        }

        // Assignment?  `x = 5`, and the documented word forms
        // `x equal 5` / `x is 5`.
        let mut assignment = None;
        if let Some(eq) = find_top_level_char(&expr, '=') {
            let (before, after) = expr.split_at(eq);
            let name = before.trim();
            if valid_var_name(name) {
                assignment = Some((name.to_string(), after[1..].trim().to_string()));
            }
        } else {
            let lower = expr.to_lowercase();
            for word in ["equal", "is"] {
                if let Some(pos) = find_word(&lower, word) {
                    let name = expr[..pos].trim();
                    if valid_var_name(name) {
                        let after = expr[pos + word.len()..].trim();
                        if !after.is_empty() {
                            assignment = Some((name.to_string(), after.to_string()));
                        }
                        break;
                    }
                }
            }
        }

        let source_text = if let Some((name, rhs)) = assignment.clone() {
            (name, rhs)
        } else {
            (String::new(), expr.clone())
        };

        let rhs = normalize_multiplication(&strip_currency_codes(&source_text.1));

        // Sentence forms such as "20% of what is 30" and
        // "200 as a percent of 50" are separate matchers in the original
        // (NumiUI sub_447d8), so try them before the ordinary expression
        // parser.
        let parsed = match eval_special_percent(&rhs, &vars, prev.clone()) {
            Some(result) => result,
            None => {
                let tokens = tokenize(&rhs);
                let mut parser = Parser::new(tokens, &vars, prev.clone());
                parser.parse_full()
            }
        };

        match parsed {
            Ok(value) => {
                let kind = if assignment.is_some() {
                    LineKind::Assignment
                } else {
                    LineKind::Expression
                };
                if let Some((name, _)) = &assignment {
                    vars.insert(name.clone(), value.clone());
                }
                let result = value.display(precision);
                let e = LineEval {
                    source: raw_owned,
                    result: Some(result),
                    value: Some(value.clone()),
                    kind,
                    error: None,
                };
                prev = Some(value.clone());
                group_values.push(value);
                results.push(e);
            }
            Err(err) => {
                results.push(LineEval {
                    source: raw_owned,
                    result: None,
                    value: None,
                    kind: LineKind::Error,
                    error: Some(err),
                });
            }
        }
    }

    let total = grand_total(&results);

    let mut variables: Vec<String> = vars.keys().cloned().collect();
    variables.sort();

    DocumentEval {
        lines: results,
        total,
        variables,
    }
}

fn sum_values(values: &[Value]) -> Option<Value> {
    if values.is_empty() {
        return None;
    }
    let target_unit = values.iter().rev().find_map(|v| v.unit.clone());
    let mut acc = Value {
        num: 0.0,
        unit: target_unit,
        min_fraction: 0,
    };
    for v in values {
        acc = add(acc, v.clone(), false).ok()?;
    }
    Some(acc)
}

/// Recognise a line that starts with the sum/avg token.  Numi's function
/// table (NumiUI sub_43b6c) registers "sum"/"total" and "average"/"avg";
/// the token may be followed by conversions or arithmetic.
fn split_sum_line(expr: &str) -> Option<(bool, &str)> {
    let trimmed = expr.trim();
    let end = trimmed
        .find(|c: char| c.is_whitespace())
        .unwrap_or(trimmed.len());
    let word = trimmed[..end].to_lowercase();
    let is_avg = match word.as_str() {
        "sum" | "total" => false,
        "average" | "avg" => true,
        _ => return None,
    };
    Some((is_avg, trimmed[end..].trim_start()))
}

/// Apply the part of a sum line after the sum/avg token to the accumulated
/// value.  Handles conversion targets and ordinary trailing arithmetic.
fn apply_trailing_ops(
    mut base: Value,
    rest: &str,
    vars: &HashMap<String, Value>,
    prev: Option<Value>,
) -> Result<Value, String> {
    let rest = rest.trim();
    if rest.is_empty() {
        return Ok(base);
    }
    let tokens = tokenize(rest);
    let mut idx = 0usize;
    if let Some(Token::Ident(first)) = tokens.first() {
        if is_conversion_word(&first.to_lowercase()) {
            idx = 1;
            let mut words = Vec::new();
            while let Some(Token::Ident(word)) = tokens.get(idx) {
                if is_operator_word(&word.to_lowercase()) {
                    break;
                }
                words.push(word.clone());
                idx += 1;
            }
            if !words.is_empty() {
                base = convert(base, &words.join(" "))?;
            }
        }
    }
    if idx >= tokens.len() {
        return Ok(base);
    }
    let remaining: Vec<Token> = tokens[idx..].to_vec();
    let mut parser = Parser::new(remaining, vars, prev);
    parser.parse_expr_tail(base)
}

fn grand_total(results: &[LineEval]) -> Option<Value> {
    let values: Vec<Value> = results
        .iter()
        .filter(|r| !matches!(r.kind, LineKind::Sum | LineKind::Average))
        .filter_map(|r| r.value.clone())
        .collect();
    sum_values(&values)
}

fn find_word(haystack: &str, needle: &str) -> Option<usize> {
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let before_ok = abs == 0
            || haystack[..abs]
                .chars()
                .next_back()
                .map(|c| !c.is_alphanumeric())
                .unwrap_or(true);
        let after = abs + needle.len();
        let after_ok = after >= haystack.len()
            || haystack[after..]
                .chars()
                .next()
                .map(|c| !c.is_alphanumeric())
                .unwrap_or(true);
        if before_ok && after_ok {
            return Some(abs);
        }
        start = abs + needle.len();
    }
    None
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn one(input: &str) -> String {
        one_p(input, 4)
    }

    fn one_p(input: &str, precision: usize) -> String {
        let d = evaluate_document(input, precision);
        d.lines[0].result.clone().unwrap_or_else(|| "error".into())
    }

    #[test]
    fn arithmetic() {
        assert_eq!(one("76.25+85+76+61+42"), "340.25");
        assert_eq!(one("2^10"), "1024");
        assert_eq!(one("0.1+0.2"), "0.3");
    }

    #[test]
    fn conversions() {
        assert_eq!(one("24mm in inches"), "0.9449 ″");
        assert_eq!(one("5 ft in cm"), "152.4 cm");
        assert_eq!(one("1 mile in km"), "1.6093 km");
        assert_eq!(one("100 C in F"), "212.00 °F");
        assert_eq!(one("1 kg in lb"), "2.2046 lb");
        assert_eq!(one("1 gallon in litres"), "3.7854 L");
    }

    #[test]
    fn variables_and_totals() {
        let d = evaluate_document("x = 5\n\ny = 2\nx+y", 4);
        assert_eq!(d.lines[0].result.as_deref(), Some("5"));
        assert_eq!(d.lines[3].result.as_deref(), Some("7"));
        assert_eq!(d.total.unwrap().display(4), "14");
    }

    #[test]
    fn attached_document_total_matches() {
        let d = evaluate_document(
            "76.25+85+76+61+42\n24mm in inches\nx = 5\n\ny = 2\nx+y\n",
            4,
        );
        assert_eq!(d.lines[1].result.as_deref(), Some("0.9449 ″"));
        assert_eq!(d.total.unwrap().display(4), "355.1949 ″");
    }

    #[test]
    fn sums_stop_at_blank_lines() {
        let d = evaluate_document("5\n6\nsum\n\n10\n20\nsum", 4);
        assert_eq!(d.lines[2].result.as_deref(), Some("11"));
        assert_eq!(d.lines[6].result.as_deref(), Some("30"));
    }

    #[test]
    fn percents() {
        // sub_447d8 / Percent.strings: the of/on/off forms print two decimals.
        assert_eq!(one("20% of 30"), "6.00");
        assert_eq!(one("200 - 10%"), "180");
        assert_eq!(one("6% off 40"), "37.60");
        assert_eq!(one("5% on 30"), "31.50");
        // Percent.strings adds "from" as a synonym for "of".
        assert_eq!(one("20% from 30"), "6.00");
        assert_eq!(one("20 percents of 30"), "6.00");
    }

    #[test]
    fn percent_sentence_forms() {
        // Reference engine at -p 4: 200 as a percent of 50 = 400 %,
        // 20 as a percent off 50 = 60.00 %, 20 as a percent on 50 = -60.00 %,
        // 20% of what is 30 = 150, 20% off what is 30 = 37.50,
        // 20% on what is 30 = 25.
        assert_eq!(one("200 as a percent of 50"), "400 %");
        assert_eq!(one("20 as a % of 50"), "40.00 %");
        assert_eq!(one("20 as a percent off 50"), "60.00 %");
        assert_eq!(one("20 as a percent decrease of 50"), "60.00 %");
        assert_eq!(one("20 as a percent on 50"), "-60.00 %");
        assert_eq!(one("20 as a percent increase of 50"), "-60.00 %");
        assert_eq!(one("20% of what is 30"), "150");
        assert_eq!(one("20% off what is 30"), "37.50");
        assert_eq!(one("20% on what is 30"), "25");
    }

    #[test]
    fn sum_line_can_carry_operations() {
        let d = evaluate_document("10\n20\nsum\n\n5\n6\nsum - 10%", 4);
        assert_eq!(d.lines[2].result.as_deref(), Some("30"));
        assert_eq!(d.lines[6].result.as_deref(), Some("9.9"));
    }

    #[test]
    fn two_word_multiply_and_divide() {
        assert_eq!(one("6 multiplied by 7"), "42");
        assert_eq!(one("42 divided by 6"), "7");
        assert_eq!(one("6 mult 7"), "42");
    }

    #[test]
    fn prose_and_adjacent_measurements() {
        assert_eq!(one("1 meter 20 cm"), "120 cm");
        // Adjacent parentheses do not multiply: the reference keeps 6.
        assert_eq!(one("6 (3)"), "6");
        assert_eq!(one("25x(6+4)"), "250");
        let d = evaluate_document("x equal 5\nx + 2", 4);
        assert_eq!(d.lines[0].result.as_deref(), Some("5"));
        assert_eq!(d.lines[1].result.as_deref(), Some("7"));
    }

    #[test]
    fn more_conversions() {
        assert_eq!(one("1 m in inches"), "39.3701 ″");
        assert_eq!(one("1 acre in m2"), "4046.86 m²");
        assert_eq!(one("1 GB in MB"), "1000 MB");
        assert_eq!(one("20 cu cm"), "20 cm³");
        assert_eq!(one("32 F in C"), "0.00 °C");
    }

    #[test]
    fn values_read_from_the_original_engine() {
        // NumiUI length/area/volume/time tables, read from the arm64 slice
        // with native_function_pseudocode and native_function_disassemble and
        // checked with the reference CLI at -p 9.
        assert_eq!(one_p("1 nautical mile in m", 9), "1853.184 m");
        assert_eq!(one_p("1 cable in m", 9), "185.3184 m");
        assert_eq!(one_p("1 acre in m2", 9), "4046.86 m²");
        assert_eq!(one_p("1 ping in m2", 9), "3.306 m²");
        assert_eq!(one_p("1 gallon in L", 9), "3.78541178 L");
        assert_eq!(one_p("1 cup in L", 9), "0.236588237 L");
        // The original's Time table multiplies the day counts by the week
        // factor: month = 30 weeks, year = 365 weeks.
        assert_eq!(one_p("1 month in days", 9), "210 day");
        assert_eq!(one_p("1 year in days", 9), "2555 day");
        assert_eq!(one_p("1 year in months", 9), "12.166666667 mon.");
    }

    #[test]
    fn sqrt_keeps_four_fixed_decimals() {
        // NumiUI 0x96c40 formatter callers: square roots use minFraction = 4.
        assert_eq!(one("sqrt 16"), "4.0000");
        assert_eq!(one("sqrt 2"), "1.4142");
        assert_eq!(one("2 + sqrt 16"), "6.0000");
        assert_eq!(one("sqrt 16 * 2"), "8.0000");
        assert_eq!(one("sqrt 16 in cm"), "4.0000 cm");
        // Cube roots are not given the same minimum.
        assert_eq!(one("cbrt 8"), "2");
    }

    #[test]
    fn case_sensitive_catalogue_symbols() {
        // Data.strings: byte byte,bytes,B / bit bit,bits,b
        assert_eq!(one("1 B in bits"), "8 b");
        assert_eq!(one("8 b in B"), "1 B");
        // Volume.strings: tablespoon T., teaspoon t.  The stored factors are
        // 0.0000147867648 and 0.00000492892159, so the ratio is 3.000000006.
        assert_eq!(one("1 T. in tsp"), "3.0000 tsp.");
        // Weight.strings: carat carat,carats,CD,ct
        assert_eq!(one("1 CD in g"), "0.2 g");
        // Data.strings + SIPrefixes.strings: bit `b`, byte `B`, kilo `k`,
        // mega `M`.  The symbol case decides the multiplier and base unit.
        assert_eq!(one("1 kb in bits"), "1000 b");
        assert_eq!(one("1 kB in bits"), "8000 b");
        assert_eq!(one("1 Mb in bytes"), "125000 B");
        assert_eq!(one("1 MB in bytes"), "1000000 B");
        assert_eq!(one("1 mb in bits"), "0.001 b");
        assert_eq!(one("1 Gb in bytes"), "125000000 B");
    }

    #[test]
    fn catalogue_variants_from_the_english_strings() {
        // Area.strings: ping,píng,pings,píngs.
        assert_eq!(one_p("1 píng in m²", 9), "3.306 m²");
        assert_eq!(one_p("1 píngs in m²", 9), "3.306 m²");
        // Volume.strings: c.i.,CI,cui,cu inch all name the cubic inch.
        assert_eq!(one_p("1 c.i. in L", 9), "0.016387064 L");
        assert_eq!(one_p("1 CI in L", 9), "0.016387064 L");
        assert_eq!(one_p("1 cui in L", 9), "0.016387064 L");
        assert_eq!(one_p("1 cu inch in L", 9), "0.016387064 L");
        // Volume.strings: cbcm variants cc,ccm.
        assert_eq!(one_p("1 cc in L", 9), "0.001 L");
        assert_eq!(one_p("1 ccm in L", 9), "0.001 L");
    }

    #[test]
    fn percent_arithmetic_operations() {
        // The PercentageAddition/Multiplication/Subtraction operations in
        // sub_447d8 are asymmetric.
        assert_eq!(one("20% * 2"), "40 %");
        assert_eq!(one("20% / 2"), "10 %");
        assert_eq!(one("2 * 20%"), "0.40");
        assert_eq!(one("30 * 20%"), "6.00");
        assert_eq!(one("20% + 30%"), "26 %");
        assert_eq!(one("20% - 5%"), "19 %");
        assert_eq!(one("50% * 50%"), "25.00 %");
        assert_eq!(one("20% + 30 cm"), "50 cm");
        assert_eq!(one("30 cm + 20%"), "36 cm");
        assert_eq!(one("6 / 20%"), "0.30");
    }

    #[test]
    fn power_is_left_associative_and_sign_binds_to_the_base() {
        // Reference engine: 2^3^2 = 64, -2^2 = 4, 2^-1 = 0.50.
        assert_eq!(one("2^3^2"), "64");
        assert_eq!(one("-2^2"), "4");
        assert_eq!(one("2^-1"), "0.50");
        assert_eq!(one("3^2^2"), "81");
    }

    #[test]
    fn decimal_scale_matches_the_reference() {
        // Decimal arithmetic keeps typed zeros and a division scale.
        assert_eq!(one("0.50"), "0.50");
        assert_eq!(one("2.50+1"), "3.50");
        assert_eq!(one("1.25*4"), "5.00");
        assert_eq!(one("1/2"), "0.50");
        assert_eq!(one("10/4"), "2.50");
        assert_eq!(one("1/8"), "0.125");
        assert_eq!(one("42/6"), "7");
        assert_eq!(one_p("1 m in inches", 9), "39.370078740 ″");
        assert_eq!(one_p("24mm in inches", 9), "0.944881890 ″");
    }

    #[test]
    fn volume_is_based_on_cubic_metres() {
        // Volume literals in sub_4c374 are m3: litre 0.001, cup 0.000236588237.
        assert_eq!(one("1 litre in m³"), "0.001 m³");
        assert_eq!(one("1 cubic inch in L"), "0.0164 L");
        assert_eq!(one_p("1 cubic inch in L", 9), "0.016387064 L");
        assert_eq!(one("1 mL in L"), "0.001 L");
        assert_eq!(one_p("1 tablespoon in mL", 9), "14.7867648 mL");
        assert_eq!(one_p("1 point in mm", 9), "0.35277777 mm");
    }

    #[test]
    fn sqrt_four_and_zero_are_exact() {
        assert_eq!(one("sqrt 4"), "2");
        assert_eq!(one("sqrt 0"), "0");
        assert_eq!(one("sqrt 9"), "3.0000");
        assert_eq!(one_p("sqrt 16", 9), "4.000000000");
    }
}

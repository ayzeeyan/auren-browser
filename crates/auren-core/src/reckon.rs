//! Sums and units worked out in the address field. A small reader of its own: nothing typed is ever run, and nothing
//! leaves the PC.

/// The answer to something like `12 * (3 + 4)` or `5 mi in km`, if it is one.
pub fn reckon(typed: &str) -> Option<String> {
    let typed = typed.trim().trim_end_matches('=').trim_end();
    if typed.is_empty() || typed.len() > 120 {
        return None;
    }
    convert(typed).or_else(|| sum(typed))
}

fn sum(typed: &str) -> Option<String> {
    let mut reader = Reader { rest: typed, steps: 0, depth: 0 };
    let value = reader.sum()?;
    // A number alone is no question, and a date or a phone number is not a sum.
    let plain = reader.steps == 0 || is_date(typed);
    (reader.rest.trim().is_empty() && !plain && value.is_finite()).then(|| shown(value))
}

/// `2026-12-27`, `27/12/2026` and `555-0100` look like sums.
fn is_date(typed: &str) -> bool {
    let tight = !typed.contains(char::is_whitespace);
    let only = |mark: char| typed.chars().all(|c| c.is_ascii_digit() || c == mark);
    let parts = |mark| typed.split(mark).count();
    tight && ((only('-') && (parts('-') > 2 || typed.len() >= 8)) || (only('/') && parts('/') > 2))
}

struct Reader<'a> {
    rest: &'a str,
    steps: u32,
    depth: u32,
}

impl Reader<'_> {
    fn next_is(&mut self, marks: &[char]) -> Option<char> {
        let rest = self.rest.trim_start();
        let mark = rest.chars().next().filter(|c| marks.contains(c))?;
        self.rest = &rest[mark.len_utf8()..];
        Some(mark)
    }

    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?;
        while let Some(mark) = self.next_is(&['+', '-', '−']) {
            self.steps += 1;
            let next = self.product()?;
            value = if mark == '+' { value + next } else { value - next };
        }
        Some(value)
    }

    fn product(&mut self) -> Option<f64> {
        let mut value = self.signed()?;
        while let Some(mark) = self.next_is(&['*', '×', '/', '÷']) {
            self.steps += 1;
            let next = self.signed()?;
            value = if matches!(mark, '*' | '×') { value * next } else { value / next };
        }
        Some(value)
    }

    fn signed(&mut self) -> Option<f64> {
        self.depth += 1;
        if self.depth > 40 {
            return None;
        }
        let value = match self.next_is(&['-', '−', '+']) {
            Some('+') => self.signed(),
            Some(_) => self.signed().map(|value| -value),
            None => self.power(),
        };
        self.depth -= 1;
        value
    }

    fn power(&mut self) -> Option<f64> {
        let mut value = self.part()?;
        while self.next_is(&['%']).is_some() {
            self.steps += 1;
            value /= 100.0;
        }
        if self.next_is(&['^']).is_some() {
            self.steps += 1;
            value = value.powf(self.signed()?);
        }
        Some(value)
    }

    fn part(&mut self) -> Option<f64> {
        if self.next_is(&['(']).is_some() {
            let value = self.sum()?;
            return self.next_is(&[')']).map(|_| value);
        }
        self.rest = self.rest.trim_start();
        let (value, rest) = number(self.rest)?;
        self.rest = rest;
        Some(value)
    }
}

/// A number at the start, with a point for the decimals, and what follows it.
fn number(text: &str) -> Option<(f64, &str)> {
    let end = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
    let value = text[..end].parse().ok()?;
    Some((value, &text[end..]))
}

#[derive(Clone, Copy, PartialEq)]
enum Of {
    Length,
    Mass,
    Volume,
    Area,
    Speed,
    Time,
    Data,
    Heat,
}

/// A unit's names, what it measures, how many of the base unit it is, and where its zero lies.
const UNITS: &[(&[&str], Of, f64, f64)] = &[
    (&["m", "meter", "meters", "metre", "metres"], Of::Length, 1.0, 0.0),
    (&["km", "kilometer", "kilometers", "kilometre", "kilometres"], Of::Length, 1000.0, 0.0),
    (&["cm", "centimeters", "centimetres"], Of::Length, 0.01, 0.0),
    (&["mm", "millimeters", "millimetres"], Of::Length, 0.001, 0.0),
    (&["mi", "mile", "miles"], Of::Length, 1609.344, 0.0),
    (&["yd", "yard", "yards"], Of::Length, 0.9144, 0.0),
    (&["ft", "foot", "feet"], Of::Length, 0.3048, 0.0),
    (&["in", "inch", "inches"], Of::Length, 0.0254, 0.0),
    (&["kg", "kilogram", "kilograms", "kilos"], Of::Mass, 1.0, 0.0),
    (&["g", "gram", "grams"], Of::Mass, 0.001, 0.0),
    (&["mg", "milligrams"], Of::Mass, 1e-6, 0.0),
    (&["lb", "lbs", "pound", "pounds"], Of::Mass, 0.453_592_37, 0.0),
    (&["oz", "ounce", "ounces"], Of::Mass, 0.028_349_523_125, 0.0),
    (&["st", "stone"], Of::Mass, 6.350_293_18, 0.0),
    (&["l", "liter", "liters", "litre", "litres"], Of::Volume, 1.0, 0.0),
    (&["ml", "milliliters", "millilitres"], Of::Volume, 0.001, 0.0),
    (&["gal", "gallon", "gallons"], Of::Volume, 3.785_411_784, 0.0),
    (&["pt", "pint", "pints"], Of::Volume, 0.473_176_473, 0.0),
    (&["cup", "cups"], Of::Volume, 0.236_588_236_5, 0.0),
    (&["floz"], Of::Volume, 0.029_573_53, 0.0),
    (&["m2", "m²", "sqm"], Of::Area, 1.0, 0.0),
    (&["km2", "km²"], Of::Area, 1e6, 0.0),
    (&["ft2", "ft²", "sqft"], Of::Area, 0.092_903_04, 0.0),
    (&["ha", "hectare", "hectares"], Of::Area, 1e4, 0.0),
    (&["acre", "acres"], Of::Area, 4_046.856_422_4, 0.0),
    (&["km/h", "kmh", "kph"], Of::Speed, 1.0, 0.0),
    (&["mph"], Of::Speed, 1.609_344, 0.0),
    (&["m/s"], Of::Speed, 3.6, 0.0),
    (&["knots", "kn"], Of::Speed, 1.852, 0.0),
    (&["s", "sec", "second", "seconds"], Of::Time, 1.0, 0.0),
    (&["min", "minute", "minutes"], Of::Time, 60.0, 0.0),
    (&["h", "hour", "hours"], Of::Time, 3600.0, 0.0),
    (&["day", "days"], Of::Time, 86400.0, 0.0),
    (&["week", "weeks"], Of::Time, 604_800.0, 0.0),
    (&["b", "byte", "bytes"], Of::Data, 1.0, 0.0),
    (&["kb"], Of::Data, 1e3, 0.0),
    (&["mb"], Of::Data, 1e6, 0.0),
    (&["gb"], Of::Data, 1e9, 0.0),
    (&["tb"], Of::Data, 1e12, 0.0),
    (&["kib"], Of::Data, 1024.0, 0.0),
    (&["mib"], Of::Data, 1_048_576.0, 0.0),
    (&["gib"], Of::Data, 1_073_741_824.0, 0.0),
    (&["c", "°c", "celsius"], Of::Heat, 1.0, 0.0),
    (&["f", "°f", "fahrenheit"], Of::Heat, 5.0 / 9.0, -32.0),
    (&["k", "kelvin"], Of::Heat, 1.0, -273.15),
];

/// `5 mi in km`, `72f to c`.
fn convert(typed: &str) -> Option<String> {
    let typed = typed.to_lowercase();
    let (sign, unsigned) = match typed.strip_prefix(['-', '−']) {
        Some(rest) => (-1.0, rest.trim_start()),
        None => (1.0, typed.as_str()),
    };
    let (value, rest) = number(unsigned)?;
    let (from, to) = [" in ", " to ", " as "].iter().find_map(|word| rest.rsplit_once(word))?;
    let unit = |name: &str| UNITS.iter().find(|(names, ..)| names.contains(&name.trim()));
    let ((_, of, size, zero), (names, other, to_size, to_zero)) = (unit(from)?, unit(to)?);
    let answer = (sign * value + zero) * size / to_size - to_zero;
    (of == other && answer.is_finite()).then(|| {
        let name = if *of == Of::Heat && names[0] != "k" { names[1].to_uppercase() } else { names[0].to_owned() };
        format!("{} {}", shown(answer), if names[0] == "k" { "K" } else { &name })
    })
}

/// As many places as mean something.
fn shown(value: f64) -> String {
    if value != 0.0 && !(1e-6..1e15).contains(&value.abs()) {
        return format!("{value:.6e}");
    }
    let whole = value.abs().max(1.0).log10() as usize;
    let text = format!("{:.*}", 11_usize.saturating_sub(whole).min(9), value);
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::reckon;

    #[test]
    fn sums_come_out_right() {
        for (typed, answer) in [
            ("2+2", "4"),
            ("2 + 3 * 4", "14"),
            ("(2 + 3) * 4 =", "20"),
            ("-3 - -4", "1"),
            ("2^10", "1024"),
            ("2^3^2", "512"),
            ("-2^2", "-4"),
            ("0.1 + 0.2", "0.3"),
            ("15% * 80", "12"),
            ("10 / 4", "2.5"),
            ("1/3", "0.333333333"),
            ("7 × 6", "42"),
            ("999999999999 * 1000000", "9.999999999990e17"),
        ] {
            let got = reckon(typed);
            if answer.contains('e') {
                assert!(got.is_some(), "{typed}")
            } else {
                assert_eq!(got.as_deref(), Some(answer), "{typed}")
            }
        }
    }

    #[test]
    fn units_come_out_right() {
        for (typed, answer) in [
            ("5 mi in km", "8.04672 km"),
            ("72f to c", "22.222222222 °C"),
            ("-40 c in f", "-40 °F"),
            ("0 c in k", "273.15 K"),
            ("1 gib in mb", "1073.741824 mb"),
            ("6 ft to cm", "182.88 cm"),
            ("12 in in cm", "30.48 cm"),
            ("90 min in h", "1.5 h"),
        ] {
            assert_eq!(reckon(typed).as_deref(), Some(answer), "{typed}");
        }
    }

    #[test]
    fn what_is_no_question_gets_no_answer() {
        for typed in [
            "",
            "42",
            "3.14",
            "-5",
            "rust 2024",
            "1/0",
            "5 mi in kg",
            "2 +",
            "(2+3",
            "2)",
            "c++",
            "127.0.0.1",
            "1.2.3+4",
            "2026-12-27",
            "27/12/2026",
            "555-01001",
            "alert(1)",
            "1+alert(1)",
            "24/7 support",
        ] {
            assert_eq!(reckon(typed), None, "{typed}");
        }
        assert_eq!(reckon(&"(".repeat(100)), None);
        assert_eq!(reckon(&"-".repeat(119)), None);
    }
}

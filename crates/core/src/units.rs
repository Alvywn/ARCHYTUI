//! Inline unit conversions in Quick Search.

#[derive(Clone, Copy, PartialEq)]
enum Dimension {
    Length,
    Mass,
    Temperature,
}

// The scale and offset convert a value to metres, grams, or degrees Celsius.
fn unit(symbol: &str) -> Option<(Dimension, f64, f64, &'static str)> {
    use Dimension::*;
    Some(match symbol {
        "mm" => (Length, 0.001, 0.0, "mm"),
        "cm" => (Length, 0.01, 0.0, "cm"),
        "m" => (Length, 1.0, 0.0, "m"),
        "km" => (Length, 1000.0, 0.0, "km"),
        "in" => (Length, 0.0254, 0.0, "in"),
        "ft" => (Length, 0.3048, 0.0, "ft"),
        "mi" => (Length, 1609.344, 0.0, "mi"),
        "g" => (Mass, 1.0, 0.0, "g"),
        "kg" => (Mass, 1000.0, 0.0, "kg"),
        "lb" => (Mass, 453.59237, 0.0, "lb"),
        "c" => (Temperature, 1.0, 0.0, "\u{b0}C"),
        "f" => (Temperature, 5.0 / 9.0, -32.0 * (5.0 / 9.0), "\u{b0}F"),
        _ => return None,
    })
}

pub fn convert(query: &str) -> Option<String> {
    let query = query.trim().to_ascii_lowercase();
    let mut parts = query.split_whitespace().rev();
    let target = parts.next()?.trim_start_matches('\u{b0}');
    if !matches!(parts.next()?, "ke" | "to") {
        return None;
    }
    let source = parts.next()?;
    let start = source.find(|c: char| c == '\u{b0}' || c.is_ascii_alphabetic())?;
    let value = if start == 0 {
        parts.next()?
    } else {
        &source[..start]
    };
    if parts.next().is_some() {
        return None;
    }
    let value: f64 = value.replace(',', ".").parse().ok()?;
    let (dimension, scale, offset, _) = unit(source[start..].trim_start_matches('\u{b0}'))?;
    let (other, target_scale, target_offset, label) = unit(target)?;
    if dimension != other {
        return None;
    }
    let result = (value * (scale / target_scale)) + (offset - target_offset) / target_scale;
    if !result.is_finite() {
        return None;
    }
    let number = if result != 0.0 && result.abs() < 1e-10 {
        format!("{result:.6e}")
    } else {
        crate::search::format_number(result)
    };
    Some(format!("{number} {label}"))
}

#[cfg(test)]
mod tests {
    use super::convert;

    #[test]
    fn converts_compact_or_spaced_bilingual_queries() {
        assert_eq!(convert("2,5km ke m").as_deref(), Some("2500 m"));
        assert_eq!(convert("1 lb to kg").as_deref(), Some("0.45359237 kg"));
        assert_eq!(convert("32\u{b0}F to C").as_deref(), Some("0 \u{b0}C"));
        assert_eq!(convert("-40 C KE F").as_deref(), Some("-40 \u{b0}F"));
    }

    #[test]
    fn ignores_incomplete_incompatible_and_ordinary_searches() {
        for query in [
            "1 km ke",
            "file to open",
            "1 kg ke cm",
            "NaN km ke m",
            "1 2km ke m",
        ] {
            assert_eq!(convert(query), None);
        }
    }
}

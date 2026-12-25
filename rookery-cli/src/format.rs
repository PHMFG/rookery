pub fn format_number(number: impl TryInto<u64>) -> String {
    let digits = number.try_into().unwrap_or(u64::MAX).to_string();
    let mut formatted = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            formatted.push(',');
        }
        formatted.push(digit);
    }
    formatted
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} bytes");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 999.95 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

pub fn pluralize(count: usize, one: &str, many: &str) -> String {
    let name = if count == 1 { one } else { many };
    format!("{} {name}", format_number(count))
}

pub fn table(rows: &[(&str, String)]) -> String {
    let width = rows
        .iter()
        .map(|(name, _)| name.chars().count())
        .max()
        .unwrap_or(0);
    rows.iter()
        .map(|(name, value)| {
            let padding = " ".repeat(width - name.chars().count());
            format!("  {name}{padding}  {value}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_use_a_comma_for_thousands_and_a_point_for_decimals() {
        assert_eq!(format_number(7_usize), "7");
        assert_eq!(format_number(1_000_usize), "1,000");
        assert_eq!(format_number(1_234_567_u64), "1,234,567");
        assert_eq!(format_bytes(999), "999 bytes");
        assert_eq!(format_bytes(1_500), "1.5 KB");
        assert_eq!(format_bytes(999_960), "1.0 MB");
        assert_eq!(format_bytes(12_340_000_000), "12.3 GB");
        assert_eq!(pluralize(1, "item", "items"), "1 item");
        assert_eq!(pluralize(2_000, "item", "items"), "2,000 items");
    }

    #[test]
    fn table_aligns_even_with_accents() {
        let rows = [("Mês", "1".to_owned()), ("Items", "2".to_owned())];
        assert_eq!(table(&rows), "  Mês    1\n  Items  2");
    }
}

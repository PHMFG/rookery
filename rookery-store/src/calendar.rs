use rusqlite::{Connection, OptionalExtension};

use crate::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Period {
    pub start: i64,
    pub end: i64,
}

pub fn format_day(milliseconds: i64) -> Result<String, Error> {
    let day = Connection::open_in_memory()?.query_row(
        "SELECT date(?1 / 1000, 'unixepoch', 'localtime')",
        [milliseconds],
        |row| row.get(0),
    )?;
    Ok(day)
}

impl Period {
    pub fn parse(written: &str) -> Result<Option<Self>, Error> {
        let (day, size) = match written {
            "today" => ("now".to_owned(), "+1 day"),
            "yesterday" => ("now-1".to_owned(), "+1 day"),
            _ => match written.len() {
                4 => (format!("{written}-01-01"), "+1 year"),
                7 => (format!("{written}-01"), "+1 month"),
                10 => (written.to_owned(), "+1 day"),
                _ => return Ok(None),
            },
        };
        let (base, offset) = match day.as_str() {
            "now" => ("date('now', 'localtime')", "+0 day"),
            "now-1" => ("date('now', 'localtime')", "-1 day"),
            _ => ("?1", "+0 day"),
        };
        let sql = format!(
            "SELECT unixepoch(dia, 'utc') * 1000, unixepoch(dia, '{size}', 'utc') * 1000 - 1
             FROM (SELECT date({base}, '{offset}') AS dia, ?1 AS escrito)
             WHERE dia IS NOT NULL AND (escrito = dia OR escrito LIKE 'now%')"
        );
        let period = Connection::open_in_memory()?
            .query_row(&sql, [&day], |row| {
                Ok(Self {
                    start: row.get(0)?,
                    end: row.get(1)?,
                })
            })
            .optional()?;
        Ok(period)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOUR: i64 = 60 * 60 * 1000;

    #[test]
    fn a_formatted_day_parses_back_to_the_same_day() {
        for day in ["2000-02-29", "2026-12-22", "2052-02-29", "2099-12-31"] {
            let period = Period::parse(day).unwrap().unwrap();
            assert_eq!(format_day(period.start).unwrap(), day);
            assert_eq!(format_day(period.end).unwrap(), day);
            assert_ne!(format_day(period.end + 1).unwrap(), day);
        }
    }

    #[test]
    fn a_month_and_a_year_span_from_the_first_to_the_last_day() {
        let february = Period::parse("2028-02").unwrap().unwrap();
        assert_eq!(format_day(february.end).unwrap(), "2028-02-29");
        let year = Period::parse("2026").unwrap().unwrap();
        assert_eq!(format_day(year.start).unwrap(), "2026-01-01");
        assert_eq!(format_day(year.end).unwrap(), "2026-12-31");
    }

    #[test]
    fn today_and_yesterday_meet() {
        let today = Period::parse("today").unwrap().unwrap();
        let yesterday = Period::parse("yesterday").unwrap().unwrap();
        assert_eq!(yesterday.end + 1, today.start);
        assert!((23 * HOUR..=25 * HOUR).contains(&(today.end - today.start + 1)));
    }

    #[test]
    fn a_nonexistent_date_does_not_become_another() {
        for written in [
            "2026-02-30",
            "2026-13",
            "abcd",
            "tomorrow",
            "hoje",
            "ontem",
            "22/12/2026",
            "",
        ] {
            assert_eq!(Period::parse(written).unwrap(), None, "{written}");
        }
    }
}

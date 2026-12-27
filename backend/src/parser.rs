//! Parser for GPS records in RINEX 2.x and 3.x navigation files.
//!
//! After the header, each GPS record is 8 lines of fixed-width columns. The
//! first line holds the PRN, the clock epoch and 3 numbers; the other seven hold
//! up to 4 numbers each. Numbers are 19 characters wide and often touch, so they
//! must be split by column, not by whitespace.
//!
//! Both versions store the same GPS numbers in the same order; only the columns
//! differ. RINEX 3 files can also mix in other satellite systems, whose records
//! are skipped.

use std::fmt;

const LINES_PER_RECORD: usize = 8;
const FIELD_WIDTH: usize = 19;
const SECONDS_PER_DAY: f64 = 86_400.0;
const SECONDS_PER_WEEK: f64 = 604_800.0;

/// Broadcast orbit parameters of one satellite. Angles are in radians.
#[derive(Debug, Clone, PartialEq)]
pub struct Ephemeris {
    pub prn: u32,
    /// Reference time, in seconds since the GPS epoch (1980-01-06).
    pub toe: f64,
    /// Reference time, in seconds of the GPS week.
    pub toe_of_week: f64,
    /// Square root of the semi-major axis [m^0.5].
    pub sqrt_a: f64,
    /// Eccentricity.
    pub e: f64,
    /// Mean anomaly at `toe`.
    pub m0: f64,
    /// Mean motion correction [rad/s].
    pub delta_n: f64,
    /// Longitude of the ascending node at the start of the GPS week.
    pub omega0: f64,
    /// Rate of right ascension [rad/s].
    pub omega_dot: f64,
    /// Inclination at `toe`.
    pub i0: f64,
    /// Rate of inclination [rad/s].
    pub i_dot: f64,
    /// Argument of perigee.
    pub omega: f64,
    /// Cosine and sine corrections to the argument of latitude [rad].
    pub cuc: f64,
    pub cus: f64,
    /// Cosine and sine corrections to the orbit radius [m].
    pub crc: f64,
    pub crs: f64,
    /// Cosine and sine corrections to the inclination [rad].
    pub cic: f64,
    pub cis: f64,
}

/// Why a file could not be parsed. `line` is 1-based.
#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    UnsupportedFormat(String),
    MissingEndOfHeader,
    InvalidRecord { line: usize, reason: String },
    NoRecords,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormat(reason) => write!(f, "{reason}"),
            Self::MissingEndOfHeader => write!(f, "END OF HEADER not found"),
            Self::InvalidRecord { line, reason } => write!(f, "line {line}: {reason}"),
            Self::NoRecords => write!(f, "no GPS satellite records found"),
        }
    }
}

impl std::error::Error for ParseError {}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Version {
    V2,
    V3,
}

/// A line of the file with its 1-based number.
type Line<'a> = (usize, &'a str);

/// Parse every GPS record in a RINEX 2.x or 3.x navigation file, in file order.
pub fn parse_rinex(text: &str) -> Result<Vec<Ephemeris>, ParseError> {
    let mut lines = text.lines().enumerate().map(|(i, line)| (i + 1, line));

    let (_, first) = lines
        .next()
        .ok_or_else(|| ParseError::UnsupportedFormat("file is empty".into()))?;
    let version = check_format(first)?;
    if !lines.any(|(_, line)| line.contains("END OF HEADER")) {
        return Err(ParseError::MissingEndOfHeader);
    }

    let body: Vec<Line> = lines.filter(|(_, line)| !line.trim().is_empty()).collect();
    let records: Vec<&[Line]> = match version {
        Version::V2 => body.chunks(LINES_PER_RECORD).collect(),
        Version::V3 => gps_records_v3(&body)?,
    };
    if records.is_empty() {
        return Err(ParseError::NoRecords);
    }
    records
        .into_iter()
        .map(|record| parse_record(version, record))
        .collect()
}

/// Split a RINEX 3 body into records and keep the GPS ones. The number of lines
/// depends on the satellite system, but only the first line of a record starts
/// with a letter; the others are indented.
fn gps_records_v3<'a, 'b>(body: &'b [Line<'a>]) -> Result<Vec<&'b [Line<'a>]>, ParseError> {
    if let Some((line, _)) = body.first().filter(|(_, text)| text.starts_with(' ')) {
        return Err(ParseError::InvalidRecord {
            line: *line,
            reason: "expected the first line of a record".into(),
        });
    }
    Ok(body
        .chunk_by(|_, (_, next)| next.starts_with(' '))
        .filter(|record| record[0].1.starts_with('G'))
        .collect())
}

fn check_format(first_line: &str) -> Result<Version, ParseError> {
    let version = first_line.get(..9).unwrap_or("").trim();
    let file_type = first_line.get(20..21).unwrap_or("");
    if !first_line.contains("RINEX VERSION / TYPE") {
        return Err(ParseError::UnsupportedFormat("not a RINEX file".into()));
    }
    match version.split_once('.') {
        Some(("2", _)) if file_type == "N" => Ok(Version::V2),
        Some(("3", _)) if file_type == "N" => Ok(Version::V3),
        _ => Err(ParseError::UnsupportedFormat(format!(
            "expected a RINEX 2.x or 3.x navigation file (type N), found version '{version}' type '{file_type}'"
        ))),
    }
}

fn parse_record(version: Version, record: &[Line]) -> Result<Ephemeris, ParseError> {
    let (first_line, epoch) = record[0];
    if record.len() != LINES_PER_RECORD {
        return Err(ParseError::InvalidRecord {
            line: first_line,
            reason: format!("record has {} of {LINES_PER_RECORD} lines", record.len()),
        });
    }

    let int = |name, start, width| column::<u32>(first_line, epoch, name, start, width);
    // Everything after the year sits `shift` columns further right in RINEX 3.
    let (prn, year, shift, indent) = match version {
        Version::V2 => {
            // Two-digit years: 80-99 are 1980-1999, 00-79 are 2000-2079.
            let year = int("year", 2, 3)?;
            let century = if year >= 80 { 1900 } else { 2000 };
            (int("PRN", 0, 2)?, century + year, 0, 3)
        }
        Version::V3 => (int("PRN", 1, 2)?, int("year", 3, 5)?, 3, 4),
    };
    let (month, day) = (int("month", 5 + shift, 3)?, int("day", 8 + shift, 3)?);
    let (hour, minute) = (int("hour", 11 + shift, 3)?, int("minute", 14 + shift, 3)?);
    if year < 1980
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
    {
        return Err(ParseError::InvalidRecord {
            line: first_line,
            reason: "invalid epoch".into(),
        });
    }

    // Orbit parameter `col` (0..4) of data line `row` (1..=7).
    let num = |name, row: usize, col: usize| {
        let (line, text) = record[row];
        column::<f64>(line, text, name, indent + col * FIELD_WIDTH, FIELD_WIDTH)
    };

    let toe_of_week = num("toe", 3, 0)?;
    let eph = Ephemeris {
        prn,
        toe: absolute_toe(toe_of_week, year, month, day, hour, minute),
        toe_of_week,
        crs: num("Crs", 1, 1)?,
        delta_n: num("delta n", 1, 2)?,
        m0: num("M0", 1, 3)?,
        cuc: num("Cuc", 2, 0)?,
        e: num("eccentricity", 2, 1)?,
        cus: num("Cus", 2, 2)?,
        sqrt_a: num("sqrt(A)", 2, 3)?,
        cic: num("Cic", 3, 1)?,
        omega0: num("OMEGA0", 3, 2)?,
        cis: num("Cis", 3, 3)?,
        i0: num("i0", 4, 0)?,
        crc: num("Crc", 4, 1)?,
        omega: num("omega", 4, 2)?,
        omega_dot: num("OMEGA DOT", 4, 3)?,
        i_dot: num("IDOT", 5, 0)?,
    };

    let invalid = |row: usize, reason: String| ParseError::InvalidRecord {
        line: record[row].0,
        reason,
    };
    if !(0.0..1.0).contains(&eph.e) {
        return Err(invalid(2, format!("eccentricity {} is not in 0..1", eph.e)));
    }
    if eph.sqrt_a <= 0.0 {
        return Err(invalid(
            2,
            format!("sqrt(A) {} is not positive", eph.sqrt_a),
        ));
    }
    if !(0.0..SECONDS_PER_WEEK).contains(&toe_of_week) {
        return Err(invalid(
            3,
            format!("toe {toe_of_week} is not within a GPS week"),
        ));
    }
    Ok(eph)
}

/// A numeric type that can be read from a RINEX column.
trait Field: Sized {
    fn read(text: &str) -> Option<Self>;
}

impl Field for u32 {
    fn read(text: &str) -> Option<Self> {
        text.parse().ok()
    }
}

impl Field for f64 {
    /// RINEX files written by Fortran use `D` for the exponent.
    fn read(text: &str) -> Option<Self> {
        let value: f64 = text.replace(['D', 'd'], "E").parse().ok()?;
        value.is_finite().then_some(value)
    }
}

fn column<T: Field>(
    line: usize,
    text: &str,
    name: &str,
    start: usize,
    width: usize,
) -> Result<T, ParseError> {
    // Trailing characters may be missing, but never the start of the column.
    let end = (start + width).min(text.len());
    text.get(start..end)
        .and_then(|raw| T::read(raw.trim()))
        .ok_or_else(|| ParseError::InvalidRecord {
            line,
            reason: format!("missing or invalid {name}"),
        })
}

/// Place a time of week in the GPS week that puts it closest to the record's
/// epoch. The two can fall on either side of a week boundary.
fn absolute_toe(toe_of_week: f64, year: u32, month: u32, day: u32, hour: u32, minute: u32) -> f64 {
    let days = f64::from(day_number(year, month, day) - day_number(1980, 1, 6));
    let epoch = days * SECONDS_PER_DAY + f64::from(hour * 3600 + minute * 60);
    let week = ((epoch - toe_of_week) / SECONDS_PER_WEEK).round();
    week * SECONDS_PER_WEEK + toe_of_week
}

/// Days on the Gregorian calendar, counted from an arbitrary fixed day.
fn day_number(year: u32, month: u32, day: u32) -> i32 {
    // Counting years from March puts the leap day at the end of the year.
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    (365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str =
        "     2.11           N: GPS NAV DATA                         RINEX VERSION / TYPE
                                                            END OF HEADER
";
    const RECORD: &str =
        " 2 21  2  6 14  0  0.0-5.740360356867D-04-3.979039320257D-12 0.000000000000D+00
    2.700000000000D+01-9.603125000000D+01 4.284107021682D-09 1.577322967570D+00
   -5.299225449562D-06 2.038364566397D-02 5.709007382393D-06 5.153614061356D+03
    5.688000000000D+05 1.247972249985D-07-1.517749789331D+00-5.122274160385D-07
    9.617022652967D-01 2.695625000000D+02-1.550337828536D+00-8.072836266034D-09
    2.892977646988D-11 1.000000000000D+00 2.143000000000D+03 0.000000000000D+00
    2.000000000000D+00 0.000000000000D+00-1.769512891769D-08 2.700000000000D+01
    5.616180000000D+05 4.000000000000D+00
";

    const HEADER_V3: &str =
        "     3.04           N: GNSS NAV DATA    M: MIXED            RINEX VERSION / TYPE
                                                            END OF HEADER
";
    /// The same record as `RECORD`.
    const RECORD_V3: &str =
        "G02 2021 02 06 14 00 00-5.740360356867D-04-3.979039320257D-12 0.000000000000D+00
     2.700000000000D+01-9.603125000000D+01 4.284107021682D-09 1.577322967570D+00
    -5.299225449562D-06 2.038364566397D-02 5.709007382393D-06 5.153614061356D+03
     5.688000000000D+05 1.247972249985D-07-1.517749789331D+00-5.122274160385D-07
     9.617022652967D-01 2.695625000000D+02-1.550337828536D+00-8.072836266034D-09
     2.892977646988D-11 1.000000000000D+00 2.143000000000D+03 0.000000000000D+00
     2.000000000000D+00 0.000000000000D+00-1.769512891769D-08 2.700000000000D+01
     5.616180000000D+05 4.000000000000D+00
";
    /// GLONASS records have 4 lines.
    const GLONASS_V3: &str =
        "R01 2021 02 06 14 15 00 1.000000000000D-05 0.000000000000D+00 5.670000000000D+05
     1.000000000000D+04 1.000000000000D+00 0.000000000000D+00 0.000000000000D+00
     1.000000000000D+04 1.000000000000D+00 0.000000000000D+00 1.000000000000D+00
     2.000000000000D+04 1.000000000000D+00 0.000000000000D+00 0.000000000000D+00
";

    #[test]
    fn rinex_3_gives_the_same_result_as_rinex_2() {
        let v2 = parse_rinex(&format!("{HEADER}{RECORD}")).unwrap();
        let v3 = parse_rinex(&format!("{HEADER_V3}{RECORD_V3}")).unwrap();
        assert_eq!(v2, v3);
    }

    #[test]
    fn skips_other_systems_in_rinex_3() {
        let text = format!("{HEADER_V3}{GLONASS_V3}{RECORD_V3}{GLONASS_V3}{RECORD_V3}");
        assert_eq!(parse_rinex(&text).unwrap().len(), 2);
        assert_eq!(
            parse_rinex(&format!("{HEADER_V3}{GLONASS_V3}")),
            Err(ParseError::NoRecords)
        );
    }

    #[test]
    fn reports_the_line_of_a_bad_rinex_3_record() {
        let truncated: String = RECORD_V3
            .lines()
            .take(5)
            .map(|l| format!("{l}\n"))
            .collect();
        let headless: String = RECORD_V3
            .lines()
            .skip(1)
            .map(|l| format!("{l}\n"))
            .collect();
        // The header is 2 lines and a GLONASS record is 4.
        for (body, bad_line) in [
            (format!("{GLONASS_V3}{truncated}{RECORD_V3}"), 7),
            (headless, 3),
            (
                RECORD_V3.replace("5.153614061356D+03", "5.15361406xxxxD+03"),
                5,
            ),
            (RECORD_V3.replace("G02 2021", "G02 0000"), 3),
        ] {
            match parse_rinex(&format!("{HEADER_V3}{body}")) {
                Err(ParseError::InvalidRecord { line, .. }) => assert_eq!(line, bad_line),
                other => panic!("expected InvalidRecord, got {other:?}"),
            }
        }
    }

    #[test]
    fn reads_every_field_from_its_column() {
        let parsed = parse_rinex(&format!("{HEADER}{RECORD}")).unwrap();
        let expected = Ephemeris {
            prn: 2,
            toe: 2143.0 * SECONDS_PER_WEEK + 568_800.0,
            toe_of_week: 568_800.0,
            sqrt_a: 5153.614061356,
            e: 0.02038364566397,
            m0: 1.577322967570,
            delta_n: 4.284107021682e-9,
            omega0: -1.517749789331,
            omega_dot: -8.072836266034e-9,
            i0: 0.9617022652967,
            i_dot: 2.892977646988e-11,
            omega: -1.550337828536,
            cuc: -5.299225449562e-6,
            cus: 5.709007382393e-6,
            crc: 269.5625,
            crs: -96.03125,
            cic: 1.247972249985e-7,
            cis: -5.122274160385e-7,
        };
        assert_eq!(parsed, [expected]);
    }

    #[test]
    fn accepts_crlf_and_trailing_blank_lines() {
        let text = format!("{HEADER}{RECORD}{RECORD}\n\n").replace('\n', "\r\n");
        assert_eq!(parse_rinex(&text).unwrap().len(), 2);
    }

    #[test]
    fn toe_after_a_week_boundary_belongs_to_the_next_week() {
        // Saturday 2021-02-06 23:59 is the last minute of GPS week 2143.
        assert_eq!(
            absolute_toe(0.0, 2021, 2, 6, 23, 59),
            2144.0 * SECONDS_PER_WEEK
        );
        assert_eq!(
            absolute_toe(604_784.0, 2021, 2, 7, 0, 0),
            2143.0 * SECONDS_PER_WEEK + 604_784.0
        );
    }

    #[test]
    fn rejects_other_formats() {
        for text in [
            "",
            "hello\n",
            "     3.03           O: OBSERVATION DATA M: MIXED            RINEX VERSION / TYPE\n",
            "     4.00           N: GNSS NAV DATA    G: GPS              RINEX VERSION / TYPE\n",
            "     2.11           G: GLONASS NAV DATA                     RINEX VERSION / TYPE\n",
        ] {
            assert!(
                matches!(parse_rinex(text), Err(ParseError::UnsupportedFormat(_))),
                "{text:?}"
            );
        }
    }

    #[test]
    fn rejects_missing_header_end_and_empty_body() {
        let version_line = HEADER.lines().next().unwrap();
        assert_eq!(
            parse_rinex(version_line),
            Err(ParseError::MissingEndOfHeader)
        );
        assert_eq!(parse_rinex(HEADER), Err(ParseError::NoRecords));
    }

    #[test]
    fn reports_the_line_of_a_bad_record() {
        let error_line = |text: String| match parse_rinex(&text) {
            Err(ParseError::InvalidRecord { line, .. }) => line,
            other => panic!("expected InvalidRecord, got {other:?}"),
        };
        // The header is 2 lines, so the record starts on line 3.
        let corrupt = RECORD.replace("5.153614061356D+03", "5.15361406xxxxD+03");
        assert_eq!(error_line(format!("{HEADER}{corrupt}")), 5);
        let not_ascii = RECORD.replace("5.153614061356D+03", "5.1536140613é6D+03");
        assert_eq!(error_line(format!("{HEADER}{not_ascii}")), 5);
        let truncated: String = RECORD.lines().take(5).map(|l| format!("{l}\n")).collect();
        assert_eq!(error_line(format!("{HEADER}{truncated}")), 3);
    }
}

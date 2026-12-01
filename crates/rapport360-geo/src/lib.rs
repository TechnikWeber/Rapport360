//! Geodesy for amateur radio: Maidenhead locators (2–10 characters),
//! great-circle distance, short- and long-path bearing and great-circle
//! paths for drawing contacts on a map.

use serde::{Deserialize, Serialize};

/// Mean earth radius (IUGG) in kilometres.
pub const EARTH_RADIUS_KM: f64 = 6371.0088;

/// A position in decimal degrees (north and east positive).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LatLon {
    pub lat: f64,
    pub lon: f64,
}

impl LatLon {
    pub const fn new(lat: f64, lon: f64) -> Self {
        Self { lat, lon }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LocatorError {
    #[error("a locator has 2, 4, 6, 8 or 10 characters, got {0}")]
    Length(usize),
    #[error("invalid character {ch:?} at position {pos}")]
    Character { pos: usize, ch: char },
}

/// The rectangle covered by a locator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Square {
    /// South-west corner.
    pub south_west: LatLon,
    pub height_deg: f64,
    pub width_deg: f64,
    /// Number of characters (2, 4, 6, 8 or 10).
    pub precision: usize,
}

impl Square {
    pub fn center(&self) -> LatLon {
        LatLon::new(
            self.south_west.lat + self.height_deg / 2.0,
            self.south_west.lon + self.width_deg / 2.0,
        )
    }

    /// True if the position lies in the square (half-open, with a tolerance of
    /// 1e-9° for floating-point rounding at the edges).
    pub fn contains(&self, p: LatLon) -> bool {
        const EPS: f64 = 1e-9;
        p.lat >= self.south_west.lat - EPS
            && p.lat < self.south_west.lat + self.height_deg - EPS / 2.0
            && p.lon >= self.south_west.lon - EPS
            && p.lon < self.south_west.lon + self.width_deg - EPS / 2.0
    }
}

/// Parses a Maidenhead locator (case-insensitive), e.g. `JO62`, `jn58td`, `JN58TD42`.
pub fn parse_locator(input: &str) -> Result<Square, LocatorError> {
    let loc: Vec<char> = input.trim().chars().collect();
    if !matches!(loc.len(), 2 | 4 | 6 | 8 | 10) {
        return Err(LocatorError::Length(loc.len()));
    }
    let mut lon = -180.0;
    let mut lat = -90.0;
    let mut width = 360.0;
    let mut height = 180.0;
    for pair in 0..loc.len() / 2 {
        let (divisions, kind) = match pair {
            0 => (18, Kind::Letter('R')),
            1 | 3 => (10, Kind::Digit),
            _ => (24, Kind::Letter('X')),
        };
        width /= f64::from(divisions);
        height /= f64::from(divisions);
        let x = value(loc[pair * 2], pair * 2, kind)?;
        let y = value(loc[pair * 2 + 1], pair * 2 + 1, kind)?;
        lon += f64::from(x) * width;
        lat += f64::from(y) * height;
    }
    Ok(Square {
        south_west: LatLon::new(lat, lon),
        height_deg: height,
        width_deg: width,
        precision: loc.len(),
    })
}

/// True if the input is a syntactically valid locator.
pub fn is_valid_locator(input: &str) -> bool {
    parse_locator(input).is_ok()
}

/// Locator for a position with `chars` characters (2, 4, 6, 8 or 10; clamped).
/// Letters are upper case in the first pair and lower case in later pairs (`JN58td`),
/// which is the common display convention; comparisons should be case-insensitive.
pub fn to_locator(p: LatLon, chars: usize) -> String {
    let chars = match chars {
        0..=2 => 2,
        3..=4 => 4,
        5..=6 => 6,
        7..=8 => 8,
        _ => 10,
    };
    let mut lon = (p.lon + 180.0).clamp(0.0, 360.0 - 1e-9);
    let mut lat = (p.lat + 90.0).clamp(0.0, 180.0 - 1e-9);
    let mut width = 360.0;
    let mut height = 180.0;
    let mut out = String::with_capacity(chars);
    for pair in 0..chars / 2 {
        let divisions: u32 = match pair {
            0 => 18,
            1 | 3 => 10,
            _ => 24,
        };
        width /= f64::from(divisions);
        height /= f64::from(divisions);
        // A small bias keeps points that lie exactly on a cell edge (e.g. 11.575° E)
        // in the upper cell despite floating-point rounding (cells are half-open).
        let x = ((lon / width + 1e-9).floor() as u32).min(divisions - 1);
        let y = ((lat / height + 1e-9).floor() as u32).min(divisions - 1);
        lon = (lon - f64::from(x) * width).max(0.0);
        lat = (lat - f64::from(y) * height).max(0.0);
        let base = match pair {
            0 => b'A',
            1 | 3 => b'0',
            _ => b'a',
        };
        out.push(char::from(base + x as u8));
        out.push(char::from(base + y as u8));
    }
    out
}

#[derive(Clone, Copy)]
enum Kind {
    Letter(char),
    Digit,
}

fn value(c: char, pos: usize, kind: Kind) -> Result<u32, LocatorError> {
    let err = || LocatorError::Character { pos, ch: c };
    match kind {
        Kind::Digit => c.to_digit(10).ok_or_else(err),
        Kind::Letter(max) => {
            let up = c.to_ascii_uppercase();
            if up.is_ascii_uppercase() && up <= max {
                Ok(u32::from(up) - u32::from('A'))
            } else {
                Err(err())
            }
        }
    }
}

/// Great-circle distance in kilometres (haversine on the mean earth sphere).
pub fn distance_km(a: LatLon, b: LatLon) -> f64 {
    let (la1, lo1, la2, lo2) = (
        a.lat.to_radians(),
        a.lon.to_radians(),
        b.lat.to_radians(),
        b.lon.to_radians(),
    );
    let h = ((la2 - la1) / 2.0).sin().powi(2)
        + la1.cos() * la2.cos() * ((lo2 - lo1) / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * h.sqrt().min(1.0).asin()
}

/// Long-path distance in kilometres.
pub fn long_path_km(a: LatLon, b: LatLon) -> f64 {
    2.0 * std::f64::consts::PI * EARTH_RADIUS_KM - distance_km(a, b)
}

/// Initial great-circle bearing from `a` to `b` in degrees (0 = north, clockwise).
pub fn bearing_deg(a: LatLon, b: LatLon) -> f64 {
    let (la1, lo1, la2, lo2) = (
        a.lat.to_radians(),
        a.lon.to_radians(),
        b.lat.to_radians(),
        b.lon.to_radians(),
    );
    let y = (lo2 - lo1).sin() * la2.cos();
    let x = la1.cos() * la2.sin() - la1.sin() * la2.cos() * (lo2 - lo1).cos();
    (y.atan2(x).to_degrees() + 360.0) % 360.0
}

/// Long-path bearing (opposite of the short-path bearing).
pub fn long_path_bearing_deg(a: LatLon, b: LatLon) -> f64 {
    (bearing_deg(a, b) + 180.0) % 360.0
}

/// `segments + 1` points along the great circle from `a` to `b`, for drawing paths.
pub fn great_circle_points(a: LatLon, b: LatLon, segments: usize) -> Vec<LatLon> {
    let segments = segments.max(1);
    let d = distance_km(a, b) / EARTH_RADIUS_KM;
    if d < 1e-12 {
        return vec![a; segments + 1];
    }
    let (la1, lo1, la2, lo2) = (
        a.lat.to_radians(),
        a.lon.to_radians(),
        b.lat.to_radians(),
        b.lon.to_radians(),
    );
    (0..=segments)
        .map(|i| {
            let f = i as f64 / segments as f64;
            let p = ((1.0 - f) * d).sin() / d.sin();
            let q = (f * d).sin() / d.sin();
            let x = p * la1.cos() * lo1.cos() + q * la2.cos() * lo2.cos();
            let y = p * la1.cos() * lo1.sin() + q * la2.cos() * lo2.sin();
            let z = p * la1.sin() + q * la2.sin();
            LatLon::new(
                z.atan2((x * x + y * y).sqrt()).to_degrees(),
                y.atan2(x).to_degrees(),
            )
        })
        .collect()
}

/// Compass point for a bearing in German or English abbreviation style
/// (16 points: N, NNO/NNE, NO/NE, …).
pub fn compass_point(bearing: f64, german: bool) -> &'static str {
    const EN: [&str; 16] = [
        "N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW",
        "NW", "NNW",
    ];
    const DE: [&str; 16] = [
        "N", "NNO", "NO", "ONO", "O", "OSO", "SO", "SSO", "S", "SSW", "SW", "WSW", "W", "WNW",
        "NW", "NNW",
    ];
    let idx = (((bearing % 360.0 + 360.0) % 360.0 + 11.25) / 22.5) as usize % 16;
    if german { DE[idx] } else { EN[idx] }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BERLIN: LatLon = LatLon::new(52.52, 13.405);
    const MUNICH: LatLon = LatLon::new(48.137, 11.575);
    const W1AW: LatLon = LatLon::new(41.714775, -72.72726);

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn locator_from_position() {
        assert_eq!(to_locator(W1AW, 6), "FN31pr");
        assert_eq!(to_locator(BERLIN, 6), "JO62qm");
        assert_eq!(to_locator(MUNICH, 4), "JN58");
        assert_eq!(to_locator(LatLon::new(90.0, 180.0), 6), "RR99xx");
        assert_eq!(to_locator(LatLon::new(-90.0, -180.0), 2), "AA");
    }

    #[test]
    fn parse_and_center() {
        let sq = parse_locator("jn58").unwrap();
        assert!(close(sq.center().lat, 48.5, 1e-9) && close(sq.center().lon, 11.0, 1e-9));
        let fn31 = parse_locator("FN31PR").unwrap().center();
        assert!(close(fn31.lat, 41.729_166_666, 1e-6) && close(fn31.lon, -72.708_333_333, 1e-6));
        let fine = parse_locator("JO62QM48").unwrap();
        assert_eq!(fine.precision, 8);
        assert!(fine.contains(fine.center()));
        assert!(parse_locator("JO62QM48ab").is_ok());
    }

    #[test]
    fn round_trip_contains_position() {
        for p in [
            BERLIN,
            MUNICH,
            W1AW,
            LatLon::new(-33.86, 151.21),
            LatLon::new(64.15, -21.94),
        ] {
            for chars in [2, 4, 6, 8, 10] {
                let sq = parse_locator(&to_locator(p, chars)).unwrap();
                assert!(sq.contains(p), "{p:?} {chars}");
            }
        }
    }

    #[test]
    fn rejects_invalid_locators() {
        assert_eq!(parse_locator("JO6"), Err(LocatorError::Length(3)));
        assert!(matches!(
            parse_locator("SZ00"),
            Err(LocatorError::Character { pos: 0, .. })
        ));
        assert!(matches!(
            parse_locator("JOA2"),
            Err(LocatorError::Character { pos: 2, .. })
        ));
        assert!(matches!(
            parse_locator("JO62ZZ"),
            Err(LocatorError::Character { pos: 4, .. })
        ));
        assert!(!is_valid_locator(""));
    }

    #[test]
    fn distance_and_bearing() {
        assert!(close(distance_km(BERLIN, MUNICH), 504.34, 0.05));
        assert!(close(bearing_deg(BERLIN, MUNICH), 195.63, 0.05));
        assert!(close(distance_km(MUNICH, W1AW), 6335.18, 0.1));
        assert!(close(bearing_deg(MUNICH, W1AW), 297.63, 0.05));
        assert!(close(long_path_bearing_deg(MUNICH, W1AW), 117.63, 0.05));
        assert!(close(
            distance_km(MUNICH, W1AW) + long_path_km(MUNICH, W1AW),
            40_030.2,
            0.5
        ));
        assert_eq!(distance_km(BERLIN, BERLIN), 0.0);
    }

    #[test]
    fn great_circle_path_ends_at_both_stations() {
        let pts = great_circle_points(MUNICH, W1AW, 32);
        assert_eq!(pts.len(), 33);
        assert!(close(pts[0].lat, MUNICH.lat, 1e-9) && close(pts[32].lon, W1AW.lon, 1e-9));
        // The path to North America goes north of the straight line on a flat map.
        assert!(pts[16].lat > 50.0);
    }

    #[test]
    fn compass_points() {
        assert_eq!(compass_point(0.0, true), "N");
        assert_eq!(compass_point(90.0, true), "O");
        assert_eq!(compass_point(297.6, false), "WNW");
        assert_eq!(compass_point(359.0, false), "N");
    }
}

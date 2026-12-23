//! Weather from Open-Meteo (free, no account), for the place picked in
//! Flakes Settings. Only its coordinates are sent, rounded to about 1 km.

use crate::config::{cache_dir, WeatherCfg};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Day { pub name: String, pub code: i32, pub hi: i32, pub lo: i32 }
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Hour { pub time: String, pub code: i32, pub day: bool, pub temp: i32 }

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Weather {
    /// what it was fetched for (place and unit)
    pub key: String,
    /// unix time
    pub at: i64,
    pub temp: i32,
    pub feels: i32,
    pub humidity: i32,
    pub wind: i32,
    pub code: i32,
    pub day: bool,
    pub sunrise: String,
    pub sunset: String,
    pub utc_offset: i64,
    pub days: Vec<Day>,
    /// from now on, every hour
    pub hours: Vec<Hour>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place { pub name: String, pub region: String, pub lat: f64, pub lon: f64 }

fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }

pub fn key(c: &WeatherCfg) -> String { format!("{:.2},{:.2},{}", c.lat, c.lon, if c.fahrenheit { "F" } else { "C" }) }

fn cache() -> std::path::PathBuf { cache_dir().join("weather.json") }

/// The last answer, if it is for this place (shown until a new one comes).
pub fn cached(c: &WeatherCfg) -> Option<Weather> {
    if c.place.is_empty() { return None; }
    let w: Weather = serde_json::from_str(&std::fs::read_to_string(cache()).ok()?).ok()?;
    // older than half a day says nothing about now
    (w.key == key(c) && now() - w.at < 12 * 3600).then_some(w)
}

pub fn fresh(w: &Weather) -> bool { now() - w.at < 25 * 60 }

/// The clock at the place, whatever this computer's time zone is.
pub fn local_time(w: &Weather, h24: bool) -> String {
    let m = (now() + w.utc_offset).rem_euclid(86400) / 60;
    clock(m / 60, m % 60, h24)
}

fn clock(h: i64, m: i64, h24: bool) -> String {
    if h24 { format!("{h:02}:{m:02}") } else { format!("{}:{m:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" }) }
}

/// "2026-12-24T07:12" in the chosen clock.
pub fn show_time(iso: &str, h24: bool) -> String {
    let t = iso.split('T').nth(1).unwrap_or("");
    match t.split_once(':') { Some((h, m)) => clock(h.parse().unwrap_or(0), m.parse().unwrap_or(0), h24), None => String::new() }
}

pub fn text(code: i32) -> &'static str {
    match code {
        0 => "Clear", 1 => "Mostly clear", 2 => "Partly cloudy", 3 => "Cloudy", 45 | 48 => "Fog",
        51..=57 => "Drizzle", 61 => "Light rain", 63 => "Rain", 65 => "Heavy rain", 66 | 67 => "Freezing rain",
        71 => "Light snow", 73 | 77 => "Snow", 75 => "Heavy snow", 80..=82 => "Showers", 85 | 86 => "Snow showers",
        95..=99 => "Thunderstorm", _ => "",
    }
}

/// Which drawing: 0 sun, 1 moon, 2 sun and cloud, 3 moon and cloud, 4 cloud,
/// 5 fog, 6 drizzle, 7 rain, 8 snow, 9 thunder.
pub fn icon(code: i32, day: bool) -> i32 {
    match code {
        0 | 1 => if day { 0 } else { 1 },
        2 => if day { 2 } else { 3 },
        45 | 48 => 5,
        51..=57 => 6,
        61..=67 | 80..=82 => 7,
        71..=77 | 85 | 86 => 8,
        95..=99 => 9,
        _ => 4,
    }
}

fn weekday(date: &str) -> &'static str {
    // Sakamoto's method; "2026-12-24"
    let v: Vec<i64> = date.split('-').filter_map(|x| x.parse().ok()).collect();
    let [mut y, m, d] = v[..] else { return "" };
    if !(1..=12).contains(&m) { return ""; }
    const T: [i64; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    if m < 3 { y -= 1; }
    ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][((y + y / 4 - y / 100 + y / 400 + T[(m - 1) as usize] + d).rem_euclid(7)) as usize]
}

pub fn parse(json: &str, key: String) -> Option<Weather> {
    let v: Value = serde_json::from_str(json).ok()?;
    let cur = &v["current"];
    let int = |x: &Value| x.as_f64().map(|f| f.round() as i32);
    let list = |g: &str, k: &str| v[g][k].as_array().cloned().unwrap_or_default();
    let now_iso = cur["time"].as_str()?.to_string();
    let (dt, dc, dh, dl) = (list("daily", "time"), list("daily", "weather_code"), list("daily", "temperature_2m_max"), list("daily", "temperature_2m_min"));
    let days = dt.iter().enumerate().filter_map(|(i, d)| Some(Day {
        name: if i == 0 { "Today".into() } else { weekday(d.as_str()?).into() },
        code: int(dc.get(i)?)?, hi: int(dh.get(i)?)?, lo: int(dl.get(i)?)?,
    })).collect();
    let (ht, hc, hv, hd) = (list("hourly", "time"), list("hourly", "weather_code"), list("hourly", "temperature_2m"), list("hourly", "is_day"));
    // ISO times sort like text; the hour we are in counts
    let from = now_iso.get(..13)?.to_string();
    let hours = ht.iter().enumerate().filter(|(_, t)| t.as_str().is_some_and(|t| t.get(..13) >= Some(from.as_str()))).take(8)
        .filter_map(|(i, t)| Some(Hour { time: t.as_str()?.into(), code: int(hc.get(i)?)?, temp: int(hv.get(i)?)?, day: hd.get(i).and_then(|x| x.as_i64()) != Some(0) })).collect();
    let first = |k: &str| list("daily", k).first().and_then(|x| x.as_str().map(String::from)).unwrap_or_default();
    Some(Weather {
        key, at: now(), temp: int(&cur["temperature_2m"])?, feels: int(&cur["apparent_temperature"]).unwrap_or(0),
        humidity: int(&cur["relative_humidity_2m"]).unwrap_or(0), wind: int(&cur["wind_speed_10m"]).unwrap_or(0),
        code: int(&cur["weather_code"]).unwrap_or(3), day: cur["is_day"].as_i64() != Some(0),
        sunrise: first("sunrise"), sunset: first("sunset"), utc_offset: v["utc_offset_seconds"].as_i64().unwrap_or(0), days, hours,
    })
}

fn get(url: &str) -> Option<String> { crate::sys::out("curl", &["-fsS", "--max-time", "10", "-A", "flakes-shell", url]) }

/// Asks Open-Meteo. Runs on a worker thread.
pub fn fetch(c: &WeatherCfg) -> Option<Weather> {
    if c.place.is_empty() { return None; }
    let unit = if c.fahrenheit { "&temperature_unit=fahrenheit&wind_speed_unit=mph" } else { "" };
    let url = format!("https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,apparent_temperature,relative_humidity_2m,is_day,weather_code,wind_speed_10m&hourly=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset&timezone=auto&forecast_days=6{unit}", c.lat, c.lon);
    let w = parse(&get(&url)?, key(c))?;
    if let Ok(s) = serde_json::to_string(&w) { let _ = std::fs::write(cache(), s); }
    Some(w)
}

/// Places with this name, for Settings.
pub fn search(name: &str) -> Vec<Place> {
    let q: String = name.trim().bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    if q.is_empty() { return vec![]; }
    places(&get(&format!("https://geocoding-api.open-meteo.com/v1/search?name={q}&count=6&language=en&format=json")).unwrap_or_default())
}

fn places(json: &str) -> Vec<Place> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    v["results"].as_array().map(|r| r.iter().filter_map(|p| {
        let region: Vec<&str> = ["admin1", "country"].iter().filter_map(|k| p[*k].as_str()).collect();
        Some(Place { name: p["name"].as_str()?.into(), region: region.join(", "), lat: p["latitude"].as_f64()?, lon: p["longitude"].as_f64()? })
    }).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = r#"{"utc_offset_seconds":3600,"current":{"time":"2026-12-24T09:15","temperature_2m":-2.6,"apparent_temperature":-7.1,"relative_humidity_2m":81,"is_day":1,"weather_code":73,"wind_speed_10m":12.4},
        "hourly":{"time":["2026-12-24T08:00","2026-12-24T09:00","2026-12-24T10:00"],"temperature_2m":[-3,-2.5,-1],"weather_code":[3,73,71],"is_day":[0,1,1]},
        "daily":{"time":["2026-12-24","2026-12-25"],"weather_code":[73,3],"temperature_2m_max":[0.4,2],"temperature_2m_min":[-5,-3.6],"sunrise":["2026-12-24T09:18","2026-12-25T09:18"],"sunset":["2026-12-24T15:14","2026-12-25T15:15"]}}"#;
    #[test]
    fn reads_the_answer() {
        let w = parse(SAMPLE, "k".into()).unwrap();
        assert_eq!((w.temp, w.feels, w.humidity, w.wind, w.code), (-3, -7, 81, 12, 73));
        assert_eq!(w.days[1], Day { name: "Fri".into(), code: 3, hi: 2, lo: -4 });
        assert_eq!((w.hours.len(), w.hours[0].time.as_str()), (2, "2026-12-24T09:00"));
        assert_eq!(show_time(&w.sunset, false), "3:14 PM");
        assert_eq!(show_time(&w.sunset, true), "15:14");
        assert!(parse("{}", String::new()).is_none() && parse("oops", String::new()).is_none());
    }
    #[test]
    fn small_things() {
        assert_eq!(weekday("2024-02-29"), "Thu");
        assert_eq!((icon(0, true), icon(0, false), icon(95, true)), (0, 1, 9));
        let p = places(r#"{"results":[{"name":"Oslo","admin1":"Oslo","country":"Norway","latitude":59.91,"longitude":10.75}]}"#);
        assert_eq!(p[0], Place { name: "Oslo".into(), region: "Oslo, Norway".into(), lat: 59.91, lon: 10.75 });
        assert!(places("").is_empty());
        // no place: nothing is asked
        assert!(fetch(&WeatherCfg::default()).is_none() && cached(&WeatherCfg::default()).is_none());
    }
}

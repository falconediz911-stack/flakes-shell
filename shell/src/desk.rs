//! Fills the desktop widgets. The shell and the preview in Flakes Settings
//! both use this (each has its own copy of the Slint types).

use crate::config::{Config, Widget, WidgetsCfg};
use crate::sys::strftime;
use crate::theme::Rgb;
use crate::weather::{self, Weather};
use crate::{CalDay, DeskData, WeatherDay, WeatherHour, WidgetItem};
use slint::{Model, ModelRc, SharedString, VecModel};

fn s(x: impl AsRef<str>) -> SharedString { SharedString::from(x.as_ref()) }
fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> { ModelRc::new(VecModel::from(v)) }

fn item(w: &Widget) -> WidgetItem {
    let own = Rgb::hex(&w.color);
    WidgetItem {
        kind: s(&w.kind), style: s(w.style()), x: w.x.clamp(0.0, 1.0), y: w.y.clamp(0.0, 1.0), size: w.size.clamp(0.4, 3.0),
        ink: s(if own.is_some() { "own" } else { &w.color }),
        tint: own.map(|c| c.color()).unwrap_or_default(), tint2: Default::default(),
        back: s(&w.back), seconds: w.seconds, date: w.date, greeting: w.greeting,
    }
}

pub fn items(c: &WidgetsCfg) -> Vec<WidgetItem> { c.items.iter().filter(|w| w.on).map(item).collect() }

/// Changes only the rows that changed, so the widgets stay where they are.
pub fn sync<T: Clone + PartialEq + 'static>(m: &VecModel<T>, new: Vec<T>) {
    if m.row_count() != new.len() { m.set_vec(new); return; }
    for (i, n) in new.into_iter().enumerate() { if m.row_data(i).as_ref() != Some(&n) { m.set_row_data(i, n); } }
}

pub fn greeting(name: &str) -> String {
    let g = match strftime("%H").parse().unwrap_or(12) { 5..=11 => "Good morning", 12..=17 => "Good afternoon", 18..=22 => "Good evening", _ => "Good night" };
    if name.is_empty() { g.into() } else { format!("{g}, {name}") }
}

/// The days of this month, Monday first (0 = an empty place before the 1st).
fn month(first_weekday: u32, days: u32) -> Vec<u32> {
    (0..first_weekday).map(|_| 0).chain(1..=days).collect()
}

fn days_in(y: i32, m: u32) -> u32 {
    match m { 4 | 6 | 9 | 11 => 30, 2 => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 }, _ => 31 }
}

/// The clock and the date. Values that stay the same cost nothing.
pub fn set_time(d: &DeskData<'_>, cfg: &Config, name: &str) {
    let h24 = cfg.bar.clock24;
    let (h, m, sec): (f32, f32, f32) = (strftime("%H").parse().unwrap_or(0.0), strftime("%M").parse().unwrap_or(0.0), strftime("%S").parse().unwrap_or(0.0));
    let time = if h24 { strftime("%H:%M") } else { strftime("%-I:%M") };
    d.set_hour(s(if h24 { strftime("%H") } else { strftime("%I") }));
    d.set_minute(s(strftime("%M")));
    let clock = cfg.widgets.get("clock");
    if clock.seconds { d.set_seconds(s(strftime("%S"))); d.set_s(sec); }
    d.set_h(h % 12.0 + m / 60.0);
    d.set_m(m);
    d.set_date(s(strftime("%A, %-d %B")));
    d.set_weekday(s(strftime("%A")));
    d.set_month(s(strftime("%B")));
    d.set_greeting(s(greeting(name)));
    if d.get_time() != time.as_str() || d.get_tall().is_empty() || d.get_tall_h() != tall_h(&clock) {
        let (p, w) = crate::digits::tall(&time, tall_h(&clock), 27.0);
        d.set_tall(s(p));
        d.set_tall_w(w);
        d.set_tall_h(tall_h(&clock));
        d.set_tall_s(27.0);
        d.set_time(s(&time));
    }
    let day = strftime("%-d");
    if d.get_day() != day.as_str() || d.get_calendar().row_count() == 0 {
        // %u: 1 = Monday
        let (wd, today): (i32, i32) = (strftime("%u").parse().unwrap_or(1), day.parse().unwrap_or(1));
        let first = (wd - 1 - (today - 1)).rem_euclid(7) as u32;
        let n = days_in(strftime("%Y").parse().unwrap_or(2026), strftime("%m").parse().unwrap_or(1));
        d.set_calendar(model(month(first, n).into_iter().map(|x| CalDay { text: if x == 0 { s("") } else { s(x.to_string()) }, today: x as i32 == today }).collect()));
        d.set_day(s(&day));
    }
}

fn tall_h(w: &Widget) -> f32 { 150.0 * w.stretch.clamp(1.0, 4.0) }

pub fn set_weather(d: &DeskData<'_>, cfg: &Config, w: Option<&Weather>) {
    let c = &cfg.weather;
    let h24 = cfg.bar.clock24;
    d.set_has_place(!c.place.is_empty());
    d.set_place(s(&c.place));
    d.set_region(s(&c.region));
    d.set_coords(s(format!("{:.2}° {}, {:.2}° {}", c.lat.abs(), if c.lat < 0.0 { "S" } else { "N" }, c.lon.abs(), if c.lon < 0.0 { "W" } else { "E" })));
    d.set_has_weather(w.is_some());
    let Some(w) = w else { return };
    d.set_place_time(s(weather::local_time(w, h24)));
    d.set_temp(w.temp);
    d.set_feels(w.feels);
    d.set_humidity(w.humidity);
    d.set_wind(s(format!("{} {}", w.wind, if c.fahrenheit { "mph" } else { "km/h" })));
    d.set_sky(s(weather::text(w.code)));
    d.set_sky_icon(weather::icon(w.code, w.day));
    d.set_sunrise(s(weather::show_time(&w.sunrise, h24)));
    d.set_sunset(s(weather::show_time(&w.sunset, h24)));
    d.set_days(model(w.days.iter().take(5).map(|x| WeatherDay { name: s(&x.name), icon: weather::icon(x.code, true), hi: x.hi, lo: x.lo }).collect()));
    d.set_hours(model(w.hours.iter().take(7).map(|x| WeatherHour {
        time: s(if h24 { weather::show_time(&x.time, true) } else { weather::show_time(&x.time, false).replace(":00", "") }),
        icon: weather::icon(x.code, x.day), temp: x.temp,
    }).collect()));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calendar() {
        // December 2026 starts on a Tuesday
        let m = month(1, days_in(2026, 12));
        assert_eq!((m[0], m[1], m.len()), (0, 1, 32));
        assert_eq!((days_in(2024, 2), days_in(2026, 2), days_in(2000, 2), days_in(1900, 2)), (29, 28, 29, 28));
    }
    #[test]
    fn colours() {
        let mut w = Widget::new("clock");
        assert_eq!((item(&w).ink.as_str(), item(&w).style.as_str()), ("", "big"));
        w.color = "#ff0000".into();
        assert_eq!((item(&w).ink.as_str(), item(&w).tint.red()), ("own", 255));
    }
}

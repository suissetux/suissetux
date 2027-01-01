// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Wetter von Open-Meteo (frei für nicht kommerziellen Gebrauch, Nennung nötig). Hier nur Adressen und Auswertung, kein Netz.
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ort { pub name: String, #[serde(default)] pub gegend: String, pub breite: f64, pub laenge: f64 }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tag { pub datum: NaiveDate, pub code: u32, pub hoch: f64, pub tief: f64 }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lage { pub jetzt: f64, pub jetzt_code: u32, #[serde(default = "ja")] pub tag: bool, pub tage: Vec<Tag>, pub stand: i64 }

fn ja() -> bool { true }

fn kodiert(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
pub fn adresse_ort(wort: &str, sprache: &str) -> String { format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=100&format=json&language={sprache}", kodiert(wort)) }
/// Koordinaten nur auf rund einen Kilometer genau
pub fn adresse_wetter(o: &Ort, tage: u32) -> String {
    format!("https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}&current=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days={}", o.breite, o.laenge, tage.clamp(1, 8) + 1)
}
/// Treffer zu einem Ortsnamen, höchstens acht; bis zu drei im eigenen Land (z. B. „CH“) zuerst, sonst nach Grösse, wie der Dienst sie liefert
pub fn orte(j: &Value, land: &str) -> Vec<Ort> {
    let s = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string(); let mut v: Vec<&Value> = j["results"].as_array().into_iter().flatten().collect(); let mut n = 0; v.sort_by_cached_key(|v| if !land.is_empty() && v["country_code"].as_str().is_some_and(|c| c.eq_ignore_ascii_case(land)) && n < 3 { n += 1; 0 } else { 1 });
    v.into_iter().filter_map(|v| Some(Ort {
        name: s(v, "name"), gegend: [s(v, "admin1"), s(v, "country")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "),
        breite: v["latitude"].as_f64()?, laenge: v["longitude"].as_f64()? })).take(8).collect()
}
pub fn lage(j: &Value, stand: i64) -> Option<Lage> {
    let d = &j["daily"];
    let z = |k: &str, i: usize| d[k][i].as_f64();
    let tage: Vec<Tag> = d["time"].as_array()?.iter().enumerate().filter_map(|(i, t)| Some(Tag {
        datum: t.as_str()?.parse().ok()?, code: z("weather_code", i)? as u32, hoch: z("temperature_2m_max", i)?, tief: z("temperature_2m_min", i)? })).collect();
    // Ohne einen einzigen Tag gibt es nichts anzuzeigen
    let erster = tage.first()?.clone();
    Some(Lage { jetzt: j["current"]["temperature_2m"].as_f64().unwrap_or(erster.hoch), jetzt_code: j["current"]["weather_code"].as_u64().unwrap_or(erster.code as u64) as u32, tag: j["current"]["is_day"].as_f64() != Some(0.0), tage, stand })
}
/// Wettercode der WMO: Bildname und Text
pub fn art(code: u32) -> (&'static str, &'static str) {
    match code {
        0 => ("wetter-sonne", "Klar"), 1 => ("wetter-heiter", "Meist klar"), 2 => ("wetter-heiter", "Teilweise bewölkt"), 3 => ("wetter-wolke", "Bedeckt"), 45 | 48 => ("wetter-wolke", "Nebel"),
        51..=57 => ("wetter-regen", "Nieselregen"), 61..=65 => ("wetter-regen", "Regen"), 66 | 67 => ("wetter-regen", "Gefrierender Regen"), 71..=75 => ("wetter-schnee", "Schneefall"), 77 => ("wetter-schnee", "Schneegriesel"),
        80..=82 => ("wetter-regen", "Regenschauer"), 85 | 86 => ("wetter-schnee", "Schneeschauer"), 95 => ("wetter-gewitter", "Gewitter"), 96..=99 => ("wetter-gewitter", "Gewitter mit Hagel"), _ => ("wetter-wolke", "Bedeckt"),
    }
}
/// Bild für jetzt: nachts Mond statt Sonne
pub fn bild(code: u32, tag: bool) -> &'static str { match (art(code).0, tag) { ("wetter-sonne", false) => "wetter-nacht", ("wetter-heiter", false) => "wetter-nacht-heiter", (b, _) => b } }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn wertet_aus() {
        let j = serde_json::json!({"current":{"temperature_2m":3.4,"weather_code":0,"is_day":0},"daily":{"time":["2026-12-27","2026-12-28"],"weather_code":[2,71],"temperature_2m_max":[3.0,1.0],"temperature_2m_min":[-1.0,null]}});
        let l = lage(&j, 5).unwrap();
        assert_eq!((l.tage.len(), l.jetzt, l.tage[0].tief), (1, 3.4, -1.0)); assert_eq!(bild(l.jetzt_code, l.tag), "wetter-nacht"); let ohne: Lage = serde_json::from_str(r#"{"jetzt":1.0,"jetzt_code":0,"tage":[],"stand":0}"#).unwrap(); assert!(ohne.tag);
        assert!(lage(&serde_json::json!({"error":true}), 0).is_none());
        // Leere oder lückenhafte Antworten des Dienstes
        assert!(lage(&serde_json::json!({"daily":{"time":[]}}), 0).is_none()); assert!(lage(&serde_json::json!({"daily":{"time":["2026-12-27"],"weather_code":[null],"temperature_2m_max":[null],"temperature_2m_min":[null]}}), 0).is_none());
    }
    #[test] fn ort_adresse() {
        assert!(adresse_ort("Zürich & Co", "de").contains("name=Z%C3%BCrich%20%26%20Co&"));
        assert!(adresse_wetter(&Ort { breite: 47.36667, laenge: 8.55, ..Default::default() }, 8).contains("latitude=47.37&")); assert!(adresse_wetter(&Ort::default(), 99).ends_with("forecast_days=9"));
        assert_eq!(orte(&serde_json::json!({"results":[{"name":"Bern","admin1":"Bern","country":"Schweiz","latitude":46.9,"longitude":7.4}]}), "")[0].gegend, "Bern, Schweiz");
        let j = serde_json::json!({"results":[{"name":"Winnipeg","country_code":"CA","latitude":1.0,"longitude":1.0},{"name":"Windsor","country_code":"CA","latitude":1.0,"longitude":1.0},{"name":"Winterthur","country_code":"CH","latitude":1.0,"longitude":1.0}]}); assert_eq!(orte(&j, "CH").iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["Winterthur", "Winnipeg", "Windsor"]);
    }
}

// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Lesende Anfragen über D-Bus. Jede hat ein Zeitlimit; fehlt ein Dienst, gibt es einfach keine Antwort.
use dienst::{Bestueckung, Verbrauch};
use std::{collections::HashMap, time::Duration};
use zbus::{blocking::{Connection, connection::Builder}, zvariant::{OwnedObjectPath, OwnedValue, Value}};

pub type Angaben = HashMap<String, OwnedValue>;
pub type Objekte = HashMap<String, HashMap<String, Angaben>>;
#[derive(Clone)]
pub struct Bus(Connection);
impl Bus {
    pub fn system() -> Option<Self> { Self::bauen(Builder::system(), 8) }
    pub fn sitzung() -> Option<Self> { Self::bauen(Builder::session(), 4) }
    fn bauen(b: zbus::Result<Builder<'_>>, sek: u64) -> Option<Self> { b.ok()?.method_timeout(Duration::from_secs(sek)).build().ok().map(Self) }
    /// Läuft der Dienst schon? Gestartet wird er dadurch nicht.
    pub fn laeuft(&self, name: &str) -> bool { self.0.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &(name,)).ok().and_then(|r| r.body().deserialize::<bool>().ok()).unwrap_or(false) }
    pub fn objekte(&self, dienst: &str, pfad: &str) -> Option<Objekte> {
        if !self.laeuft(dienst) { return None } let r = self.0.call_method(Some(dienst), pfad, Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &()).ok()?;
        Some(r.body().deserialize::<HashMap<OwnedObjectPath, HashMap<String, Angaben>>>().ok()?.into_iter().map(|(p, v)| (p.to_string(), v)).collect())
    }
    /// Text einer Methode ohne Angaben
    pub fn text(&self, dienst: &str, pfad: &str, schnittstelle: &str, methode: &str) -> Option<String> { if !self.laeuft(dienst) { return None } self.0.call_method(Some(dienst), pfad, Some(schnittstelle), methode, &()).ok()?.body().deserialize().ok() }
    /// fwupd darf für die Seite „Firmware“ starten, es beendet sich danach selbst
    pub fn fwupd_geraete(&self) -> Option<Vec<Angaben>> { self.0.call_method(Some("org.freedesktop.fwupd"), "/", Some("org.freedesktop.fwupd"), "GetDevices", &()).ok()?.body().deserialize().ok() }
    /// `Ok`: neuste angebotene Fassung; `Err(true)`: fwupd bestätigt, dass nichts Neueres da ist
    pub fn fwupd_neuer(&self, id: &str) -> Result<String, bool> {
        match self.0.call_method(Some("org.freedesktop.fwupd"), "/", Some("org.freedesktop.fwupd"), "GetUpgrades", &(id,)) {
            Ok(r) => r.body().deserialize::<Vec<Angaben>>().ok().and_then(|v| text(v.first()?, "Version")).ok_or(false),
            Err(zbus::Error::MethodError(n, _, _)) => Err(n.as_str() == "org.freedesktop.fwupd.NothingToDo"), Err(_) => Err(false),
        }
    }
    pub fn module(&self) -> Option<Bestueckung> { self.0.call_method(Some(dienst::BUS), dienst::PFAD, Some(dienst::SCHNITTSTELLE), "Speichermodule", &()).ok()?.body().deserialize().ok() }
    pub fn verbrauch(&self) -> Option<Verbrauch> { self.0.call_method(Some(dienst::BUS), dienst::PFAD, Some(dienst::SCHNITTSTELLE), "Verbrauch", &()).ok()?.body().deserialize().ok() }
    /// Eine einzelne Eigenschaft. `Err(true)`: Das Objekt oder die Eigenschaft gibt es nicht; `Err(false)`: keine Antwort
    pub fn eigenschaft(&self, dienst: &str, pfad: &str, schnittstelle: &str, name: &str) -> Result<OwnedValue, bool> {
        const FEHLT: [&str; 5] = ["InvalidArgs", "UnknownInterface", "UnknownMethod", "UnknownObject", "UnknownProperty"];
        match self.0.call_method(Some(dienst), pfad, Some("org.freedesktop.DBus.Properties"), "Get", &(schnittstelle, name)) { Ok(r) => r.body().deserialize().map_err(|_| false), Err(zbus::Error::MethodError(n, _, _)) => Err(n.as_str().strip_prefix("org.freedesktop.DBus.Error.").is_some_and(|n| FEHLT.contains(&n))), Err(_) => Err(false) }
    }
    /// Gesundheitswerte, die UDisks2 schon gelesen hat. Das Laufwerk selbst wird dabei nicht gefragt.
    /// `Err(true)`: für dieses Laufwerk abgelehnt; `Err(false)`: Der Dienst antwortet nicht.
    fn smart<T: for<'d> zbus::zvariant::DynamicDeserialize<'d>>(&self, laufwerk: &str, schnittstelle: &str) -> Result<T, bool> { self.0.call_method(Some("org.freedesktop.UDisks2"), laufwerk, Some(schnittstelle), "SmartGetAttributes", &(HashMap::<&str, Value>::new(),)).map_err(|e| matches!(e, zbus::Error::MethodError(..)))?.body().deserialize().map_err(|_| true) }
    pub fn smart_nvme(&self, laufwerk: &str) -> Result<Angaben, bool> { self.smart(laufwerk, "org.freedesktop.UDisks2.NVMe.Controller") }
    pub fn smart_ata(&self, laufwerk: &str) -> Result<Vec<crate::smart::Zeile>, bool> { self.smart(laufwerk, "org.freedesktop.UDisks2.Drive.Ata") }
    pub fn verbindung(&self) -> &Connection { &self.0 }
}
pub fn text(a: &Angaben, k: &str) -> Option<String> { match &**a.get(k)? { Value::Str(s) => Some(s.to_string()), _ => None } }
pub fn ja(a: &Angaben, k: &str) -> Option<bool> { match &**a.get(k)? { Value::Bool(b) => Some(*b), _ => None } }
pub fn zahl(a: &Angaben, k: &str) -> Option<u64> { Some(match &**a.get(k)? { Value::U8(z) => *z as u64, Value::U16(z) => *z as u64, Value::U32(z) => *z as u64, Value::U64(z) => *z, Value::I16(z) => (*z).max(0) as u64, Value::I32(z) => (*z).max(0) as u64, Value::I64(z) => (*z).max(0) as u64, _ => return None }) }
/// Verweis auf ein anderes Objekt; „/“ heisst: keines
pub fn pfad(a: &Angaben, k: &str) -> Option<String> { match &**a.get(k)? { Value::ObjectPath(p) if p.as_str() != "/" => Some(p.to_string()), _ => None } }
/// Liste von Tabellen, etwa die Adressen einer Verbindung
pub fn tabellen(a: &Angaben, k: &str) -> Vec<Angaben> { a.get(k).and_then(|v| v.try_clone().ok()).and_then(|v| Vec::<Angaben>::try_from(v).ok()).unwrap_or_default() }

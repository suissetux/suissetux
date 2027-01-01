// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Prüft den Schlüsselbund mit einem erfundenen Eintrag. Nur in einer abgeschotteten Sitzung ausführen!
//! Legt einen Eintrag im Namen von Mint-Kalender an und liest ihn über SuiCalendar.

use mk_sync::secrets::{Keyring, SecretStore};

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    anyhow::ensure!(std::env::var_os("SUICALENDAR_PRUEFUNG").is_some(), "nur in der Prüfumgebung");
    let k = Keyring::open().await?;
    k.set("probe", "password", "Probe", "geheim-1").await?;
    anyhow::ensure!(k.get("probe", "password").await?.as_deref() == Some("geheim-1"));
    k.delete("probe").await?;
    anyhow::ensure!(k.get("probe", "password").await?.is_none());
    println!("Schreiben, Lesen, Löschen: gut");

    let roh = oo7::Keyring::new().await?;
    let alt = std::collections::HashMap::from([("application", "mint-kalender"), ("account", "alt"), ("kind", "password")]);
    roh.create_item("Mint", &alt, "geheim-2", true).await?;
    anyhow::ensure!(k.get("alt", "password").await?.as_deref() == Some("geheim-2"));
    k.delete("alt").await?;
    let da = roh.search_items(&alt).await?;
    anyhow::ensure!(da.len() == 1 && da[0].secret().await?.as_ref() == b"geheim-2", "Original verändert");
    println!("Übernahme aus Mint-Kalender: gut, Original bleibt");
    Ok(())
}

// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Beim Sprachwechsel kommt dasselbe dazu wie bei der Installation: Vergleich mit `programme()` aus dem Installer
use std::collections::BTreeSet;
mod geraete { #[allow(dead_code)] pub struct Grafik { pub name: String, pub nvidia: protokoll::Nvidia, pub amd: bool, pub intel: bool, pub module: Vec<String> } }
#[allow(dead_code)] #[path = "../../installer/dienst/src/pakete.rs"] mod pakete;

#[test] fn gleich_wie_im_installer() {
    let alle: Vec<(&str, BTreeSet<String>)> = protokoll::SPRACHEN.iter().map(|s| (s.locale, pakete::programme(s, protokoll::Dateisystem::Btrfs).into_iter().collect())).collect();
    let immer = alle.iter().skip(1).fold(alle[0].1.clone(), |a, (_, b)| &a & b);
    for (s, (l, installer)) in protokoll::SPRACHEN.iter().zip(&alle) {
        let wir: BTreeSet<String> = suieinstellungen::umstellen::pakete(s).into_iter().collect();
        assert!(wir.is_subset(installer), "{l}: nur in den Einstellungen {:?}", &wir - installer); let mehr = &(installer - &immer) - &wir; assert!(mehr.is_empty(), "{l}: nur im Installer {mehr:?}");
    }
}

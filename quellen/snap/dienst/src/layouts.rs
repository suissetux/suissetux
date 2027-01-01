// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Andocklayouts.
//!
//! Ein Layout ist ein Baum aus Teilungen: waagrecht ("h", Spalten nebeneinander) oder
//! senkrecht ("v", Zeilen übereinander). Das KWin-Skript baut daraus echte Plasma-Kacheln,
//! damit angedockte Fenster gemeinsame Trennlinien haben.
//! Welche Layouts angeboten werden, hängt wie bei Windows von Bildschirmgrösse und Ausrichtung ab.

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Node {
    /// Anteil am Elternteil (0..1); beim Wurzelknoten 1
    pub size: f64,
    /// "h" = nebeneinander, "v" = übereinander; fehlt bei einer Zone
    #[serde(skip_serializing_if = "Option::is_none")]
    pub split: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Node>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Zone {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Layout {
    pub id: &'static str,
    pub name: &'static str,
    pub tree: Node,
    /// Zonen in derselben Reihenfolge wie die Blätter des Baums (Tiefensuche)
    pub zones: Vec<Zone>,
}

fn zone(size: f64) -> Node {
    Node { size, split: None, parts: Vec::new() }
}

fn split(size: f64, dir: &'static str, parts: Vec<Node>) -> Node {
    Node { size, split: Some(dir), parts }
}

fn zones_of(node: &Node, x: f64, y: f64, w: f64, h: f64, out: &mut Vec<Zone>) {
    match node.split {
        None => out.push(Zone { x: round(x), y: round(y), w: round(w), h: round(h) }),
        Some(dir) => {
            let mut offset = 0.0;
            for part in &node.parts {
                if dir == "h" {
                    zones_of(part, x + offset * w, y, part.size * w, h, out);
                } else {
                    zones_of(part, x, y + offset * h, w, part.size * h, out);
                }
                offset += part.size;
            }
        }
    }
}

fn round(v: f64) -> f64 {
    (v * 10000.0).round() / 10000.0
}

fn layout(id: &'static str, name: &'static str, tree: Node) -> Layout {
    let mut zones = Vec::new();
    zones_of(&tree, 0.0, 0.0, 1.0, 1.0, &mut zones);
    Layout { id, name, tree, zones }
}

/// Alle bekannten Layouts (Breitbild). Die Reihenfolge entspricht der Leiste am oberen Rand
/// (übernommen von der bisherigen SuisseTux-Leiste).
fn landscape() -> Vec<Layout> {
    vec![
        layout("haelften", "Hälften", split(1.0, "h", vec![zone(0.5), zone(0.5)])),
        layout("zwei-drittel", "Zwei Drittel / ein Drittel", split(1.0, "h", vec![zone(0.67), zone(0.33)])),
        layout("drei-spalten", "Drei Spalten", split(1.0, "h", vec![zone(0.33), zone(0.34), zone(0.33)])),
        layout(
            "haelfte-zwei-viertel",
            "Hälfte und zwei Viertel",
            split(1.0, "h", vec![zone(0.5), split(0.5, "v", vec![zone(0.5), zone(0.5)])]),
        ),
        layout(
            "vier-viertel",
            "Vier Viertel",
            split(
                1.0,
                "h",
                vec![split(0.5, "v", vec![zone(0.5), zone(0.5)]), split(0.5, "v", vec![zone(0.5), zone(0.5)])],
            ),
        ),
        layout("mitte-gross", "Mitte gross", split(1.0, "h", vec![zone(0.25), zone(0.5), zone(0.25)])),
        layout("vollbild", "Vollbild", zone(1.0)),
    ]
}

/// Hochkant gestellte Bildschirme: Zeilen statt Spalten
fn portrait() -> Vec<Layout> {
    vec![
        layout("haelften-oben-unten", "Hälften oben und unten", split(1.0, "v", vec![zone(0.5), zone(0.5)])),
        layout("drei-zeilen", "Drei Zeilen", split(1.0, "v", vec![zone(0.33), zone(0.34), zone(0.33)])),
        layout(
            "haelfte-zwei-viertel-hoch",
            "Hälfte und zwei Viertel",
            split(1.0, "v", vec![zone(0.5), split(0.5, "h", vec![zone(0.5), zone(0.5)])]),
        ),
        layout(
            "vier-viertel-hoch",
            "Vier Viertel",
            split(
                1.0,
                "v",
                vec![split(0.5, "h", vec![zone(0.5), zone(0.5)]), split(0.5, "h", vec![zone(0.5), zone(0.5)])],
            ),
        ),
        layout("vollbild", "Vollbild", zone(1.0)),
    ]
}

/// Layouts für einen Bildschirm (logische Pixel). Wie bei Windows bekommen kleine Bildschirme
/// keine Drei-Spalten-Layouts, weil die Fenster sonst zu schmal würden.
pub fn for_screen(width: u32, height: u32) -> Vec<Layout> {
    if height > width {
        let mut list = portrait();
        if height < 1600 {
            list.retain(|l| l.id != "drei-zeilen");
        }
        return list;
    }
    let mut list = landscape();
    if width < 1600 {
        list.retain(|l| l.id != "drei-spalten" && l.id != "mitte-gross");
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zones_cover_screen() {
        for (w, h) in [(2560, 1080), (1366, 768), (1080, 1920), (1024, 1280)] {
            for l in for_screen(w, h) {
                let area: f64 = l.zones.iter().map(|z| z.w * z.h).sum();
                assert!((area - 1.0).abs() < 0.001, "{} deckt den Bildschirm nicht ab", l.id);
                fn sizes_ok(n: &Node) -> bool {
                    n.parts.is_empty()
                        || ((n.parts.iter().map(|p| p.size).sum::<f64>() - 1.0).abs() < 0.001 && n.parts.iter().all(sizes_ok))
                }
                assert!(sizes_ok(&l.tree), "{}: Anteile ergeben nicht 1", l.id);
            }
        }
    }

    #[test]
    fn wide_screen_has_all_seven() {
        let ids: Vec<_> = for_screen(2560, 1080).iter().map(|l| l.id).collect();
        assert_eq!(ids.len(), 7);
        assert_eq!(ids[0], "haelften");
    }

    #[test]
    fn small_screen_has_fewer() {
        assert!(for_screen(1366, 768).iter().all(|l| l.id != "drei-spalten"));
    }

    #[test]
    fn half_and_quarters_zones() {
        let l = &for_screen(2560, 1080)[3];
        assert_eq!(
            l.zones,
            vec![
                Zone { x: 0.0, y: 0.0, w: 0.5, h: 1.0 },
                Zone { x: 0.5, y: 0.0, w: 0.5, h: 0.5 },
                Zone { x: 0.5, y: 0.5, w: 0.5, h: 0.5 }
            ]
        );
    }
}

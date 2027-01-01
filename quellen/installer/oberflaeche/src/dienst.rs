//! Verbindung zum Installationsdienst: je Anfrage ein eigener Faden, Antworten kommen in der Oberfläche an.
// SPDX-License-Identifier: GPL-3.0-only
use crate::Haupt;
use protokoll::{Anfrage, Antwort, Kennung, SOCKEL};
use slint::Weak;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use zeroize::Zeroizing;

fn rufen(a: &Anfrage, mut f: impl FnMut(Antwort)) -> std::io::Result<()> {
    let mut s = UnixStream::connect(SOCKEL)?;
    let mut zeile = Zeroizing::new(serde_json::to_vec(a)?);
    zeile.push(b'\n');
    s.write_all(&zeile)?;
    for z in BufReader::new(s).lines() {
        let r: Antwort = serde_json::from_str(&z?)?;
        let ende = matches!(r, Antwort::Gut | Antwort::Fehler { .. });
        f(r);
        if ende { return Ok(()) }
    }
    Err(std::io::ErrorKind::UnexpectedEof.into())
}
/// Schickt die Anfrage und ruft `f` für jede Antwort im Faden der Oberfläche auf.
pub fn frage(w: &Weak<Haupt>, a: Anfrage, f: impl Fn(&Haupt, Antwort) + Send + Sync + 'static) {
    let (w, f) = (w.clone(), std::sync::Arc::new(f));
    std::thread::spawn(move || {
        let zeigen = |r: Antwort| { let f = f.clone(); let _ = w.upgrade_in_event_loop(move |h| f(&h, r)); };
        if let Err(e) = rufen(&a, zeigen) { zeigen(Antwort::Fehler { kennung: Kennung::Intern, text: e.to_string() }) }
    });
}

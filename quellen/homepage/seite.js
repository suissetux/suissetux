// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
// Die Taskleiste zeigt, welcher Abschnitt gerade zu sehen ist; die Sprachwahl geht bei Klick daneben oder Esc zu. Ohne JavaScript geht alles andere genauso.
const zeichen = new Map([...document.querySelectorAll('.taskleiste > a')].map(a => [a.hash.slice(1), a]))
const sicht = new IntersectionObserver(l => { for (const e of l) if (e.isIntersecting) { for (const a of zeichen.values()) a.removeAttribute('aria-current'); zeichen.get(e.target.id)?.setAttribute('aria-current', 'true') } }, { rootMargin: '-45% 0px -50% 0px' })
for (const n of zeichen.keys()) { const e = document.getElementById(n); if (e) sicht.observe(e) }
const wahl = document.querySelector('.sprachen')
addEventListener('click', e => { if (!wahl.contains(e.target)) wahl.open = false }); addEventListener('keydown', e => { if (e.key === 'Escape') wahl.open = false })

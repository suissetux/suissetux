#!/usr/bin/env python3
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
"""Durchlauftest des SuiCalendar-Dienstes in einer abgeschotteten D-Bus-Sitzung.

Aufruf (über tests/e2e-dienst.sh): dbus-run-session -- python3 -I tests/e2e_dienst.py <bin-dir>

Prüft: Start, Einzelinstanz, erster Start (lokaler Kalender), Erinnerung pünktlich,
Text maskiert, verpasste Erinnerung nachgeholt, Aufgabe fällig, Aktionen
Schlummern/Erledigt/Öffnen, D-Bus-Methoden Status/Upcoming/AddLocalCalendar,
Dateirechte 0600/0700.
"""
import json, os, sqlite3, stat, subprocess, sys, tempfile, time
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

BIN = sys.argv[1]
XML = """<node><interface name="org.freedesktop.Notifications">
<method name="Notify"><arg type="s" direction="in"/><arg type="u" direction="in"/><arg type="s" direction="in"/>
<arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="as" direction="in"/><arg type="a{sv}" direction="in"/>
<arg type="i" direction="in"/><arg type="u" direction="out"/></method>
<method name="CloseNotification"><arg type="u" direction="in"/></method>
<method name="GetCapabilities"><arg type="as" direction="out"/></method>
<method name="GetServerInformation"><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/><arg type="s" direction="out"/></method>
<signal name="ActionInvoked"><arg type="u"/><arg type="s"/></signal>
<signal name="NotificationClosed"><arg type="u"/><arg type="u"/></signal>
</interface></node>"""

notes = {}      # id -> dict
closed = []
next_id = [100]
conn = Gio.bus_get_sync(Gio.BusType.SESSION, None)
loop = GLib.MainLoop()
fails = []

def check(cond, msg):
    print(("  OK   " if cond else "  FEHLER ") + msg, flush=True)
    if not cond:
        fails.append(msg)

def on_call(c, sender, path, iface, method, params, inv):
    if method == "Notify":
        a = params.unpack()
        next_id[0] += 1
        notes[next_id[0]] = {"summary": a[3], "body": a[4], "actions": a[5], "hints": a[6], "timeout": a[7], "t": time.time()}
        inv.return_value(GLib.Variant("(u)", (next_id[0],)))
    elif method == "CloseNotification":
        nid = params.unpack()[0]
        closed.append(nid)
        c.emit_signal(None, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "NotificationClosed", GLib.Variant("(uu)", (nid, 3)))
        inv.return_value(None)
    elif method == "GetCapabilities":
        inv.return_value(GLib.Variant("(as)", (["actions", "body", "body-markup", "persistence"],)))
    else:
        inv.return_value(GLib.Variant("(ssss)", ("mock", "test", "1", "1.2")))

node = Gio.DBusNodeInfo.new_for_xml(XML)
conn.register_object("/org/freedesktop/Notifications", node.interfaces[0], on_call, None, None)
Gio.bus_own_name_on_connection(conn, "org.freedesktop.Notifications", Gio.BusNameOwnerFlags.NONE, None, None)

def pump(seconds, until=None):
    end = time.time() + seconds
    ctx = loop.get_context()
    while time.time() < end:
        ctx.iteration(False)
        if until and until():
            return True
        time.sleep(0.02)
    return bool(until and until())

def call(method, sig=None, args=None, reply=None):
    v = conn.call_sync("org.suissetux.Calendar.Dienst", "/org/suissetux/Calendar/Dienst", "org.suissetux.Calendar.Dienst1", method,
                       GLib.Variant(sig, args) if sig else None, GLib.VariantType(reply) if reply else None,
                       Gio.DBusCallFlags.NONE, 5000, None)
    return v.unpack() if v else None

home = tempfile.mkdtemp(prefix="mk-e2e-")
procs = []
import atexit, shutil
@atexit.register
def _aufraeumen():
    # Auch bei Abbruch: gestartete Dienste beenden und Testordner löschen.
    for pr in procs:
        if pr.poll() is None:
            pr.kill()
    shutil.rmtree(home, ignore_errors=True)
fakebin = os.path.join(home, "bin")
os.makedirs(fakebin)
opened = os.path.join(home, "geoeffnet.txt")
with open(os.path.join(fakebin, "suicalendar"), "w") as f:
    f.write(f"#!/bin/sh\necho \"$@\" >> '{opened}'\n")
os.chmod(os.path.join(fakebin, "suicalendar"), 0o755)
# Dienst aus einer Kopie starten, damit „Öffnen“ das Ersatz-Programm daneben findet
import shutil; shutil.copy2(os.path.join(BIN, "suicalendar-dienst"), os.path.join(fakebin, "suicalendar-dienst"))
env = dict(os.environ, HOME=home, XDG_DATA_HOME=os.path.join(home, ".local/share"), XDG_CONFIG_HOME=os.path.join(home, ".config"),
           TZ="Europe/Berlin", MK_LOG="info", SUICALENDAR_SPRACHE="de_CH")
pump(0.5)
print("== Dienst starten")
log = open(os.path.join(home, "dienst.log"), "w")
p = subprocess.Popen([os.path.join(fakebin, "suicalendar-dienst")], env=env, stdout=log, stderr=subprocess.STDOUT)
procs.append(p)
ok = pump(10, lambda: conn.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner",
                                    GLib.Variant("(s)", ("org.suissetux.Calendar.Dienst",)), None, 0, 1000, None).unpack()[0])
check(ok, "Dienst meldet sich am D-Bus an")
r = subprocess.run([os.path.join(fakebin, "suicalendar-dienst")], env=env, capture_output=True, text=True, timeout=10)
check(r.returncode == 0 and "läuft bereits" in r.stderr, "zweiter Start erkennt laufende Instanz")
check(call("Version", reply="(s)")[0] == "0.1.0", "Version per D-Bus")

db = os.path.join(home, ".local/share/suicalendar/kalender.db")
check(os.path.exists(db), "Datenbank angelegt")
check(stat.S_IMODE(os.stat(db).st_mode) == 0o600, "Datenbank hat Rechte 0600")
check(stat.S_IMODE(os.stat(os.path.dirname(db)).st_mode) == 0o700, "Datenordner hat Rechte 0700")
q = sqlite3.connect(db)
names = [r[0] for r in q.execute("select name from calendars")]
check("Persönlich" in names, "erster Start legt Kalender „Persönlich“ an")

print("== Testdaten anlegen")
r = subprocess.run([os.path.join(BIN, "examples/e2e_seed"), db], env=env, capture_output=True, text=True)
check(r.returncode == 0, "Testeinträge angelegt " + r.stderr.strip())
t0 = time.time()

print("== Erinnerungen")
pump(4, lambda: any("Team-Call" in n["summary"] for n in notes.values()))
team = [n for n in notes.values() if n["summary"] == "Team-Call"]
check(len(team) == 1, "verpasste Erinnerung (Team-Call) nachgeholt")
if team:
    check("verpasste Erinnerung" in team[0]["body"] and "läuft gerade" in team[0]["body"], "Text: läuft gerade + verpasst: " + team[0]["body"].replace("\n", " | "))
pump(12, lambda: any("Zahnarzt" in n["summary"] for n in notes.values()))
za = [(i, n) for i, n in notes.items() if "Zahnarzt" in n["summary"]]
check(len(za) == 1, "Erinnerung Zahnarzt angezeigt")
if za:
    zid, z = za[0]
    delay = z["t"] - t0
    check(delay < 8, f"Erinnerung pünktlich ({delay:.1f} s nach Anlage, Soll ca. 3 s)")
    check(z["summary"] == "Zahnarzt &lt;Kontrolle&gt; &amp; Co", "Titel maskiert: " + z["summary"])
    check("beginnt in 10 Minuten" in z["body"] and "Ort: Praxis Dr. Weber" in z["body"], "Text: " + z["body"].replace("\n", " | "))
    check(z["hints"].get("urgency") == 2 and z["hints"].get("resident") is True and z["timeout"] == 0, "bleibt bis zur Bestätigung (resident, kritisch)")
    check(z["actions"][:4] == ["default", "Öffnen", "snooze", "5 Min. später"] and "done" not in z["actions"], "Aktionen Termin: " + str(z["actions"]))
pump(10, lambda: any(n["summary"] == "Paket abholen" for n in notes.values()))
pa = [(i, n) for i, n in notes.items() if n["summary"] == "Paket abholen"]
check(len(pa) == 1 and "done" in pa[0][1]["actions"], "Aufgabe fällig mit Knopf „Erledigt“")
check(len(notes) == 3, f"keine doppelten Benachrichtigungen ({len(notes)})")

print("== Aktionen")
def act(nid, key):
    conn.emit_signal(None, "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "ActionInvoked", GLib.Variant("(us)", (nid, key)))
if za:
    act(zid, "snooze")
    check(pump(3, lambda: zid in closed), "Schlummern schliesst die Benachrichtigung")
    pump(1)
    row = q.execute("select snoozed_until from alarm_state where key like ? and snoozed_until is not null", (f"%|%|0",)).fetchall()
    check(any(r[0] and abs(r[0] - (time.time() + 300)) < 20 for r in row), "Schlummerzeit 5 Minuten gespeichert")
if pa:
    act(pa[0][0], "done")
    check(pump(3, lambda: pa[0][0] in closed), "Erledigt schliesst die Benachrichtigung")
    pump(1)
    done = q.execute("select done from items where summary='Paket abholen'").fetchone()
    check(done and done[0] == 1, "Aufgabe ist erledigt")
if team:
    tid = [i for i, n in notes.items() if n["summary"] == "Team-Call"][0]
    act(tid, "default")
    pump(3, lambda: os.path.exists(opened))
    txt = open(opened).read() if os.path.exists(opened) else ""
    check(txt.startswith("--item "), "Öffnen startet die Oberfläche mit --item: " + txt.strip())

print("== D-Bus-Methoden")
st = json.loads(call("Status", reply="(s)")[0])
check("syncing" in st and "errors" in st, "Status liefert JSON")
up = json.loads(call("Upcoming", "(u)", (5,), "(s)")[0])
titles = [i["title"] for i in up["items"]]
check("Team-Call" in titles and any("Zahnarzt" in t for t in titles), "Upcoming listet laufende und nächste Termine: " + str(titles))
cid = call("AddLocalCalendar", "(ss)", ("Arbeit", "#1e88e5"), "(s)")[0]
check(q.execute("select color from calendars where id=?", (cid,)).fetchone() == ("#1e88e5",), "lokalen Kalender angelegt")
try:
    call("AddWebcal", "(ss)", ("http://example.org/x.ics", "X"), "(s)")
    check(False, "http:// wird abgelehnt")
except GLib.Error as e:
    check("Unverschlüsselt" in e.message, "http:// wird abgelehnt")
try:
    call("AddLocalCalendar", "(ss)", ("x" * 5000, "#000"), "(s)")
    check(False, "überlange Eingabe abgelehnt")
except GLib.Error:
    check(True, "überlange Eingabe abgelehnt")

print("== Abgleich lokaler Kalender (vdir)")
call("SyncNow")
import glob
lokal = os.path.join(home, ".local/share/suicalendar/lokal")
pump(8, lambda: len(glob.glob(lokal + "/*/*.ics")) >= 3)
files = glob.glob(lokal + "/*/*.ics")
check(len(files) >= 3, f"Einträge als .ics-Dateien geschrieben ({len(files)})")
if files:
    txt = open(files[0], encoding="utf-8").read()
    check(txt.startswith("BEGIN:VCALENDAR") and "PRODID:-//SuiCalendar" in txt, "gültige iCalendar-Datei")
    check(all(stat.S_IMODE(os.stat(f).st_mode) == 0o600 for f in files), "Dateien mit Rechten 0600")
check(pump(6, lambda: q.execute("select count(*) from items where dirty=1").fetchone()[0] == 0), "Ausgangskorb leer nach Abgleich: " + str(q.execute("select summary, deleted from items where dirty=1").fetchall()))
# Änderung von aussen (z. B. khal) wird übernommen
cal_dir = os.path.dirname(files[0]) if files else lokal
with open(os.path.join(cal_dir, "extern.ics"), "w") as f:
    f.write("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//khal//DE\r\nBEGIN:VEVENT\r\nUID:extern-1\r\nDTSTAMP:20261224T120000Z\r\nDTSTART:20261228T090000Z\r\nDTEND:20261228T100000Z\r\nSUMMARY:Von aussen\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")
call("SyncNow")
check(pump(8, lambda: q.execute("select count(*) from items where summary='Von aussen'").fetchone()[0] == 1), "Datei von aussen übernommen")

print("== Neustart: keine Wiederholung bereits gezeigter Erinnerungen")
p.terminate(); p.wait(10)
before = len(notes)
p = subprocess.Popen([os.path.join(fakebin, "suicalendar-dienst")], env=env, stdout=log, stderr=subprocess.STDOUT)
procs.append(p)
pump(6)
check(len(notes) == before, f"nach Neustart keine doppelten Erinnerungen ({len(notes) - before} neu)")
p.terminate(); p.wait(10)
check(p.returncode in (0, -15), f"Dienst beendet sich sauber (Code {p.returncode})")
log.close()
logtxt = open(os.path.join(home, "dienst.log")).read()
check("password" not in logtxt.lower() and "Authorization" not in logtxt, "keine Zugangsdaten im Protokoll")
print()
print("ERGEBNIS:", "ALLES OK" if not fails else f"{len(fails)} FEHLER")
sys.exit(1 if fails else 0)

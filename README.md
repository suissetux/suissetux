<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="quellen/Logo/SuisseTux-Logo-Text-dunkler-Grund.png">
    <img src="quellen/Logo/SuisseTux-Logo-Text.png" alt="SuisseTux" width="420">
  </picture>
</h1>

<p align="center">
  <b>Homepage:</b> <a href="https://suissetux.linux-tools.ch">Deutsch</a>, <a href="https://suissetux.linux-tools.ch/fr/">Français</a>, <a href="https://suissetux.linux-tools.ch/it/">Italiano</a>, <a href="https://suissetux.linux-tools.ch/en/">English</a>
</p>

SuisseTux ist ein freies Betriebssystem aus der Schweiz für den PC, basierend auf Debian Trixie mit Backports. Es baut auf einem aktuellen KWin auf, dem Fenstermanager von KDE Plasma, und der gesamte Desktop wurde grösstenteils in Rust neu entwickelt.

Das Design wurde bewusst an bekannte und vertraute Oberflächen angepasst, und neue Elemente wurden auf modernere Art neu entwickelt.

**Keine Werbung, kein Konto und keine Datensammlung.**

## Spielen mit Steam und Proton
Steam ist vorinstalliert und kommt direkt von Valve. Dank Proton laufen auch viele Spiele, die für Windows gemacht sind. Den Unterschied macht die Grundlage: SuisseTux setzt auf ein aktuelles KWin. Bei Systemen auf der Basis von Debian ist das kaum verbreitet.

| KWin in Debian 13 | KWin in SuisseTux |
|:---:|:---:|
| 6.3 | **6.8** |

- **HDR und variable Bildrate.** Für Spiele getrennt vom Desktop einstellbar, wenn Bildschirm und Grafikkarte sie beherrschen.
- **Auf NVIDIA getestet.** Auf einer aktuellen Grafikkarte von NVIDIA gut getestet. Der Treiber kommt direkt vom Hersteller, dazu gibt es eigene Anpassungen für DLSS, HDR und den Shader-Cache.
- **AMD und Intel.** Mesa und Kernel kommen aus den Backports und sind deutlich neuer als im Grundsystem von Debian 13.
- **GameMode.** Ist schon installiert und gibt einem Spiel auf Wunsch den Vorrang, solange es läuft.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="quellen/homepage/bilder/de/desktop-dunkel.webp">
  <img src="quellen/homepage/bilder/de/desktop-hell.webp" alt="Der Desktop von SuisseTux mit offenem Startmenü vor den SuisseTux-Bergen">
</picture>

Ein privates Hobbyprojekt, noch in Arbeit: Eine ISO zum Herunterladen gibt es noch nicht.

SuisseTux baut auf Paketen von Debian auf, ist aber **nicht Debian**. Es gehört nicht zum Debian-Projekt und wird von dort weder unterstützt noch geprüft. Alle genannten Namen und Marken gehören ihren Inhabern und stehen nur zur Bezeichnung da.

<details>
<summary><b>Français:</b> SuisseTux, une distribution Linux libre avec son propre bureau</summary>

SuisseTux est un système d’exploitation libre pour PC, venu de Suisse et basé sur Debian Trixie avec les backports. Il s’appuie sur une version actuelle de KWin, le gestionnaire de fenêtres de KDE Plasma, et l’ensemble du bureau a été redéveloppé en grande partie en Rust.

Le design s’inspire volontairement d’interfaces connues et familières, et de nouveaux éléments ont été repensés de façon plus moderne.

**Pas de publicité, pas de compte et pas de collecte de données.**

## Jouer avec Steam et Proton
Steam est préinstallé et vient directement de Valve. Grâce à Proton, de nombreux jeux conçus pour Windows fonctionnent aussi. La différence vient de la base : SuisseTux mise sur une version actuelle de KWin. C’est très rare parmi les systèmes basés sur Debian.

| KWin dans Debian 13 | KWin dans SuisseTux |
|:---:|:---:|
| 6.3 | **6.8** |

- **HDR et fréquence variable.** Réglables pour les jeux séparément du bureau, si l’écran et la carte graphique les prennent en charge.
- **Testé sur NVIDIA.** Bien testé sur une carte graphique NVIDIA actuelle. Le pilote vient directement du fabricant, avec nos propres ajustements pour le DLSS, le HDR et le cache de shaders.
- **AMD et Intel.** Mesa et le noyau viennent des backports et sont nettement plus récents que dans le système de base de Debian 13.
- **GameMode.** Déjà installé, il donne à un jeu la priorité pendant qu’il tourne, si vous le souhaitez.

## Notre philosophie
> Un PC doit être familier, agréable à regarder et fonctionner simplement.

**Ce qu’est SuisseTux.** SuisseTux est un projet amateur privé basé sur Debian avec les backports activés : des fondations éprouvées, complétées par un noyau et des pilotes graphiques plus récents pour le matériel actuel. Le bureau est un développement propre au projet, écrit en grande partie en Rust. En dessous travaille KWin, le gestionnaire de fenêtres de KDE Plasma, dans une version actuelle et testée.

**À qui il s’adresse.** SuisseTux s’adresse à toutes les personnes qui souhaitent un bureau moderne et soigné, à l’organisation familière. Le menu Démarrer, la barre des tâches et les paramètres sont là où on les attend. Le système facilite le changement : il reconnaît le matériel, installe le pilote graphique, trouve les imprimantes et les scanners du réseau et explique, lors d’une visite guidée, ce qui porte un autre nom que d’habitude.

**Ce qui compte pour nous**

- **Le mot de passe fonctionne toujours.** AppArmor et le pare-feu sont actifs dès le départ, Secure Boot et le chiffrement sont pris en charge. Si une clé ou une empreinte fait défaut, le mot de passe suffit.
- **Le retour est possible.** Avec Btrfs, un instantané est créé avant chaque mise à jour du système. En cas de problème, vous revenez au dernier état sain. Vos fichiers restent tels quels.
- **Rapide et fluide.** Le HDR et la fréquence variable (VRR, par exemple FreeSync) sont intégrés. Ils s’activent dans les paramètres si l’écran et la carte graphique les prennent en charge.
- **Votre PC vous appartient.** Pas de publicité, pas de compte obligatoire, pas de télémétrie. Les fonctions supplémentaires sont facultatives.

**En toute franchise.** SuisseTux est développé avec l’aide de l’intelligence artificielle, y compris une grande partie du code. Les idées, la conception et les décisions viennent d’êtres humains. Les vérifications se font par des tests automatiques, dans des machines virtuelles et sur du vrai matériel. Cela reste un projet amateur, sans entreprise, sans garantie et sans assistance assurée. Sauvegardez vos données importantes et signalez-nous les erreurs : c’est ainsi que SuisseTux s’améliore.

### Ce qu’il faut à votre PC
| | Minimum | Recommandé |
|---|---|---|
| Processeur | 4 cœurs, 64 bits, AMD ou Intel | 8 cœurs |
| Mémoire vive | 4 Go | 8 Go ou plus |
| Disque | SSD SATA de 60 Go | SSD NVMe de 150 Go ou plus |
| Carte graphique | AMD, Intel ou NVIDIA | AMD, Intel ou NVIDIA avec un pilote récent |
| Démarrage | UEFI | UEFI avec Secure Boot |

### Avertissements
**Un projet amateur libre**

SuisseTux est un projet amateur. Il est réalisé pendant les loisirs, ne coûte rien et ne poursuit aucun but commercial. Aucune entreprise ne se trouve derrière SuisseTux. Il n’existe aucun droit à une assistance, à des corrections, à des mises à jour ou à la poursuite du projet.

**Utilisation à vos propres risques**

Vous utilisez SuisseTux à vos propres risques. Vous le recevez tel quel, sans aucune garantie : ni d’absence d’erreurs, de sécurité ou de disponibilité, ni d’aptitude à un usage particulier ou de fonctionnement avec vos appareils.

SuisseTux est développé avec soin et en toute bonne foi. Mais l’erreur est humaine, et tout logiciel en contient. SuisseTux n’est pas prévu pour des usages où une erreur peut mettre des personnes en danger ou causer de graves dommages, par exemple en médecine, dans les transports ou pour la commande d’installations.

**Aucune responsabilité**

Dans la mesure permise par la loi, ni le projet SuisseTux ni les personnes qui le développent ou y contribuent ne sont responsables, pas non plus à titre personnel ou nominatif. Cela vaut pour les dommages directs et indirects de toute nature, par exemple les données perdues ou endommagées, les dommages aux appareils, les pannes, les failles de sécurité, le manque à gagner, les dommages consécutifs et les prétentions de tiers. Cela vaut quel que soit le fondement juridique.

Une erreur n’est pas une intention : des erreurs, des pannes ou des dommages ne permettent pas de conclure à une intention de nuire. Une responsabilité impérativement prévue par la loi demeure réservée. Si un point de ces remarques n’est pas valable, les autres restent applicables.

[Licence et mention d’origine](quellen/herkunft/texte)

</details>

<details>
<summary><b>Italiano:</b> SuisseTux, una distribuzione Linux libera con un proprio desktop</summary>

SuisseTux è un sistema operativo libero per PC che viene dalla Svizzera, basato su Debian Trixie con i backport. Si appoggia a una versione attuale di KWin, il gestore delle finestre di KDE Plasma, e l’intero desktop è stato risviluppato in gran parte in Rust.

Il design si ispira di proposito a interfacce note e familiari, e nuovi elementi sono stati sviluppati in modo più moderno.

**Nessuna pubblicità, nessun account e nessuna raccolta di dati.**

## Giocare con Steam e Proton
Steam è preinstallato e arriva direttamente da Valve. Grazie a Proton funzionano anche molti giochi creati per Windows. La differenza sta nella base: SuisseTux punta su una versione attuale di KWin. Tra i sistemi basati su Debian è molto raro.

| KWin in Debian 13 | KWin in SuisseTux |
|:---:|:---:|
| 6.3 | **6.8** |

- **HDR e frequenza variabile.** Regolabili per i giochi separatamente dal desktop, se lo schermo e la scheda grafica li supportano.
- **Testato su NVIDIA.** Ben testato su una scheda grafica NVIDIA attuale. Il driver arriva direttamente dal produttore, con nostri adattamenti per DLSS, HDR e la cache degli shader.
- **AMD e Intel.** Mesa e il kernel provengono dai backport e sono nettamente più recenti che nel sistema di base di Debian 13.
- **GameMode.** È già installato e, se lo desidera, dà la precedenza a un gioco mentre è in esecuzione.

## La nostra filosofia
> Un PC deve essere familiare, bello da vedere e funzionare in modo semplice.

**Che cos’è SuisseTux.** SuisseTux è un progetto amatoriale privato basato su Debian con i backport attivati: fondamenta collaudate, con kernel e driver grafici più recenti per l’hardware attuale. Il desktop è uno sviluppo proprio, scritto in gran parte in Rust. Sotto lavora KWin, il gestore delle finestre di KDE Plasma, in una versione attuale e testata.

**A chi si rivolge.** SuisseTux si rivolge a chi desidera un desktop moderno e curato, con una struttura familiare. Il menu Start, la barra delle applicazioni e le impostazioni sono dove ci si aspetta di trovarli. Il sistema facilita il passaggio: riconosce l’hardware, configura il driver grafico, trova stampanti e scanner in rete e spiega, in un giro guidato, che cosa ha un nome diverso dal solito.

**Che cosa conta per noi**

- **La password funziona sempre.** AppArmor e firewall sono attivi da subito, Secure Boot e crittografia sono supportati. Se una chiave o un’impronta non funziona, basta la password.
- **Si può tornare indietro.** Con Btrfs viene creata un’istantanea prima di ogni aggiornamento del sistema. Se qualcosa va storto, si torna all’ultimo stato funzionante. I suoi file restano come sono.
- **Veloce e fluido.** HDR e frequenza variabile (VRR, per esempio FreeSync) sono integrati. Si attivano nelle impostazioni, se lo schermo e la scheda grafica li supportano.
- **Il PC è suo.** Nessuna pubblicità, nessun account obbligatorio, nessuna telemetria. Le funzioni aggiuntive sono facoltative.

**In tutta onestà.** SuisseTux è sviluppato con l’aiuto dell’intelligenza artificiale, compresa gran parte del codice. Le idee, il design e le decisioni vengono da persone. Le verifiche avvengono con test automatici, in macchine virtuali e su hardware reale. Resta comunque un progetto amatoriale, senza un’azienda, senza garanzia e senza assistenza assicurata. Faccia una copia dei dati importanti e ci segnali gli errori: così SuisseTux migliora.

### Di che cosa ha bisogno il suo PC
| | Minimo | Consigliato |
|---|---|---|
| Processore | 4 core, 64 bit, AMD o Intel | 8 core |
| Memoria RAM | 4 GB | 8 GB o più |
| Disco | SSD SATA da 60 GB | SSD NVMe da 150 GB o più |
| Grafica | AMD, Intel o NVIDIA | AMD, Intel o NVIDIA con driver recente |
| Avvio | UEFI | UEFI con Secure Boot |

### Avvertenze
**Un progetto amatoriale libero**

SuisseTux è un progetto amatoriale. Nasce nel tempo libero, non costa nulla e non persegue scopi commerciali. Dietro SuisseTux non c’è alcuna azienda. Non esiste alcun diritto ad assistenza, correzioni, aggiornamenti o alla prosecuzione del progetto.

**Uso a proprio rischio**

Lei usa SuisseTux a proprio rischio. Lo riceve così com’è, senza alcuna garanzia: né di assenza di errori, sicurezza o disponibilità, né di idoneità a uno scopo particolare o di funzionamento con i Suoi dispositivi.

SuisseTux è sviluppato con cura e in buona fede. Tuttavia errare è umano, e ogni software contiene errori. SuisseTux non è pensato per impieghi in cui un errore può mettere in pericolo delle persone o causare gravi danni, per esempio in medicina, nei trasporti o nel comando di impianti.

**Nessuna responsabilità**

Nei limiti consentiti dalla legge, né il progetto SuisseTux né le persone che lo sviluppano o vi contribuiscono rispondono, nemmeno personalmente o nominativamente. Ciò vale per danni diretti e indiretti di ogni genere, per esempio dati persi o danneggiati, danni ai dispositivi, interruzioni, falle di sicurezza, mancato guadagno, danni conseguenti e pretese di terzi. Vale indipendentemente dal fondamento giuridico.

Un errore non è un’intenzione: da errori, interruzioni o danni non si può dedurre un’intenzione dannosa. Resta salva la responsabilità prevista obbligatoriamente dalla legge. Se un punto di queste avvertenze non è valido, gli altri restano applicabili.

[Licenza e indicazione di origine](quellen/herkunft/texte)

</details>

<details>
<summary><b>English:</b> SuisseTux, a free Linux distribution with its own desktop</summary>

SuisseTux is a free operating system for your PC, made in Switzerland and based on Debian Trixie with backports. It builds on an up-to-date KWin, the window manager of KDE Plasma, and the entire desktop has been newly developed, mostly in Rust.

The design was deliberately modelled on well-known, familiar interfaces, and new elements were developed in a more modern way.

**No adverts, no account and no data collection.**

## Gaming with Steam and Proton
Steam comes preinstalled, straight from Valve. Thanks to Proton, many games made for Windows run too. What makes the difference is the foundation: SuisseTux relies on an up-to-date KWin. That is very rare among systems based on Debian.

| KWin in Debian 13 | KWin in SuisseTux |
|:---:|:---:|
| 6.3 | **6.8** |

- **HDR and variable refresh rate.** Can be set for games separately from the desktop, if your display and graphics card support them.
- **Tested on NVIDIA.** Well tested on a current NVIDIA graphics card. The driver comes straight from the manufacturer, with our own adjustments for DLSS, HDR and the shader cache.
- **AMD and Intel.** Mesa and the kernel come from backports and are considerably newer than in the Debian 13 base system.
- **GameMode.** Already installed, it gives a game priority while it is running if you want it to.

## Our philosophy
> A PC should feel familiar, look good and simply work.

**What SuisseTux is.** SuisseTux is a private hobby project based on Debian with backports enabled: a proven foundation, with a newer kernel and graphics drivers for current hardware. The desktop is our own development, written mostly in Rust. Underneath runs KWin, the window manager of KDE Plasma, in a current and tested version.

**Who it is for.** SuisseTux is for anyone who wants a modern, good-looking desktop with a familiar layout. The Start menu, taskbar and settings are where you expect them. The system takes a lot of work off newcomers: it recognises the hardware, sets up the graphics driver, finds printers and scanners on the network and explains in a short tour what goes by a different name here.

**What matters to us**

- **The password always works.** AppArmor and the firewall are on from the start, Secure Boot and encryption are supported. If a key or fingerprint fails, the password is enough.
- **You can always go back.** With Btrfs, a snapshot is taken before every system update. If something goes wrong, you return to the last good state. Your files stay as they are.
- **Fast and smooth.** HDR and variable refresh rate (VRR, such as FreeSync) are built in. You can turn them on in the settings if your display and graphics card support them.
- **Your PC belongs to you.** No adverts, no forced account, no telemetry. Extra features are optional.

**To be honest.** SuisseTux is developed with the help of artificial intelligence, including large parts of the code. Ideas, design and decisions come from people. It is checked with automated tests, in virtual machines and on real hardware. It is still a hobby project, with no company, no warranty and no guaranteed support. Back up important data and report any faults to us: that is how SuisseTux gets better.

### What your PC needs
| | Minimum | Recommended |
|---|---|---|
| Processor | 4 cores, 64-bit, AMD or Intel | 8 cores |
| Memory | 4 GB | 8 GB or more |
| Drive | 60 GB SATA SSD | NVMe SSD with 150 GB or more |
| Graphics | AMD, Intel or NVIDIA | AMD, Intel or NVIDIA with a current driver |
| Start-up | UEFI | UEFI with Secure Boot |

### Notices
**A free hobby project**

SuisseTux is a hobby project. It is made in spare time, costs nothing and has no commercial goals. There is no company behind SuisseTux. There is no entitlement to support, bug fixes, updates or the continuation of the project.

**Use at your own risk**

You use SuisseTux at your own risk. You receive it as is, without any warranty: neither that it is free of errors, secure or available, nor that it is fit for a particular purpose or works with your devices.

SuisseTux is developed with care and in good faith. Even so, people make mistakes, and all software contains some. SuisseTux is not intended for uses in which an error could endanger people or cause major damage, for example in medicine, transport or the control of industrial systems.

**No liability**

To the extent permitted by law, neither the SuisseTux project nor the people who develop it or contribute to it are liable, including personally or by name. This applies to direct and indirect damage of any kind, for example lost or corrupted data, damage to devices, outages, security flaws, lost profit, consequential damage and claims by third parties. It applies regardless of the legal basis.

A mistake is not an intention: errors, outages or damage do not imply any harmful intent. Liability that is mandatory by law remains unaffected. If any point of these notes is invalid, the others continue to apply.

[Licence and notice of origin](quellen/herkunft/texte)

</details>

## Unsere Philosophie
> Ein PC soll vertraut sein, gut aussehen und einfach funktionieren.

**Was SuisseTux ist.** SuisseTux ist ein privates Hobbyprojekt auf der Basis von Debian mit aktivierten Backports: ein bewährtes Fundament, dazu neuere Kernel und Grafiktreiber für aktuelle Hardware. Der Desktop ist eine eigene Entwicklung, zum grössten Teil in Rust geschrieben. Darunter arbeitet KWin, der Fenstermanager von KDE Plasma, in einer aktuellen und getesteten Fassung.

**Für wen es gedacht ist.** SuisseTux richtet sich an alle, die einen modernen, schönen Desktop mit vertrautem Aufbau möchten. Startmenü, Taskleiste und Einstellungen sind dort, wo man sie erwartet. Umsteigern nimmt das System vieles ab: Es erkennt die Hardware, richtet den Grafiktreiber ein, findet Drucker und Scanner im Netz und erklärt in einem Rundgang, was anders heisst als gewohnt.

**Was uns wichtig ist**

- **Das Passwort geht immer.** AppArmor und Firewall sind ab Werk an, Secure Boot und Verschlüsselung werden unterstützt. Fällt ein Schlüssel oder Fingerabdruck aus, genügt das Passwort.
- **Zurück geht es auch.** Mit Btrfs entsteht vor jedem Systemupdate ein Snapshot. Geht etwas schief, kehren Sie zum letzten guten Stand zurück. Ihre Dateien bleiben, wie sie sind.
- **Schnell und flüssig.** HDR und variable Bildrate (VRR, etwa FreeSync) sind eingebaut. Sie lassen sich in den Einstellungen einschalten, wenn Bildschirm und Grafikkarte sie beherrschen.
- **Ihr PC gehört Ihnen.** Keine Werbung, kein Kontozwang, keine Telemetrie. Zusätzliche Funktionen sind freiwillig.

**Ehrlich gesagt.** SuisseTux wird mithilfe künstlicher Intelligenz entwickelt, auch grosse Teile des Programmcodes. Ideen, Gestaltung und Entscheide kommen von Menschen. Geprüft wird mit automatischen Tests, in virtuellen Maschinen und auf echter Hardware. Trotzdem bleibt es ein Hobbyprojekt ohne Firma, ohne Garantie und ohne zugesicherten Support. Sichern Sie wichtige Daten, und melden Sie uns Fehler: So wird SuisseTux besser.

### Was Ihr PC braucht
| | Mindestens | Empfohlen |
|---|---|---|
| Prozessor | 4 Kerne, 64 Bit, AMD oder Intel | 8 Kerne |
| Arbeitsspeicher | 4 GB | 8 GB oder mehr |
| Laufwerk | SATA-SSD mit 60 GB | NVMe-SSD mit 150 GB oder mehr |
| Grafik | AMD, Intel oder NVIDIA | AMD, Intel oder NVIDIA mit aktuellem Treiber |
| Start | UEFI | UEFI mit Secure Boot |

### Hinweise
**Ein freies Hobby-Projekt**

SuisseTux ist ein Hobby-Projekt. Es entsteht in der Freizeit, kostet nichts und verfolgt keine geschäftlichen Ziele. Hinter SuisseTux steht keine Firma. Es gibt keinen Anspruch auf Hilfe, auf Fehlerbehebung, auf Updates oder darauf, dass das Projekt weitergeführt wird.

**Nutzung auf eigene Gefahr**

Sie verwenden SuisseTux auf eigene Gefahr. Sie erhalten es so, wie es ist, ohne jede Gewähr: weder für Fehlerfreiheit, Sicherheit und Verfügbarkeit noch dafür, dass es sich für einen bestimmten Zweck eignet oder mit Ihren Geräten funktioniert.

SuisseTux wird mit Sorgfalt und nach bestem Wissen entwickelt. Trotzdem machen Menschen Fehler, und jede Software enthält welche. SuisseTux ist nicht für Einsätze gedacht, bei denen ein Fehler Menschen gefährden oder grosse Schäden verursachen kann, etwa in der Medizin, im Verkehr oder bei der Steuerung von Anlagen.

**Keine Haftung**

Soweit es das Gesetz erlaubt, haften weder das Projekt SuisseTux noch die Personen, die es entwickeln oder daran mitwirken, auch nicht persönlich oder namentlich. Das gilt für direkte und indirekte Schäden jeder Art, zum Beispiel für verlorene oder beschädigte Daten, Schäden an Geräten, Ausfälle, Sicherheitslücken, entgangenen Gewinn, Folgeschäden und Ansprüche Dritter. Es gilt unabhängig vom Rechtsgrund.

Ein Fehler ist keine Absicht: Aus Fehlern, Ausfällen oder Schäden lässt sich keine schädliche Absicht ableiten. Eine Haftung, die das Gesetz zwingend vorschreibt, bleibt bestehen. Ist ein Punkt dieser Hinweise ungültig, gelten die übrigen weiterhin.

[Lizenz und Herkunftsvermerk](quellen/herkunft/texte)

## Was dabei ist
| Bereich | Inhalt |
|---|---|
| Desktop | eigene Taskleiste, Startmenü mit Wetter und Suche, Mitteilungen und Einstellungen; sieben Designs, hell und dunkel; HDR und variable Bildrate |
| Eigene Programme | SuiCalendar, Sui-Scanner, Sui-Calc, Sui-Software, Sui-Systeminfo, Netzlaufwerk verbinden, SuisseTux-Willkommen |
| Spiele | Steam direkt von Valve und GameMode sind vorinstalliert, KWin ist deutlich aktueller als in Debian 13 |
| Wiederherstellung | mit Btrfs vor jedem Systemupdate ein Snapshot, dazu der Werkzustand; frühere Stände starten zuerst zur Probe |
| Sicherheit | Secure Boot, LUKS2, FIDO2-Schlüssel, Fingerabdruck, AppArmor-Profile, Firewall. Das Passwort geht immer |
| Grundlage | Debian 13 mit Kernel, Firmware und Mesa aus den Backports; ein älterer Kernel bleibt immer als Reserve im Bootmenü |
| Grafik | AMD, Intel und NVIDIA; der Installer erkennt die Karte und richtet den Treiber ein |
| Sprachen | Deutsch, Französisch, Italienisch, Englisch |

| | |
|---|---|
| ![SuiCalendar in der Wochenansicht](quellen/homepage/bilder/de/kalender.webp) | ![Einstellungen, Seite „Wiederherstellung“ mit früheren Ständen und dem Werkzustand](quellen/homepage/bilder/de/wiederherstellung.webp) |
| ![Sui-Scanner vor dem ersten Scan](quellen/homepage/bilder/de/scanner.webp) | ![Einstellungen, Seite „Aussehen“: sieben Designs, hell oder dunkel, Glas und Symbole](quellen/homepage/bilder/de/aussehen.webp) |

## Updates
Installierte Systeme holen die eigenen Pakete unterschrieben von `https://update.linux-tools.ch/debian` (Projekt [suissetux/updates](https://github.com/suissetux/updates)). Alles Übrige kommt direkt von Debian und den Herstellern.

## Aufbau
- `quellen/`: Quelltext der eigenen Programme, der Desktop-Oberfläche, des Installers und der Grafik
- `quellen/Logo/`: das Logo in allen Fassungen, erzeugt mit `werkzeug/logo-bilder`
- `pakete/`: Rezepte für die Pakete, gebaut mit `pakete/bauen.sh`
- `iso/`: Bau der ISO
- `kalender/`: SuiCalendar
- `listen/`: welche Pakete installiert werden
- `werkzeug/`: Hilfen für Bau und Prüfung
- `quellen/homepage/`: die Homepage, gebaut mit `werkzeug/homepage`

Gebaut wird alles in einem Debian-13-Baum: `werkzeug/werk pakete/bauen.sh`, danach `iso/bauen.sh`. Zum Unterschreiben braucht es einen eigenen Schlüssel.

## Lizenz und Herkunftsvermerk
Die eigenen Programme sind freie Software: **GPL-3.0-or-later** (`LICENSE`) mit den Zusatzbedingungen in [`LIZENZ-ZUSATZ.md`](LIZENZ-ZUSATZ.md), soweit in einem Ordner nichts anderes steht. Sie dürfen sie verwenden, weitergeben, verändern und forken. Bedingung: Jede Kopie und jede veränderte Fassung behält den Vermerk

> Original: SuisseTux, https://github.com/suissetux/suissetux

und ist als verändert gekennzeichnet. Wer den Vermerk entfernt, verliert diese Rechte.

## Fremder Quelltext
KWin und Qt sind in `quellen/kwin/versionen` mit Fassung und Bezugsort festgehalten; die Quellen liegen bei [KDE](https://download.kde.org) und [Qt](https://download.qt.io). `werkzeug/kapsel` lädt und prüft sie, `werkzeug/kapsel-bauen` baut sie, Anpassungen liegen in `quellen/kwin`. Die Lizenzen aller eingebauten Bibliotheken liegen in jedem Paket unter `/usr/share/doc`.

#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# ausliefern.sh <bau-port> <ziel-port>: baut den Dienst (mit Testschaltern) und die Oberfläche in der Bau-VM und startet beide in der Installer-VM neu
cd "$(dirname "$0")"; ./bau.sh $1 build --release -p suissetux-installer -p suissetux-installd --features suissetux-installd/pruefung | grep -A8 -E '^(error|warning)|Finished'
../vm/s $1 'cd /root/i/target/release; tar cf - suissetux-installer suissetux-installd' | tar -C aus -xf - || exit 1
[ $2 ] && { ../vm/s $2 'systemctl stop suissetux-installer suissetux-installd'; tar -C aus -cf - . | ../vm/s $2 'tar -C /usr/bin --no-same-owner -xf -; systemctl start suissetux-installd; sleep .3; systemctl start suissetux-installer; sleep 1.5; systemctl is-active suissetux-installd suissetux-installer'; }

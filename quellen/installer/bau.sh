#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# Überträgt den Quelltext in die Bau-VM (/root/i) und baut dort, wenn nötig in der Bauumgebung /b: bau.sh <ssh-port> [cargo-argumente …]
cd "$(dirname "$0")"; p=$1; shift
tar -cf - Cargo.toml Cargo.lock protokoll oberflaeche dienst | ../vm/s $p 'command -v cargo >/dev/null || { mkdir -p /b/root/i; [ -L /root/i ] || { rm -rf /root/i; ln -s /b/root/i /root/i; }; }
  mkdir -p /root/i/; cd /root/i; rm -rf oberflaeche/{ui,src,sprachen} dienst/src protokoll/src; tar --no-same-owner -xf -; find oberflaeche dienst protokoll -type f -exec touch {} +'
../vm/s $p "b='cd /root/i; export CARGO_TERM_COLOR=never; cargo $* 2>&1'; if command -v cargo >/dev/null; then sh -c \"\$b\"; else arch-chroot /b sh -c \"\$b\"; fi" | grep -vE '^ *(Compiling|Downloading|Downloaded|Blocking|Updating|Locking|Adding|Running|Doc-tests)|^$'
../vm/s $p 'cat /root/i/Cargo.lock' > /tmp/.lock.$$ && [ -s /tmp/.lock.$$ ] && cat /tmp/.lock.$$ > Cargo.lock; rm -f /tmp/.lock.$$

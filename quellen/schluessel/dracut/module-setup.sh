#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# dracut-Modul: Platte mit Sicherheitsschlüssel entsperren (Fingerabdruck, PIN oder Berührung), danach immer das Passwort
check() { require_binaries cryptsetup fido2-token systemd-cryptsetup systemd-ask-password || return 1; return 0; }
depends() { echo "systemd-cryptsetup systemd-ask-password fido2 plymouth"; }
installkernel() { hostonly='' instmods usbhid hid_generic uhid xhci_pci xhci_hcd ehci_pci; }
install() {
    inst_multiple cryptsetup fido2-token systemd-cryptsetup systemd-ask-password
    inst_simple /usr/lib/suissetux/entsperren
    inst_simple /usr/lib/suissetux/schluessel-initramfs.conf /etc/systemd/system/systemd-cryptsetup@.service.d/50-suissetux-schluessel.conf
}

#!/bin/bash
# SuisseTux: findet das Installationsmedium auch als ISO-Datei auf einem Stick und meldet sich, wenn es fehlt. Nur im Startabbild des Mediums.
check() { return 0; }
depends() { echo systemd dmsquash-live; }
installkernel() { hostonly='' instmods loop isofs exfat vfat ntfs ext4 xfs btrfs nls_utf8 nls_cp437 nls_iso8859-1; }
install() {
    inst_multiple blkid losetup mount umount modprobe udevadm
    inst_binary "$moddir/medium-suche" /usr/lib/suissetux/medium-suche
    inst_simple "$moddir/suissetux-medium.service" /usr/lib/systemd/system/suissetux-medium.service
    $SYSTEMCTL -q --root "$initdir" add-wants initrd.target suissetux-medium.service
}

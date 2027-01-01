#!/bin/bash
# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
# iso/abbild.sh <live-baum> <ziel.iso>: macht aus dem Live-Baum ein startfähiges Medium (UEFI, Secure Boot über Debians Shim). Läuft in werkzeug/ns.
set -e; cd "$(dirname "$0")/.."; . werkzeug/umgebung; R=$1 Z="$2" I=/tmp/sxdeb-bau/isowurzel E=/tmp/sxdeb-werkzeug/efi/usr/lib K=$(ls $1/usr/lib/modules | sort -V | tail -1)
rm -rf $I; mkdir -p $I/{EFI/BOOT,boot/grub,LiveOS,.disk}
cp $E/shim/shimx64.efi.signed $I/EFI/BOOT/BOOTX64.EFI; cp $E/shim/mmx64.efi.signed $I/EFI/BOOT/mmx64.efi; cp $E/grub/x86_64-efi-signed/gcdx64.efi.signed $I/EFI/BOOT/grubx64.efi
cp iso/start/grub.cfg $I/boot/grub/grub.cfg; cp iso/start/grub.cfg $I/boot/grub/loopback.cfg; echo "SuisseTux $(date +%Y.%m.%d)" > $I/.disk/info
A=$I/boot/grub/themes/suissetux; mkdir -p $A/icons; cp quellen/boot/grub/{theme-3.txt,hintergrund.png,kopf.png,deckel.png,mitte.png,kasten-3.png,wahl_*.png} iso/start/bilder/hinweis.png iso/start/bilder/start.png $A/; cp iso/start/bilder/sx-*.png $A/icons/
[ -f iso/start/LIESMICH.txt ] && cp iso/start/LIESMICH.txt $I/
cp $R/boot/vmlinuz-$K $I/boot/vmlinuz; cp ${INITRD:-$R/boot/initrd.img-$K} $I/boot/initrd
mksquashfs $R $I/LiveOS/squashfs.img -comp zstd -Xcompression-level ${STUFE:-19} -b 1M -noappend -no-progress -wildcards -e 'boot/initrd*' 'proc/*' 'sys/*' 'run/*' 'tmp/*' 'dev/*' 'var/cache/apt/archives/*' 'var/lib/apt/lists/*' > /dev/null
truncate -s 8M $I/../efi.img; mkfs.fat -F12 -n SUISSEEFI $I/../efi.img >/dev/null; mcopy -s -i $I/../efi.img $I/EFI ::/
mmd -i $I/../efi.img ::/boot ::/boot/grub ::/boot/grub/x86_64-efi; mcopy -i $I/../efi.img iso/start/efi-grub.cfg ::/boot/grub/x86_64-efi/grub.cfg
xorriso -as mkisofs -quiet -iso-level 3 -full-iso9660-filenames -joliet -joliet-long -rational-rock -volid SUISSETUX -appid "SuisseTux Installation" -partition_offset 16 -append_partition 2 0xef $I/../efi.img -appended_part_as_gpt \
 -eltorito-alt-boot -e --interval:appended_partition_2:all:: -no-emul-boot -isohybrid-gpt-basdat -o "$Z" $I
ls -la "$Z"; rm -rf $I $I/../efi.img

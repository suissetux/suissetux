# Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
cd /tmp/pr; pkill -u test -f "[n]achbau.py"
python3 nachbau.py 127.0.0.1 60000 "Brother USB" e3248000-80ce-11db-8000-3c2af4000001 lo 5 >nb1.log 2>&1 &
sleep 1; cat nb1.log; echo "== Sui-Scanner"; timeout 40 suiscanner scan --listdevices --driver sane | grep -v test; echo "== scanimage"; scanimage -L 2>/dev/null | grep -v test: | cut -c1-120
for q in feeder auto auto glass; do rm -f u.pdf; A=$(date +%s%N); timeout 60 suiscanner scan --driver sane --device brother --source $q --dpi 100 -o u.pdf 2>&1 | tail -2; echo "$q: $(( ($(date +%s%N)-A)/1000000 )) ms $(pdfinfo u.pdf 2>/dev/null | grep Pages)"; [ $q = feeder ] && curl -s -X PUT http://127.0.0.1:60000/4; done

OpenCV 4.10.0+dfsg-7ubuntu5, statische Bibliotheken und Kopfdateien aus den signierten Paketen libopencv-*-dev von Ubuntu, unverändert (`dpkg --verify`).
Einzig `opencv_modules.hpp` ist gekürzt. Es ist die Fassung, mit der Treiber und Schwellwert am echten Sensor gemessen wurden.
Grund: Das OpenCV von Arch wechselt seine Versionsnummer oft und zieht über 100 MB nach; der Treiber fiele nach Updates aus.

# Sui-Scanner und NAPS2 im Vergleich

Sui-Scanner beruht auf [NAPS2](https://github.com/cyanfish/naps2) von Ben Olden-Cooligan und Mitwirkenden (GPL 2 oder neuer), Stand master 9.0b1 vom Dezember 2026. Es ist eine veränderte Fassung in Rust, nicht das Original. Diese Liste nennt jede Funktion, die das Original unter Linux hat, die Fundstelle dort und den Stand bei uns.

**Stand:** `ja` = nachgebaut und durch einen Test oder ein geprüftes Bild gedeckt · `ja, ungeprüft` = gebaut, auf dem Baurechner aber nicht prüfbar (Gerät, Programm oder Desktop fehlt) · `anders` = vorhanden, mit genanntem Unterschied · `nein` = fehlt, mit Grund.

## Scannen

| Funktion | Original | Stand | Bemerkung |
|---|---|---|---|
| SANE-Treiber, eigener Prozess | `NAPS2.Sdk/Scan/Internal/Sane/*`, `WorkerScanBridge.cs` | ja | Geprüft mit dem Prüfgerät `test` von SANE und einem nachgestellten Brother MFC-L2960DW (USB über `ipp-usb` und Netzwerk), nicht mit einem echten Gerät. Findet `airscan` dasselbe Gerät wie der alte Treiber `escl`, fällt `escl` weg: Er hört beim Einzug oft nach einer Seite auf. Ändert sich die Gerätenummer nach dem Einstecken, wird das Gerät am Namen wiedererkannt |
| Quelle „Automatisch“ | – | neu | Vorgabe: Liegt Papier im Einzug, nimmt er den Einzug, sonst das Glas. Die Namen der Quellen aller Marken aus NAPS2 sind als Prüfung hinterlegt (`quellen_aller_marken`) |
| Optionen des Treibers finden (auch übersetzte Namen) | `SaneOptionMatchers.cs`, `SaneOptionTranslations.cs` | ja | |
| 16 Bit je Farbe | `SaneScanDriver.cs` | anders | wird auf 8 Bit gekürzt |
| Eigene SANE-Optionen (`KeyValueOptions`) | `KeyValueScanOptions.cs` | ja | wie im Original nur in der Profildatei, ohne Oberfläche |
| ESCL-Treiber (AirScan, Mopria) | `NAPS2.Escl/Client/*`, `EsclScanDriver.cs` | ja | Gegen eigenen Prüfserver, gegen die eigene Freigabe und gegen 19 nachgestellte Geräte geprüft (`einzug_wie_echte_geraete`). Brother: kurze Pause vor der nächsten Seite, sonst meldet das Gerät zu früh „fertig“ (bekannt aus `sane-airscan`) |
| HTTPS, Rückfall auf HTTP, Sicherheitsregeln | `EsclSecurityPolicy.cs`, `EsclClient.cs` | ja | |
| Suche im Netz (mDNS) | `EsclServiceLocator.cs` | ja | |
| Adresse von Hand | `ManualIpForm.cs` | ja | |
| WIA, TWAIN, Apple | `Wia`, `Twain`, `Apple` | nein | gibt es nur unter Windows und macOS |
| Fehler des Scanners in klaren Worten | `NAPS2.Sdk/Scan/Exceptions/*` | ja | mit „Nochmals“ |
| Fortschritt und Abbrechen | `ScanOperation.cs`, `ProgressEstimator.cs` | ja | |
| Scanner wählen, Liste oder Kacheln | `ChooseDeviceForm.cs` | ja | Symbolbilder der Geräte aus dem Netz werden nicht geladen, es gibt ein eigenes Symbol |
| „Immer fragen“ und Gerät merken | `ScanPerformer.cs`, `DeviceChoice.cs` | ja | |

## Profile

| Funktion | Original | Stand | Bemerkung |
|---|---|---|---|
| Anlegen, ändern, löschen, Standard | `ProfilesForm.cs`, `ProfileManager.cs` | ja | |
| Reihenfolge, Kopieren und Einfügen | `ProfilesForm.cs`, `ProfileTransfer.cs` | anders | Pfeilknöpfe statt Ziehen, „Kopie anlegen“ statt Zwischenablage |
| Name, Quelle, Seitengrösse, Auflösung, Farbtiefe, Ausrichtung, Verkleinern | `EditProfileForm.cs` | ja | Auswahl richtet sich nach dem Gerät |
| Eigene Seitengrösse und Auflösung | `PageSizeForm.cs`, `ResolutionForm.cs` | ja | |
| Seitengrösse nach Land | `ScanProfile.cs` | ja | |
| Helligkeit, Kontrast | `EditProfileForm.cs` | ja | |
| Bildqualität, beste Qualität | `AdvancedProfileForm.cs` | ja | |
| Leere Seiten weglassen, mit Schwellen | `BlankDetectionImageOp.cs` | ja | |
| Gerade richten | `Deskewer.cs` | anders | eine ganz leere Seite bleibt gerade; im Original kann sie um 20° kippen |
| Ränder abschneiden | `EdgeDetectionImageOp.cs` | ja | |
| Weissabgleich | `WhiteBlackPointOp.cs`, `BilateralFilterOp.cs` | ja | |
| Auf Seitengrösse strecken oder schneiden | `RemotePostProcessor.cs` | ja | |
| Rückseiten drehen | `LocalPostProcessor.cs` | ja | |
| Versatz, Helligkeit nach dem Scannen, WIA- und TWAIN-Fassung | `AdvancedProfileForm.cs` | nein | gelten im Original nur für Windows |
| Automatisch speichern, Pfad erfragen, Trennung, danach leeren | `AutoSaveSettingsForm.cs`, `AutoSaver.cs` | ja | |
| Profilleiste an der Seite | `Sidebar.cs` | anders | feste Breite |
| Gesperrte Profile und Vorgaben des Administrators (`appsettings.xml`) | `ProfileManager.cs`, `Naps2Config.cs` | nein | für Firmennetze, hier nicht vorgesehen |

## Stapel, Trennblätter, beidseitig

| Funktion | Original | Stand | Bemerkung |
|---|---|---|---|
| Stapelscan: einmal, mit Pause, mit Rückfrage | `BatchScanForm.cs`, `BatchScanPerformer.cs` | ja | |
| Ziel: Liste, eine Datei, mehrere Dateien | `BatchOutputType.cs` | ja | |
| Trennen je Scan, je Seite, am Trennblatt | `SaveSeparatorHelper.cs` | ja | |
| Trennblatt erkennen (Patch-T) | `BarcodeDetector.cs` (ZXing) | anders | eigene Erkennung nur für diesen Strichcode |
| Trennblatt zum Drucken | Link auf naps2.com | anders | eigenes PDF aus dem Programm |
| Von Hand beidseitig mit Vorschau | `ManualDuplexForm.cs` | ja | |
| Verschränken und aufheben, je auch umgekehrt | `ImageListMutation.cs` | ja | |

## Seiten

| Funktion | Original | Stand | Bemerkung |
|---|---|---|---|
| Miniaturen, Grösse stufenlos, Seitenzahlen | `ThumbnailController.cs`, `ThumbnailSizes.cs` | ja | nur sichtbare Zeilen werden gezeichnet |
| Auswählen mit Maus und Tasten | `UiImageList.cs`, `ImageListActions.cs` | ja | |
| Umordnen durch Ziehen und mit Tasten | `DesktopForm.cs` | ja | |
| Reihenfolge umkehren, alle oder Auswahl | `ImageListMutation.cs` | ja | |
| Rückgängig und Wiederholen | `UndoStack.cs` | ja | auch Hinweis nach dem Umordnen; Löschen lässt sich wie im Original nicht zurücknehmen |
| Kopieren und Einfügen, auch mit anderen Programmen | `ImageClipboard.cs` | ja, ungeprüft | über `wl-copy` und `wl-paste` |
| Vorschau daneben und in eigenem Fenster | `PreviewPane.cs`, `PreviewForm.cs` | ja | Breite lässt sich ziehen |
| Vergrössern, ganze Seite, Originalgrösse, Blättern | `PreviewPane.cs` | ja | |
| Dateien ins Fenster ziehen | `DesktopForm.cs` | nein | das Fenstergerüst (winit) kann das unter Wayland nicht; dafür „Öffnen“, Einfügen und „Öffnen mit“ |
| Wiederherstellen nach Absturz | `NAPS2.Lib/Recovery/*` | ja | |
| Seiten behalten bis zum nächsten Start | `RecoveryManager.cs` | ja | |

## Bearbeiten

| Funktion | Original | Stand | Bemerkung |
|---|---|---|---|
| Drehen links, rechts, 180°, frei, gerade richten | `RotateEditor.cs`, `RotationTransform.cs`, `DeskewOperation.cs` | ja | |
| Zuschneiden, auch automatisch, letzte Auswahl gemerkt | `CropEditor.cs` | ja | Pfeiltasten wie im Original |
| Helligkeit und Kontrast | `BrightContEditor.cs` | ja | |
| Farbton und Sättigung | `HueSatEditor.cs` | ja | |
| Schwarzweiss mit Schwelle | `BlackWhiteEditor.cs` | ja | |
| Schärfen | `SharpenEditor.cs` | ja | |
| Dokument verbessern | `CorrectionTransform.cs` | ja | |
| Verkleinern (Auflösung, Masse, Farbtiefe, JPEG) | `CompressEditor.cs` | ja | |
| Seite teilen | `SplitEditor.cs` | ja | |
| Seiten zusammenfügen | `CombineEditor.cs` | ja | |
| Auf alle ausgewählten anwenden | `UnaryImageEditor.cs` | ja | |
| Bearbeitung zurücksetzen | `ImageListMutation.cs` | ja | |
| Bearbeiten mit anderem Programm | `EditWithController.cs`, `ExternalEditorSession.cs` | ja, ungeprüft | das Zurücklesen ist geprüft, das Starten eines Programms nicht |
| Editoren | eigene Fenster | anders | als Fläche im Hauptfenster |

## Öffnen und Speichern

| Funktion | Original | Stand | Bemerkung |
|---|---|---|---|
| PDF öffnen, auch mit Passwort | `PdfImporter.cs`, `PdfPasswordForm.cs` | ja | Seiten mit nur einem Bild werden ohne Verlust übernommen, andere zeichnet poppler statt pdfium |
| Bilder öffnen: JPEG, PNG, BMP, GIF, WebP, TIFF mit mehreren Seiten, ZIP | `ImageImporter.cs`, `FileImporter.cs` | anders | JPEG 2000 und JPEG XL fehlen |
| Als PDF speichern, alle oder Auswahl | `SavePdfOperation.cs`, `PdfExporter.cs` | ja | mit `pdfinfo`, `pdfimages`, `pdftoppm` und Ghostscript geprüft |
| Titel, Autor, Thema, Stichworte | `PdfMetadata.cs` | ja | auch mit Platzhaltern |
| Passwörter und Rechte | `PdfEncryption.cs` | ja | |
| PDF/A-1b, 2b, 3b, 3u | `PdfAHelper.cs` | ja, ungeprüft | Aufbau nachgebildet, eigenes sRGB-Profil; ein Prüfprogramm wie veraPDF fehlte |
| JBIG2 für Schwarzweiss | `PdfExporter.cs` | ja | |
| Durchsichtige Bilder im PDF | `PdfExporter.cs` | anders | auf Weiss gelegt statt als Maske |
| Bilder speichern: JPEG, PNG, BMP, TIFF | `SaveImagesOperation.cs` | anders | JPEG 2000 und JPEG XL fehlen |
| TIFF mit mehreren Seiten, LZW, CCITT 4, ohne | `ITiffWriter.cs` | ja | |
| Dateinamen mit Platzhaltern und Zähler | `NameManager.cs`, `PlaceholdersForm.cs` | ja | |
| Jede Seite einzeln, ohne Nachfrage, danach leeren | `PdfSettings.cs`, `ImageSettings.cs` | ja | |
| Überschreiben, auslassen, nochmals versuchen | `OverwriteMode.cs`, `WriteAccessManager.cs` | ja | |
| Meldung nach dem Speichern mit „Öffnen“ | `SaveNotificationView.cs` | ja | |

## Texterkennung, E-Mail, Drucken, Freigabe

| Funktion | Original | Stand | Bemerkung |
|---|---|---|---|
| Durchsuchbares PDF mit Tesseract | `TesseractOcrEngine.cs`, `PdfExporter.cs` | ja, ungeprüft | mit einem Ersatzprogramm geprüft, nicht mit dem echten Tesseract |
| Mehrere Sprachen, schnell oder genau | `OcrSetupForm.cs`, `OcrMultiLangForm.cs` | anders | „Beste“ erscheint nur, wenn die Sprachdaten da sind |
| Sprachen nachladen | `OcrDownloadForm.cs` | anders | über Pakete von Debian statt eigenen Download |
| Gleich nach dem Scannen, vorher aufhellen | `OcrOperationManager.cs` | ja | |
| E-Mail mit Thunderbird oder Mailprogramm des Systems | `ThunderbirdEmailProvider.cs`, `EmailProviderForm.cs` | ja, ungeprüft | |
| E-Mail über Gmail oder Outlook im Web | `ImportExport/Email/Oauth/*` | nein | braucht Zugangskennungen des Herstellers bei Google und Microsoft |
| Drucken | `IScannedImagePrinter.cs` | ja, ungeprüft | eigener Dialog, über CUPS |
| Scanner im Netz freigeben | `ScannerSharingForm.cs`, `NAPS2.Escl.Server/*` | ja | ab Werk aus; ohne Passwort wie im Original |
| Freigabe als Dienst | `SharedDeviceManager.cs` | ja, ungeprüft | Dienst des Benutzers in systemd |
| Eigenes Zertifikat für die Freigabe aus Datei | `CommonConfig.EsclServerCertificatePath` | nein | es wird immer ein eigenes erzeugt |

## Oberfläche und Einstellungen

| Funktion | Original | Stand | Bemerkung |
|---|---|---|---|
| Gemeinsames Einstellungsfenster | `CombinedSettingsForm.cs` | anders | wirkt sofort und wird immer gemerkt |
| Werkzeugleiste anpassen | `ToolbarSettingsPanel.cs` | ja | Ort der Leiste ist fest oben |
| Tastenkürzel anpassen | `KeyboardShortcutsPanel.cs` | ja | |
| Verhalten der Knöpfe „Scannen“ und „Speichern“ | `GeneralSettingsPanel.cs` | ja | |
| Hell, dunkel, wie System | `AppTheme.cs` | ja | folgt dem Desktop |
| Nur ein Fenster | `ProcessCoordinator.cs` | ja, ungeprüft | über D-Bus |
| Sprache wählen | `DesktopForm.cs` | anders | gilt die Sprache des Systems: Deutsch, Französisch, Italienisch, Englisch; das Original kann rund 40 |
| Fehlerprotokoll | `NLogConfig.cs`, `AboutForm.cs` | ja | |
| Updates, Spenden- und Bewertungshinweis | `UpdateNotification.cs` und andere | nein | Updates kommen mit dem System; Spenden bitte direkt an NAPS2 auf naps2.com |

## Befehlszeile

`suiscanner scan …` entspricht `naps2 console …` (`AutomatedScanning.cs`, `AutomatedScanningOptions.cs`). Alle Schalter des Originals gibt es mit gleichem Namen, ausser:

| Schalter | Stand | Bemerkung |
|---|---|---|
| `--install` | nein | Sprachen kommen aus Paketen von Debian |
| `--importpassword` | anders | Passwörter wären in der Prozessliste sichtbar; dafür `--importpasswordfile` oder die Umgebungsvariable `SUISCANNER_PDF_PASSWORT` |
| `--progress` | anders | Prozent auf der Befehlszeile statt eines Fensters |
| `--autosend`, `--silentsend` | nein | gehören zu Gmail und Outlook im Web |

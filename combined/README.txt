WARTALES   /   PHOTOMODE + DEVMENU   /   COMBINED TEST 8
Windows x64, .NET Framework 4.8. Einzelspieler. Unsignierter Testbuild.
Schutzfunktionen aktiviert lassen. Bei einer Warnung abbrechen.
SHA256SUMS.txt mit dem GitHub-Actions-Protokoll vergleichen.
Prüfsummen bestätigen die Integrität, nicht die Sicherheit.

INSTALLATION
1. Wartales schließen, Spielstand sichern und die ZIP vollständig in
   einen eigenen Ordner entpacken. Photomode als Unterordner behalten.
2. Wartales-Setup.exe doppelklicken. Kein PowerShell-Skript erforderlich.
   Spielordner mit hlboot.dat und res.pak auswählen. Etwa 1 GB freihalten.
3. Bestehende Kampagne: Option 2. Neue Kampagne mit Checkbox: Option 1.
   Erst "Nur prüfen", dann "Weiter" und die geplanten Änderungen lesen.
   Erst nach Bestätigung werden die Dateien im Spielordner ersetzt.
4. Vorhandene Originalbackups unbedingt behalten. Keine alte CMD starten.

Die EXE prüft und bearbeitet lokale Kopien von hlboot.dat und res.pak.
Sie bearbeitet keine Spielstände. Die DLL wird von Wartales für den
Fotomodus geladen und greift in die Darstellung des Spiels ein.
Kompatible DLLs der Tests 3, 5, 6 und 7 bleiben erhalten. Die Test-4-DLL
wird vor dem Austausch als dinput8.dll.before-test7.bak gesichert.
Unbekannte DLLs werden nicht überschrieben.

OPTION 3 / WIEDERHERSTELLUNG
Stellt die ursprüngliche hlboot.dat und das gesicherte res.pak wieder her.
Photomode bleibt installiert. Optionen 4/5 stellen DevMenu v0.18 wieder her.
Für eine vollständige Entfernung danach bei beendetem Spiel die von
dieser Mod installierte dinput8.dll separat aus dem Spielordner nehmen.
Spielstände bleiben erhalten, einschließlich begonnener Quests.
Backups: res.pak.septelle-test3.bak und hlboot.dat.devmenu.390d66628b94.bak.
Keine alten Sicherungen über eine neuere Spielversion kopieren.

TEST 3 OHNE QUESTÄNDERUNGEN
Option 1/2 kombiniert Photomode #68 mit DevMenu v0.18.
Nur zehn zusätzliche Armour Layers im Gegenstandsmenü (Strg+I).
Keine Freischaltung von Septelle oder anderen alten Pfadquests.
Kein eigenes Questmenü. Strg+J und Strg+F11 sind dafür nicht mehr belegt.
F10 Fotomodus, F8 Karte, Num 5 Kamera zurücksetzen, Num / Grablicht
im Fotomodus und Konsole außerhalb. Strg+C bleibt im Lager erhalten.

Bei Test 3 bis 7 die Originalbackups im Spielordner behalten.
Das Setup setzt die Weltdateien im Archiv auf den Stand des Backups.
Bereits aktive oder abgeschlossene Quests und Belohnungen im Spielstand
werden nicht entfernt. Für eine Kampagne ohne diesen Fortschritt einen
Spielstand von vor der Aktivierung laden.

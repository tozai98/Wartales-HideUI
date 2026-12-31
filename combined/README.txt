WARTALES   /   PHOTOMODE + DEVMENU   /   COMBINED TEST 9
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
Kompatible DLLs der Tests 3, 5, 6, 7 und 8 bleiben erhalten. Die Test-4-DLL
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

TEST 9 / PFADSTUFE 3
Mit Option 1 oder 2 und aktiviertem Häkchen werden beim Initialisieren
der Welt die vier alten Pfade unabhängig voneinander geprüft. Ab Stufe 3
erscheint der Auftrag für den jeweiligen Treffpunkt. Falls nötig die
Weltkarte neu laden. Keine zusätzliche Taste, kein Questmenü, keine
separate Briefbenachrichtigung. Bereits begonnene und abgeschlossene
Reihen werden nicht neu gestartet.

Crime and Chaos           Gosenberg-Grenze in Tiltren (Septelle)
Mysteries and Wisdom      Edoran-Grenze (Professor Hermann)
Trade and Craftsmanship   Taverne in Stromkapp
Power and Glory           Taverne in Marheim (Brotherhood)

Die Brotherhood-Schwelle ist eine Testannahme. Aktuelle Pfadquests
ab Level 8 bleiben unverändert. Strg+I enthält zehn Armour Layers.

ZURÜCK ZU TEST 8
Diesen Test-9-Installer erneut öffnen und dieselbe Option 1 oder 2
wählen. Häkchen entfernen und mit Weiter bestätigen. Der Installer
stellt die Ressourcen von Test 8 wieder her. Bereits gespeicherte
Questfortschritte bleiben im Spielstand. Für vollständige Rückkehr
die vor dem Test angelegte Spielstandkopie laden.

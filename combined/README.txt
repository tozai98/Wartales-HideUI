WARTALES   /   PHOTOMODE + DEVMENU   /   COMBINED TEST 7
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
Kompatible DLLs der Tests 3, 5 und 6 bleiben erhalten. Die Test-4-DLL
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

STRG+J
Auf der Weltkarte im Einzelspieler eine Pfadquest auswählen. Der Start
wird direkt angefordert. Erneut öffnen für eine weitere Quest.
Strg+C bleibt für Confessions im Lager reserviert.

CTRL+J - PATH QUESTS
On the single-player world map, press Ctrl+J. Choose a quest to start
it immediately. Reopen for another quest. Ctrl+J and Close dismiss the
menu. [Active] and [Done] entries cannot restart a quest.
Ctrl+C remains Confessions in camp. The old Windows popup was removed.
The menu uses the game's own MenuAdmin window and buttons.
1. Crime - Gosenberg border in Tiltren (Septelle)
2. Knowledge - Edoran border (Professor Hermann)
3. Trade - Stromkapp tavern
4. Might - Marheim tavern
Original introductory chapters only. Later quest stages are experimental.

SEPTELLE - THE BARON'S TALE
Select The Baron's Tale I, then visit the Gosenberg border in Tiltren.
- Speak to the bandit there and accept the job.
- Recruit Septelle at Tiltren Jail for 75 Krowns.
- With her accompanying you, win two fights against guard patrols or
  militia in Tiltren. Follow her dialogue and wait for Perault's message.
- Meet Lieutenant Perault west of Stromkapp and win the encounter.
- Return to the original bandit and finish both conversations.
The original reward entries are PathCrimeM1 (RecipeOilProcPoison1)
and 100 Influence. No steps or rewards are automatically completed.
If progression stalls, report the last dialogue, marker and region.
The archived chain is experimental and has not been played end to end.

CTRL+I AND PHOTOMODE
Ctrl+I now also lists ten formerly hidden armour layers. Ordinary filters
still apply. No extra Cut Content menu, forge bundles or hidden tools.
F10 Photomode. Num / cycles tomb light in Photomode, otherwise console.
Num 5 reset. Camera, F6/F7 previews and F8 map reveal retain Test 2 controls.


WARTALES - PHOTOMODE + DEVMENU - COMBINED TEST 6
Single-player test. Use a copy of your save. World changes can persist.

BEFORE INSTALLATION
Keep browser and antivirus protections enabled. Stop if a warning occurs.
This is an unsigned test build. SHA256SUMS.txt checks integrity only.
Compare with the SHA256 values in the GitHub Actions packaging log.
Setup respects local PowerShell policy. It does not install the DLL.
The DLL enables Photomode by loading with Wartales and hooking game
functions. The installer changes hlboot.dat and res.pak for DevMenu,
four Path quests and ten armour layers. Game outputs match Test 5.
For a preview before copying the DLL, copy only the CMD and PS1 files
to the game directory. Choose P for a check of option 2. Temporary
copies are removed after the check. No game files or backups are changed.
For options 1-5 review the current and target hashes before typing YES.
Any other answer cancels. No confirmation is needed if already current.

INSTALL OR UPGRADE FROM TEST 1/2/3/4/5
1. Close Wartales and back up your saves and any installed dinput8.dll.
2. Extract into the game directory containing hlboot.dat and res.pak.
   Keep the existing original DevMenu backup. Allow about 1 GB free.
3. Run Wartales-Combined-Test.cmd and choose 1 (new-game developer
   checkbox) or 2 (always enabled, including existing single-player saves).
   Installing only the DLL will not apply the quest or inventory changes.
4. Launch the game and load a test save.
   Keep res.pak.septelle-test3.bak if upgrading from Test 3, 4 or 5.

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

RESTORE
Run this Test 6 installer again before removing it. Option 3 restores
original bytecode, 4/5 restore standalone DevMenu checkbox/always-on.
All three restore the pre-test archive if its backup is present.
Backups: res.pak.septelle-test3.bak and hlboot.dat.devmenu.390d66628b94.bak.
Never replace an updated game archive with an older backup. The installer
checks the backup and refuses conflicting changes. Restore your previous
DLL separately. Use your pre-test save to undo campaign progress.


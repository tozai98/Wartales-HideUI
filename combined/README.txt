WARTALES - PHOTOMODE + DEVMENU - COMBINED TEST 2

Experimental single-player build: Photomode #68 + DevMenu v0.18.
The standalone mods and their original GitHub branches have not changed.
The installer accepts only the verified December 22, 2026 game bytecode
and the exact corresponding standalone or combined DevMenu variants.
Test 1 can be upgraded directly with installation option 1 or 2.

INSTALLATION
1. Close Wartales and back up your saves. Use a disposable/copy save.
2. Back up your currently installed dinput8.dll outside the game folder.
3. Extract all files from this archive into the game installation folder
   containing hlboot.dat. Use the combined dinput8.dll, not two DLLs.
4. Run Wartales-Combined-Test.cmd. Select option 1 for the new-game
   developer menu checkbox, or option 2 for always-enabled DevMenu
   (including existing single-player saves).
5. Start Wartales normally.

CONTROLS
F10           Toggle Photomode.
Num /         In Photomode: cycle tomb directional light (off + 8 angles).
              Outside Photomode: reserved for the native DevMenu console.
Num 5         Reset camera.
Num 2/4/6/8   Existing camera movement.
Num 7/9       Existing pitch controls.
Num +/-       Existing zoom controls.
Page Up/Down  Existing vertical camera controls.
F6/F7         Existing portrait/wide character viewer.
F8            Map reveal toggle.
F9            Unassigned.
Ctrl+I        Normal DevMenu inventory.
Ctrl+Shift+I  Open the separate Cut Content inventory (hold Shift until open).
              Close it and open with Ctrl+I to return to the normal list.

EXPERIMENTAL HIDDEN CONTENT
The separate Cut Content inventory includes ONLY entries excluded by the
game's hideInCheatMenu flag, excluding forge blueprint bundles. The
remaining native checks (including icon availability and DLC/feature
access) still apply. The normal inventory is unchanged.

Quest, NPC and location activation is planned, not implemented in Test 2.
See CUT-CONTENT-RESEARCH.md in the GitHub branch for verified candidates
and dependencies that still need to be tested.
No items are added automatically. Some hidden items may be unfinished,
nonfunctional or inappropriate for a regular save. Test on a copy only.

RESTORE
Option 3 restores original hlboot.dat (Photomode only).
Option 4 restores standalone DevMenu v0.18 checkbox bytecode.
Option 5 restores standalone DevMenu v0.18 always-enabled bytecode.
For the original standalone Photomode, replace the combined dinput8.dll
with your backed-up original #68 DLL. Remove the DLL if you do not want
Photomode. The installer preserves and verifies the original DevMenu
backup (hlboot.dat.devmenu.390d66628b94.bak). It refuses unknown hashes.
It does not redistribute the complete game bytecode.

TEST STATUS
Both bytecode variants have been independently reproduced and verified
offline against their SHA-256 hashes. The game has not been run with this
test build. Please report any unexpected key behavior or crashes with
wartales_hideui.log. Never use experimental mods on your only save.

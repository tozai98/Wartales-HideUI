# Test 3 - Septelle

The initial prefab-only search missed the prison and border NPCs. Both
are in Tiltren .l3d scenes. The separate Test 2 inventory is retired.
BundleForge inherits Gear, so filtering only the non-gear loop in Test 2
did not exclude these bundles. Test 3 restores the original DevMenu code
and edits only the ten hidden ArmorLayer visibility flags in data.cdb.

The installer replaces the commented Crime Path opening block of
WorldwidePathManager with a guarded one-time mission start. It deliberately
omits the old rank gate and malformed notification call. The other paths,
the current WorldwidePathManager2 and existing quest stages remain intact.

| Stage | Source and transition |
| --- | --- |
| Start | RegionWorldwide.prefab sets pathCrime1Started and targets BorderGosenberg |
| Offer | GosenbergBorderPost.l3d, S1GosenbergBorderPostBandit1 sets pathCrime1Accepted |
| Companion | Prison.l3d, S1PrisonCriminalDaughter1 has Accompany for 75 Gold |
| Patrols | onAccompanyFightEvent counts eligible wins in Alazar_Aneding. Both leader definitions exist in systemic/npcs.prefab |
| Encounter | WorldwidePathManager delays lieutenant notification. Region.prefab contains both roaming groups and dialogue handlers |
| Return | S1CriminalPath1Leader sets pathCrime1Ended after Perault. The border NPCs finish the mission and grant PathCrimeM1 and 100 Influence |

Offline checks cover resource structure and references. In-game outcome,
cutscene assets and old-save behavior still require playtesting.

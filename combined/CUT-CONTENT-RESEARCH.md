# Cut Content: research and implementation status

## Test 2: available

- Ctrl+I: original DevMenu inventory.
- Ctrl+Shift+I: separate cut-only item list, labeled Cut Content.
- Only items with `hideInCheatMenu` enabled, excluding `BundleForge` and
  its descendants; original icon and content-access checks remain.
- The December 15 data snapshot has 81 hidden entries: 46 forge bundles,
  22 base gear templates without icons, 10 armor layers and 3 camp tools.
  The latter 13 are candidates, subject to runtime checks. They are not all
  necessarily removed content. No item is automatically granted.

## Next: curated activation entries

The supplied December 15 game resource snapshot contains surviving old
quest scripts, dialogue data and world variables. The installed December 22
bytecode was analyzed separately. The current live resource version and
the quest chains have not been tested.

| Category | Internal identifier | Evidence | Status |
| --- | --- | --- | --- |
| Quest | `pathCrime1Started` | `WorldwidePathManager` in `RegionWorldwide.prefab` has the Crime Path opening block commented out; original Septelle dialogue survives. | Needs dependency audit. |
| NPC | `S1CriminalPath1Leader` | Hidden roaming NPC; references `S1PrisonCriminalDaughter1`. | Original prison NPC reference not resolved in supplied prefabs; do not activate blindly. |
| NPC | `S1CrimePath1LieutenantLeader` | Hidden Lieutenant Perault with dialogue and fight callbacks. | Dependent on Crime Path progression. |
| Quest / NPC | `pathMight1Started` / `T3TavernPathMightCompanion` | Hidden Brotherhood envoy in `T3Tavern.prefab` has an onInit check for the original world flag and existing mission acceptance script. | Good candidate; test complete quest flow before offering an activation button. |
| Location | `S1PathMight1Lair` | Place data and references survive. The old manager sets visibility from `world.pathMight1Accepted`. | Must be tied to the old quest rather than forcing visibility globally. |
| Quest / NPC | `pathKnowledge1Started` / `S1EdoranBorderPostErudit` | Hidden Professor Hermann in `EdoranBorderPost.prefab`, original flag and acceptance script survive. | Good candidate; check all mission destinations and required item references. |
| Quest | `pathTrade1Started` | Commented Trade Path start block in old manager; world variables remain. | Further dependency audit needed. |

`content/script/Paths.hx` contains an empty initializer. This does not
mean all old quest assets are gone: the old manager and individual prefab
scripts survive. It also does not mean they are currently playable.

## Design for future activation

A dedicated, searchable in-game Cut Content menu should offer Items, Quests,
NPCs and Locations. Each entry must carry its specific identifiers,
dependency checks and activation state. Confirm persistent changes in a
test save before making them available. Avoid bulk unhide: many hidden
entities belong to ordinary quest progression rather than cut content.
Never assume removed dependencies can be restored by setting a flag.

Test 2 does not modify world flags, quests, NPCs, locations or game assets.

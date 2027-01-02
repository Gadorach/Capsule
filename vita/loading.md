# Match and Story transitions

These addresses are for the USA `GG4E08` executable. They identify the
original routines for comparison. The Vita reads the player's regional
assets and uses Capsule's battle plan and simulation.

## Match

1. `8017349C` calls `8017354C` before a 30-tick fade; `80190A74` calls
   `801910B4` before a 60-tick fade. `80042454` and `80042690` queue
   scenery and obstacles. `80040FF4` requests `brif00_mdl.arc` (AFS 2720).
   `8000AF84` submits file work through `8000B1D4`; `8000A3C4` reports
   whether work is outstanding.
2. `8002844C` waits for the stage, installs it, starts the introduction
   with `801999C8(3)` at `80028648`, then calls `80041288` at `8002864C`.
   The latter visits six fighter slots and queues their packages through
   `800410BC`. Drawing and updating continue during the wait.
3. `8019B030` converts the three seconds to 180 ticks. `8019B094` releases
   the timer on expiry or participating controller input. `80199EA8`
   runs the three ten-tick title steps. `80029648` starts the fade in.
   `80029688` checks **both** the file queue and the introduction's pending
   object count (`scene+0x1653`) before the 32-tick fade out.
   On return, `800286FC`–`8002872C` play cue `0x176` and request another
   32-tick fade in. Fighter readiness and the countdown have their own gates.

### Battle music

After the VS fade, `80028884`–`800288DC` dispatches to the mission's
track, Challenge (`800E9D9C`) or Versus (`800E9D38`). Versus picks one
of nine entries at `8031A038`. Challenge checks for a final round first,
then a multiple of five. The USA final track is 31. The other two lists
are at `80434400` (periodic) and `8031A05C` (ordinary).

The Vita uses the disc's regional tables. Quick Versus follows desktop
`GameSession::chosen_music` by taking the battle seed modulo the table
length. Saved-force Versus keeps its existing draw. Challenge follows
`battle_musics.rhai` and keeps one music draw in its setup sequence.
The mixer switches from the VS cue to the prepared battle track on the
handoff to gameplay. Scripted Story music and online room music remain
under their respective mission and screen rules.

### Which borgs appear

`80173788`–`801738C4` and `80191240`–`80191360` walk saved copies in order,
stopping at the first member over budget or the 30-slot limit. The ordinary
Versus CPU branch applies the two-thirds cost before the comparison.
The selection disk can show additional unaffordable copies. VS reads the
resulting battle entries.

`801999C8` requests six miniature rows per seat. `8019B358` checks the
active mask, reads the seat count at `scene+0x5A+seat` and looks up at most
five entries per row. Each 28-byte entry at `scene+0x1E8+seat*0x348`
starts with a family and variant. `80350D0C` maps those to pieces of
`unitall_mdl.arc`. For forms that share an archive, the miniature follows
the form's own number. `8019B4B8` restricts a nonplayer Story seat to the first
icon of its first row. This applies to allies and opponents. The Story
group draw at `80188560` is resolved before `801884D8` records the borg.
`8019A3F0` separately selects the commander label for numbers 1–13.

`8019B718` applies the row translation through the scaled parent matrix
(`80047AA4`) and adds each column's 20.75-unit offset afterwards. Rows
overlap. The renderer submits the actual miniature for each admitted entry;
there is no extra entry for overflow in this path. An original USA Dolphin
capture of a Death Force encounter with Kakeru also shows two individual
black borg miniatures on red discs.

`brif00_mdl.arc` uses exclusion blending for rotating pieces 16 and 17
over the gradient on piece 18. Piece 14 darkens the colour behind the
name strip. Both operations use the source colour directly.

For the random attract battle `80018494` calls `80018678` with eight
members for each of four seats. A fresh Dolphin run from the USA disc
confirmed the staggered rows and CPU signs in front. In that run the
desk faded out through frame 3947, VS became visible at 3972, the screen
darkened again at 4149 and the battle appeared at 4180. These are frame
indices from one capture, not fixed offsets from boot.

## Story

`8017BE78` calls `80181CAC(0)` and schedules map and dialogue resources.
`80043AD0` requests AFS `2503 + index`, starting with `story00_mdl.arc`.
`8017BEF4` checks for pending work; `8017C124` starts a 32-tick fade in.
`8017FBDC` handles the handoff to the battle coordinator `80028264`.

`8017C4C0` opens the location list. `801A9F18` builds up to five rows,
and `8017D234` handles selection. Desktop `campaign_board` fills the list
from open, unfinished missions in Story and from cleared missions in
Replay. On Vita a normal visit starts on the active map with no selector
or raised title. Cross opens the briefing, or offers the unfinished
missions when more than one is open there. Replay shows its list on
entry and retains the selected title on the briefing.

`story_scene.rhai` and `lesson.rhai` use the number of lines including
the disc's final line break to choose the first line's height. Flat text
uses `capsule_screen::board::FLAT_SIZE` (640×448), with 24 units per line
at full size. Its vertical scale is 544/448 on Vita. The horizontal scale
is the width of a 4:3 picture at 544 pixels high divided by 640. Speaker
names, notices and lessons use the same projection.

The mission board has its own VS graphic. `801AA900` builds the panels.
The question mark (piece 157 at `8037B6C4`) shares the second ally's
position with the partner portrait at `8037B688`. `801AB31C` updates
that portrait during partner selection. Enemy slots use the tables at
`8037B6EC` and `8037B73C`; `801AACD4`–`801AAD20` select the commander
image through `8037B7C8`, including the Death Force emblem. The question
mark is separate from the miniature roster drawn over the stage.

`8017CFEC` requests an illustration via `80044920` with the event index
plus one. The table at `802D0B10` refers to the `eyecatch` pictures
(AFS 24–28). This event has its own fade, minimum display time and input
handling. Routine stage, town and menu loads do not select an illustration.

## Force Edit

The USA box light (`801C3028`) advances its material by 0.6 per tick
and wraps at 60. The box cursor (`801C38F8`) advances by one through
100. The ring slot (`801C2360`) advances by 1.25 through 100. The glove
(`801C3550`) and links (`801C2B70`) advance their angle by 2048 units
per tick, a 32-tick sine cycle. These timings agree with `garage_box.rhai`,
`garage_ring.rhai` and `garage_hand.rhai`.

Vita samples each tick of the texture tracks and lights both gloves with
the sampled diffuse and ambient colours. The return half of the sine
cycle reuses the same 17 samples in reverse. Only the wheel's moving
light needs 100 frames of geometry; the stationary wheel is stored once.
The held miniature draws before the glove so that the fingers stay
visible during a pickup, drag or reorder.

As in `gotcha-force-native`'s `ForceEditorScene`, controller input raises
the hand 50 units above the board, plus 30 when carrying. Vita compensates
for horizontal perspective so the lifted hand stays in the highlighted
column on the wide display. Touch uses
the pointer ray's intersection with the board (`y = 0`) for the hand
root. Both modes rotate the miniature to face the camera, with a scale
of 0.75 and a local offset of (0, -50, 0) (USA `803852F4`). The same
touch target drives the highlight, projected order and release.

The USA name call at `801C213C` passes 30 to `801C5600`. `80052344`
indexes a table of 40-byte menu materials at `802D25A8`, distinct from
the eight-byte message colours at `802DC6C8`. Menu material 30 has a
white centre (`#E0E0E0`) and blue outline (`#0050E0`), matching message
colour 2 in all three editions. The selector and editor use that pair.
Message colour 30 remains available for green text with a red outline.

With at least 96 MiB free, the editor and selector decode the stock
miniatures on a worker while the display thread prepares the board.
Both uploads stay on the display thread. Edited archives, low memory
and thread creation failures use sequential loading.

## Force selection

`force_choice_panel.rhai` advances piece 98 of `vsel01_mdl.arc` one
tick at a time through 120 ticks while holding material look 3. The
opaque drum and back plate are interleaved with the lights in the
archive. Draw those two surfaces first, then the translucent gradient
and eleven additive surfaces. Clear their depth before the platform.
The stock surfaces each follow one joint, so Vita stores the geometry
once and applies the relative joint transforms for each tick. The centre
bars on joint 7 roll upward at 1.5 degrees per tick. Their pattern
repeats every 30 ticks. Joint 8 turns the drum at 0.375 degrees per tick.

The name and tilted cost plates use the placements in `force_choice.toml`
and the number and lettering measurements in `force_look.toml`. Piece 110
multiplies the platform colour beneath the miniatures. The regional
button words and purple backing discs are pieces 83, 82, 87 and 54.
Circle, Cross and Triangle use the same rim and ink as the battle HUD.
The selection keeps its 60-tick entrance, four ready ticks and 32-tick
acceptance hold. Battle departure takes 60 ticks; Back and Force Edit
take 30. Unfunded borgs remain shaded on the platform.

## Menu transitions

The title fades to the disc's pale grey (`#E0E0E0`) over 32 ticks for
the main modes. Interior transitions and returns use black. Versus,
Challenge and Force Edit enter over 30 ticks. Force Edit leaves over
60 ticks; Collection uses eight ticks to switch to a data sheet and
the sheet uses 16. The display redraws the outgoing scene during the
fade. Short popups retain their own opening and closing animations.

During an exit, one worker can read the next stock menu scene if the
destination is known and at least 96 MiB of heap remain. This covers the
editor, selector, Collection, Story start and name keyboard. The worker
only handles CPU data. The display thread consumes the matching scene
once, applies its own animation samples and uploads the textures. A
different destination discards the pending data. Edited scenes and
low-memory paths load on demand. Capsule Debug reports `fade_us` and
the additional `wait_us` to join the worker. `CAPSULE_CAPTURE=select_force`
records the start, midpoint and end of the editor transitions.

Force Edit and the selector pass ownership of the uploaded `unitall`
pieces between them on the display thread. Only missing pieces need a
new decode. The set belongs to that trip through the selector, so it
cannot leak into another file or battle. The same stock and heap checks
as the worker path apply.

## Menu references

For each layout change, capture desktop Capsule at its default window
size (960×720) and again at 960×544 with the same disc and input sequence.
Use an isolated `--user` directory. Compare both with the Vita preview
at native resolution, including the first and last rows and both button
poses. For example, run `capsule capture --screen garage --width 960
--height 720 --hold 90 1:other 36 1:confirm 78 --output search.png`
with `CAPSULE_DISC`, `CAPSULE_CONTENT` and `CAPSULE_USER` set. For the
warehouse use `90 1:next 72`, and for crystals `90 1:next 72 1:next 72`.

The editor uses all 20 rows of `garage_hints` (USA `80384F28`).
`deck00` parts 153 and 154 need the material lighting for each page.
In part 163 the divider belongs behind the text plate. The six list
inks are materials 37–42 of the menu table (`802D25A8` in the USA
executable), not indices into the dialogue palette. The first 50
recent acquisitions across the box, warehouse and crystals can carry
the `NEW` mark. Old saves without acquisition history leave marks off.

`CAPSULE_CAPTURE=challenge_menu` follows `challenge_choices.rhai`
through course selection, player count, a temporary file and confirmation.
`versus_menu` exercises the room camera, team slots, rules, player name,
Force Edit, optional CPU choices, cancellation and stage selection. The
four panels use separate 480×272 viewports. The desktop reference after
entering rules continues with `1:start 135` for the grid, `1:start 90`
for the force, and `1:confirm 120` for the stage. Both use the same in-memory path and
inputs as the live menus. `trade` exercises the split file picker and
both approvals without touching player files.

The TV widgets use `optn00_mdl.arc` and the title camera, following
`gotcha-force-native`'s `OptionScene`. To include that project's 5×7
bitmap for extra settings, run `python3 -m tools.extract.portable_ui_font_example
OUTPUT` in its source tree and set `CAPSULE_UI_FONT` to the absolute
output directory when building. The executable embeds the ASCII cells.
Without the optional font, the existing UI typeface fills those slots.

For a one-use physical server test, Capsule Debug also accepts the same
ASCII `IPv4:port public-key` string in VitaDebugger's `test_server_once`
buffer (96 bytes). While stopped, set `test_server_length` last. The
endpoint must match the PC in `debug-pc.txt`. The next server action
consumes the buffer; the file configuration remains unchanged. Use a
temporary server and only the trusted LAN.

## Online battle profiling

The handheld draws its own HUD from the battle snapshot. For the stock
single-view room it skips constructing a second set of visual gauges and
reticles in the desktop screen script. Both controllers still update the
threat and ammunition scripts in the original order: their speech requests
affect voice timing and the session digest. The burst gauge can request a
sound, so it also stays active. The full library and edited scripts retain
the original board. `two_players_wait_and_compare_scripted_and_native_battles`
compares the two paths every tick, including the pause and resume.

`debug.log` reports mean and peak times for input exchange, battle, screen
and voices. Input includes waiting for the peer and checkpoint work.
Use `room.vptrace` for display intervals, draw time and CPU clocks. Check
the five session and battle digests against the peer and verify the footer
before comparing performance. The 600-tick room test uses disposable
accounts and a fixed plan. It does not exercise public matchmaking.
The initial input exchange happens during loading. Wait for a real frame
from the peer beyond the lockstep clock's quiet ticks. The measured time
to the first peer input appears separately in `debug.log`.

## Vita implementation

The display thread uploads terrain once and uses it for VS and gameplay.
Workers prepare the VS art and sound, fighter data and shared effects.
The loader derives profile lengths from the existing v3 cache directory.
Records up to 256 KiB use one bounded read. Larger records use a buffered
reader limited to the same record. For at least four distinct profiles,
ordinary native battles can decode one definition ahead while the current
fighter's model and animations load. Installation stays in plan order.
This stops when free heap drops below 80 MiB. Demos retain serial loading.
Battle music and Story clips can load once the opening fighter textures
have been uploaded. Challenge uses normal-colour prices from the disc
table so drawing a squad does not deserialize a fighter for every pick.
During VS, with at least 68 MiB free, a scoped worker decodes one reserve
and prepares its vertex data while the display keeps drawing. The display
binds the textures and creates the rigid body buffers. Each reserve is
accounted for before the next heap check. Between 64 and 68 MiB the work
runs inline. The 16-appearance and 40 MiB texture limits still apply.
The single-view HUD loader decodes the pieces used by battle and pause
on a worker. When the available heap is below 96 MiB, it waits until the
reserves are ready. The display refreshes between uploads. The simulation
does not tick during loading, and the introduction reads the resolved
plan without making another group draw. A held skip must be released
before it can trigger a battle action.

The stock HUD, VS, miniatures, Story map, force selector and editor use
the original piece numbers. Their materials and animation keys can refer
to several descriptors for the same picture. Within a selected archive,
the loader shares the decoded image when the pixel address, dimensions,
format and palette match. It checks the palette address, format and entry
count because a palette change can animate an otherwise unchanged picture.
Edited scenes retain the original texture indices for applying edits.

Returning from Story results goes directly to awards and the map. New
campaigns keep the previous save intact until the prologue completes.
The loader prepares the destination's mission titles during the camera
move, then the arena and objective pictures during the board animation
and dialogue. Partner squads are resolved after the mission's opening
steps. With less than 80 MiB free, the same reads run serially.
The Vita can still pause on black while opening a stage and during large
uploads. Worker scheduling, widescreen projection and the actual time
spent waiting depend on the Vita; the tick counts above describe the
original scene logic.

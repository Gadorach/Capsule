# Capsule for PlayStation Vita

This branch adds a native, offline battle frontend for a homebrew-enabled Vita.
It uses Capsule's Rust simulation, AI, collision, disc readers, models, animation
and audio mixer. A PAL mission has been completed on hardware with the initial
diagnostic build. Multi-fighter performance needs further testing.

## Install

1. Have [vitaGL's shader compiler dependency](https://github.com/Rinnegatamante/vitaGL#prerequisites)
   (`libshacccg.suprx`) installed on the Vita. It is not part of this package.
2. Use your own [US retail (`GG4E08`)](../content/regions/README.md),
   European (`GG4P08`) or Japanese (`GG4J08`) disc image. An uncompressed
   ISO avoids decompression on the Vita.
3. On a PC, from the root of this checkout, use Rust 1.96 or newer and a C
   compiler to prepare the battle data. The PC does the memory-intensive import.
   Replace the example path with the path of your image. Use the same checkout
   for preparation and packaging.

   ```sh
   cargo run --release --locked -p capsule_vita -- prepare "/path/to/game.iso" battle.cvdata
   cargo run --release --locked -p capsule_vita -- check "/path/to/game.iso" battle.cvdata
   ```

4. Install `Capsule.vpk` with VitaShell. Its title ID is `CAPS00001`.
   Copy these **two private files** to the memory card, outside the app:

   ```text
   ux0:data/capsule/game.iso
   ux0:data/capsule/battle.cvdata
   ```

   For GCM, RVZ, CISO or GCZ use `game.gcm`, `game.rvz`, `game.ciso` or
   `game.gcz` instead. Keep only one image in that folder. The cache contains
   data derived from your disc; keep it local. Regenerate it when changing
   editions or if it predates the AI walk timer fix. The knockdown fix works
   with existing v3 caches: the loader updates the two previous stock actions
   in memory and leaves edited actions and the file on disk alone.
5. Launch **Capsule**. Choose **Story** for a mission or **Versus** for a
   duel against the CPU. If loading fails, check the
   on-screen message and `error.txt` or `panic.txt` in the data folder.

## Controls

| Action | Vita |
| --- | --- |
| Skip the opening | Start, Cross or Circle |
| Choose a gear | D-pad, left stick or front touchscreen |
| Open a choice | Cross, Start or release a touch on a gear |
| Leave the title demonstration | Start during loading, the VS screen or the battle |
| Player files at the desk | Select, then Up / Down and Cross. Triangle renames an existing player. Start accepts the name; Circle cancels. |
| Trade | Choose two different saved players. Square switches sides. L / R change lists, Up / Down move and Left / Right page. Cross adds or removes an item. Triangle switches level and rarity. Select toggles crystal codes. |
| Review a trade | Start shows both offers. Each player chooses Left for Yes and presses Cross in turn. Both answers start at No. Circle returns to editing and clears both approvals. |
| Story menu | Up / Down to choose, Cross to accept, Circle to go back, tap Select for Mission Test |
| Story movie and prologue | Press Start separately to skip each part |
| Story map | D-pad or left stick to travel, Cross to enter, Circle to save and leave |
| Map menu | Start, then choose to resume, save, or save and exit |
| Inside a Story location | Right stick to turn the camera, Cross for the active mission, Circle to return. If several missions are open, Cross shows the choices. |
| Replay location | Cleared missions appear on entry. Up / Down selects a mission, Left / Right changes pages. |
| Story dialogue | Cross to reveal / advance, Start to skip to the next decision |
| G RED lessons | Cross to reveal / advance, Start to skip the lesson |
| Briefing | L / R to change force, Cross to accept, Circle to go back |
| Choose a partner when offered | Left / Right to preview their squad, Cross to accept, Circle to return to the briefing |
| Choose a force | Left / Right or L / R to browse, Triangle to edit, Cross to open the battle confirmation, Circle to go back |
| Confirm battle | D-pad or left stick Left / Right for Yes or No, Cross to accept, Circle to return to the force selector |
| Collection | Up / Down to browse, Left / Right or L / R to page, Square to sort, Cross to inspect, tap Select to use as leader |
| Borg details | Left / Right for pages, right stick to rotate, Cross to pose, Square to reset, Circle to return |
| Open Force Edit from Story once unlocked | Triangle on the map or briefing |
| Force Edit | Move the hand freely with the left stick. Cross picks up or drops a copy. Carry it from the box to the wheel or back. Circle cancels a pickup. |
| Force Edit wheel | Right stick Left / Right scrolls slots under the hand. L / R changes force. D-pad selects individual positions. Triangle switches box / order. |
| Front touch in Force Edit | Drag from box to wheel, between wheel positions or back to the box. Drop onto an occupied slot to replace it. Tap a copy then a slot to insert. |
| Force menu | Flick the right stick down with an empty hand to browse, rename, copy, disband, store or discard |
| Inspect the selected borg or Data Crystal in Force Edit | Flick the right stick up with an empty hand |
| Change order | Cross to pick up, D-pad to move, Cross to place, Square to remove |
| Borg list | Choose Borg List in the force menu, Cross to pick up, Left / Right to position, Cross to place or Circle to cancel |
| Warehouse and Data Crystals | Tap Select to cycle pages, Square to store from the box or retrieve from the warehouse, Cross for item actions |
| Inventory lists | Up / Down for rows, Left / Right for pages, Start to change columns, Triangle for details |
| Sort and filter | Flick the right stick down on a list. Pick a sort again to reverse it, or choose Tribe to filter |
| Rename a force | Start or tap the name on the wheel |
| Player and force keyboard | D-pad and Cross or tap a letter. L / R move the caret, Square erases, Triangle changes pages where available, Start accepts and Circle cancels. Tap the name to position the caret. |
| Save forces and leave | Circle with an empty hand |
| Select row / change value | D-pad or left stick Up, Down / Left, Right |
| Challenge | Choose the course, Fight Alone, then Cross to load a player or Start for a temporary box. Left / Right selects a force, Triangle edits, Cross confirms. Start at difficulty selection starts a quick battle. |
| Versus | Cross on the gear opens the room. Cross loads one player file; Start uses a temporary box. Join, choose teams, set the GF limits and timer, enter a name, choose a force and confirm, then vote for a stage. |
| Versus teams | D-pad moves the controller, Cross swaps seats, Triangle opens or closes a CPU seat, Start advances. Each side needs a fighter. L / R adjusts skill on the CPU force pages. |
| Versus name | D-pad moves the grid, Cross adds a letter, Circle erases, Triangle recalls the starting name, Square changes pages where available. Start accepts. The name belongs to this room. |
| Versus quarters | Left / Right selects a force, Triangle opens Force Edit, Select revisits rules, Square chooses CPU opponents and allies. CPUs draw randomly unless assigned a force. Circle backs out of a choice. |
| Quick Versus | Start on the gear or Square at Load Box Data. Select toggles single borg / saved forces here and in Mission Test (2000 GF limit). |
| Force Battle | Press Square in Quick Versus. Choose a saved force or Random for each side. L / R previews individual members. |
| Force Battle rules | Up / Down selects a row. Left / Right changes the value. Hold to change GF faster. Cross or Start opens the force selector. Circle returns to quick Versus. |
| Move ten entries | L / R |
| Quick Versus and Mission Test | Cross opens player files if necessary, then the force selector. Start while set to a single borg keeps the quick-start shortcut. |
| Skip the VS introduction | Start or a face button |
| Advance a reward reveal | Start to jump to the reveal, Start again to reach the final pose, Cross to continue |
| Skip the last-blow camera / clear the win or loss banner / leave statistics | Cross or Start |
| Move | Left stick |
| Jump / attack / special / burst | Cross / Square / Circle / Triangle |
| Previous / next target | L / R |
| Target ally | D-pad Up |
| Choose the previous / next reserve | D-pad Left / Right |
| Exchange with the selected reserve | D-pad Down |
| Pause / resume | Start; while paused use Up / Down and Cross to resume or give up |
| Online | From Story, press Left twice or tap the globe. Cross or Start opens it. Circle returns to the globe. |
| Offline room check (Capsule Debug) | In Online, choose Host view, Guest view or Join in progress. Circle exits a scripted check. |
| Multiplayer controller test (Capsule Debug) | On Host view or Guest view, press Square to play that seat. Start pauses and tapping Select exits. |
| Local server test (Capsule Debug) | With a test address and public key configured, open Online and press Triangle. Cross checks connectivity. L or Left hosts a test battle; R or Right joins one. |
| Cycle one, two or three simulation threads | Triangle at selection |
| Option | D-pad to change rows and values, L / R for 1% volume steps, tap Select for defaults, Circle to save and return |
| Staff roll | Choose Option → More → Staff Credits; Circle or Start to return early |
| Optional garage tools | Option → More → Cheats. Left enables, Right disables, Cross toggles, Triangle shows details. Both tools start disabled. The five infinite-resource rows are unavailable, as in the native reference. |
| Borg Picker | With the tool enabled, open Force Edit from the desk and press Select in Warehouse. Choose a borg, L / R for colour, Cross to add one copy to this player's warehouse, Circle to leave. Exiting the editor saves the additions. |
| Borg Editor | With the tool enabled, press Select on a borg's stats in the desk's Force Edit. Left / Right changes the Story level, Square restores the earned level, Cross applies, Circle cancels. An E marks a Story override. |
| Story ending | Start skips the movie. Cross or Start advances the records, Up / Down scrolls the commanders and Circle returns to totals. |
| Toggle single-threaded simulation and the battle's worker pool | Triangle while paused |
| Toggle performance display during play | Tap Select alone |
| Return to selection | Circle while paused |
| Quit | Circle at the desk, then Cross |

Select + Up/Down and L + R + Start/Select are reserved for plugin menus.
Use Circle to leave a menu. Select shortcuts fire on release.

## Scope

- Startup uses the disc logos, room, opening clips, animated cameras and
  title lettering. The desk keeps the seven original gears and adds desktop
  Capsule's Online globe. Directional input follows the desktop title rules,
  including Up to Collection and Down back to Online. Touch follows the
  projected models and text. Drag off a choice before
  releasing to cancel. After 30 seconds idle the title shows a CPU battle,
  followed by the opening. Some lighting, shadows and transitions differ.
  The desk and sound banks prepare alongside the battle scripts. The Capcom
  splash covers the first read of the camera tracks, effects and actors.
  Replays reuse these assets until the player starts a battle. The title
  reveal uses the disc's animated light shafts, highlights and gear rings.
- The demonstration draws four repeating eight-borg squads from the disc
  tables, observes the shared rare-borg limit and uses desktop Capsule's
  roving camera. The VS introduction counts toward the demonstration time.
  It has no player HUD, rewards or save effects. The room is released before
  the fight loads. The loader prepares reserve skeletons first, then uploads
  up to four replacements per commander while memory allows. It keeps at
  most 2 MiB of unpacked model files between these steps and checks for
  Start between uploads. Sound loading follows the graphics upload.
  If memory is low or an asset fails, the opening resumes.
  Capsule Debug writes the demonstration's frame timings to `demo.vptrace`
  separately from `battle.vptrace` and `room.vptrace`. `debug.log` records
  the stage, seed, simulation and display rates and reserve loading times.
- Battles and previews draw repeated parts such as Death Eye's legs with
  their own animated joints. When the rules request negative colours during
  time stop, the whole battle changes colour before the HUD or demo logo.
- Menu model preparation runs on a worker. Fast paging supersedes queued
  requests, and texture and rigid-buffer uploads are spread over display
  frames. The three most recent previews stay available across menu pages.
- Choose one of four player files when first opening a mode that uses a
  saved collection. Select at the desk switches players. Story opens the
  disc's choice panel. Select there opens Mission Test. A new campaign plays the original movie,
  then the illustrated prologue with its three spoken lines.
  New Game starts with G RED. The map uses the disc's places and routes,
  unlock conditions, events and squads. A completed battle advances the
  clock, awards experience to the borgs that fought and resolves the
  mission's win or loss steps. Wins can award borgs or Data Crystals;
  complete sets combine automatically. The story unlocks custom forces
  after Mission 9. Mission Test never changes campaign progress.
- Restarting resets the story and its records while keeping the collection,
  forces, experience and previous victories. Cross confirms replacement of
  an ongoing campaign. After a clear, you can choose the difficulty of a
  new run. On the English disc, **Replay** means restarting Story. After
  clearing two difficulty levels, **Special** opens the town with
  just the battles won at the chosen level. Replay grants experience, normal
  drops and Collection sightings. Its temporary 2200 GF allowance, map,
  difficulty and battle results never replace your regular Story progress.
- The last victory saves before the ending. If interrupted, choose
  **Continue ending** to return to the final conversation without earning
  the rewards again. Capsule streams the ending movie and its sound from
  the disc, then shows the campaign totals, commander results and final
  illustration. Completing the records returns to the opening. The next
  playthrough retains your inventory and starts a fresh set of records.
  Play time counts Story menu frames and battle ticks. Earlier saves keep
  their win and loss totals; elapsed time, reward and commander counts
  begin when you first use a build that tracks them.
- Force Edit shares Story's box, warehouse, crystals and 20 named forces.
  Each force has up to 30 slots. Two copies of a borg have independent
  experience. The affordable prefix of the selected force fights, in order.
  The desk previews the cost and ready slots while placing or moving a borg.
  Its wheel, slot numbers, cost panels, hand and 15-by-7 name keyboard use
  the disc scenes and regional tables. The player and force name limits
  follow the edition. Existing longer names stay intact when opened.
  The box shine and cursor run through 100 ticks, the selected wheel slot
  through 80. The glove and the lit links pulse every 32 ticks. The
  controller lifts the glove over the selected position. On touch, the
  glove follows the fingertip and the highlight shows the drop target.
  `CAPSULE_CAPTURE=garage_motion` captures consecutive hover and carry
  frames. `CAPSULE_CAPTURE=selector_motion` captures one 120-tick roll
  of the force selector background and the first frame of the next roll.
  Copy fills the first empty force and keeps the destination's name.
  Disbanding removes the lineup and keeps all its borgs. Storing a borg
  removes that copy from every lineup after confirmation. Discarding a
  borg or crystal permanently removes the selected copy. Confirmation
  starts on No. G RED and NEO G RED cannot be discarded.
  Keep at least one nonempty force to leave the garage.
  The pre-battle chooser skips empty forces and shows reserves beyond the
  GF limit as shadows. Triangle opens the garage with the same limit.
  Leaving the garage rebuilds the chooser around the edited force.
  Circle cancels browsing; changes made in the garage are saved. Outside
  Story, selecting a different force leaves Story's active number alone.
  The stage loads only after confirmation. The test command
  `CAPSULE_CAPTURE=select_force` exercises these transitions in memory.
  A garage sheet shows the selected copy's colour, level, HP and experience.
  A crystal sheet counts different parts of that colour and copies of the
  selected part.
  Metallic figures reflect the disc's environment map as they turn in the
  viewer. Battles and the opening use fixed reflection coordinates to keep
  rigid meshes in GPU buffers.
  Player 1 keeps the original `ux0:data/capsule/story-0.cvsav` and
  `story-1.cvsav`. Players 2–4 use the same filenames inside `player-2`,
  `player-3` and `player-4` under `ux0:data/capsule`. Each pair alternates
  between two verified generations for one disc edition. Back up both.
  The host preview keeps progress in memory unless `CAPSULE_PREVIEW_SAVE`
  points to a directory. Captures always run without a save directory.
- Story conversations use the original character pictures, voice clips,
  notices, speaker labels and bubbles. The width of each bubble follows the
  text in the disc language. Illustrations fit the full 4:3 image. G RED
  teaches the first battle and the first visit to the unlocked garage. Start
  skips a lesson; advancing it does not trigger the next jump or attack.
  Mission Test omits the lessons and the VS introduction.
- Story, Versus and Challenge introduce the deployed fighters over a
  high view of the stage. The introduction reuses the battle's stage
  buffers without advancing the simulation. Challenge shows the round.
- Wins show the disc's reward sequences for a borg, a Data Crystal,
  completed sets of two to five parts and the leader's upgrade. A final
  crystal and its completed borg get separate scenes. Gifts appear at
  their own point in the dialogue. Skipping a reveal leaves stock intact.
  If a battle reward won't fit in the box and warehouse (200 + 2,000
  borgs) or the 1,000 crystal slots, the first choice leaves it behind.
  Choose the second option to make room in Force Edit. Returning without
  space asks again. Pending battle rewards survive a restart, including
  their original colours and crystal numbers. Complete sets that need
  a free borg slot are checked again on the next win.
- Entering a location separates the town over 32 frames. Special arenas use
  their own map viewpoints. The last location entered is marked in white
  when the cursor moves away. Briefings use the disc's board, stage,
  objective and commander artwork. The partner panel shows the same squad
  that the mission will deploy.
- Collection uses the disc's numbered list. It scrolls as far as the last
  known borg. A Story win or loss records the borgs that actually appeared,
  including reinforcements and fusions. The attack page requires ownership.
  Older saves recover ownership from the box and warehouse; opponents from
  earlier battles must be encountered again. Sorting by number, name, tribe
  or rarity keeps the selection on the same borg.
- The destination screens are Vita adaptations. Some transitions, lighting,
  map colour animations and effects are simplified. The Options staff roll
  uses the title room and disc artwork. Only explicit Story events show
  `eyecatch` illustrations. Opening a borg sheet keeps the board visible
  until the model is ready. Story prepares the town during the start menu
  or awards for an existing campaign, then fades in over 32 ticks.
- The [VS introduction](loading.md) shows the stage while fighters load.
  A skip releases the timer; the title animation and loading still have
  to finish. The roster uses the members admitted to battle in force order.
  In Story each computer-controlled seat shows only its opening borg.
  Reinforcements that arrive later have no slot on the VS screen.
- Quick Versus lets you choose a fighter, opponent, stage and CPU level.
  Square inside Quick Versus opens Force Battle. It uses the nonempty lineups
  from Force Edit for both sides. You can also draw either side at random
  from the box, without repeating the same copy. The first member has to
  fit the limit. The rest deploy in order up to the first unaffordable
  member. The CPU pays two thirds of each member's cost, rounded down.
  The minimum GF is the cheapest leader and the maximum is the largest
  total of your saved forces. With just the starting force the limit is
  fixed. A match can last 5, 10 or 15 minutes or have no time limit.
  Time running out is a draw.
- Force Battle uses the disc's stage order, time of day, starting places,
  obstacle list and regional stage pictures. It starts with the stages
  in the stock rules and unlocks stages played in Story, including losses.
  Restarting Story preserves these stages. Earlier saves can recover the
  current campaign's plays and previous victories. Losses from a campaign
  restarted before this update are unavailable. Versus choices do not
  change the active Story force or save battle results.
- Trade uses the Vita controls in turn. Each side can give up to seven
  fighters or Data Crystals, including a one-way gift. Leaders and copies
  assigned to any force stay with their owner. Received fighters keep their
  colour, level and experience. Complete crystal sets combine automatically
  when there is room. Finish pending Story results before trading.
  After both players approve, Capsule verifies a temporary copy of the two
  results before publishing `trade.pending` in the save directory.
  If interrupted, reopening Player Files finishes any missing write.
  Keep the pending file together with both players' saves. An unreadable
  record or a conflict with a changed save stops recovery.
- Challenge draws squads for the three single-player courses. The paid
  lineup is fixed for the whole course using its own 1500, 2000 or
  2500 GF budget. Team Up requires a second controller and is unavailable.
  Option changes audio levels, stereo/mono output and simulation workers,
  and can replay the opening. Leaving Option saves these settings separately
  from Story in alternating `options-0.toml` and `options-1.toml` files
  under `ux0:data/capsule/`. Worker shortcuts outside Option are temporary.
  The Borg Editor stores its Story level separately on each copy. Turning
  off the editor hides the controls; use Square and apply to clear an edit.
  Challenge, Versus and Trade use the earned level and experience. The
  picker adds real copies that count towards warehouse capacity.
  Live crossplay is limited to the Debug room test. Public matchmaking,
  mods, the launcher and desktop editor are unavailable.
- The battle ending shows Finish, the last blow at reduced then normal speed, the
  attacker when available and the results over the fighters. The single-player
  board uses the local commander's tally, including reserves, the disc's two
  energy score tables and a first-hit bonus. Story adds the animated victory
  or defeat portrait on the left. The player and deployed partner speak
  in turn. Press Start or Cross to let up to two rivals answer, move the
  verdict aside and leave the board in turn. In a final boss victory the
  camera holds the last blow until the third sentence starts. Start or
  Cross can skip straight to results.
- Rendering uses 960×544 vitaGL and a follow camera. The camera tracks
  elevation using the borg's aim angles and pulls back when the player
  and target would no longer fit vertically. Changing elevation leaves
  the movement heading alone. A switch to a target behind the camera still
  takes time to turn.
- Each view checks the sight line to its own player and nearby scenery
  between that player and their locked enemy. It checks the camera's near
  plane even without a lock. Depth-writing surfaces, including floors,
  stairs and walls, are tested even when they lack a camera volume.
  The sky and shadow decals do not trigger transparency. Blocking stage pieces become
  translucent black silhouettes. Destructible obstacles fade between 50%
  and 25% opacity. In attract mode the fighter in the current camera shot
  takes the player's place for these checks. Only that fighter's lock counts.
  Between shots the camera checks its own focus and near plane. The near
  range beyond the fighter is one normal camera distance, scaled by borg height.
  Late terrain layers, including shadows, use a separate depth-tested pass
  with depth writes off. The renderer supports a separate terrain opacity
  mask; most other materials use one surface texture. The disc's colour
  equations are applied before opacity. This keeps the blue-and-white
  stair risers solid while preserving holes in other uses of an image.
- Borg previews and battles use the last full-strength RGB blend on
  the surface. It replaces the material colour before lighting, so the
  material tint does not darken the texture a second time. A final RGB
  replacement also bypasses lighting. Directional shading remains a
  baked approximation, and partial reflection blends are simplified.
- When a model or animation is in a PZZ archive, Capsule caches the
  2 KiB directory and reads the requested sectors directly. It expands
  the member in disc byte order and converts CMPR textures one block
  at a time. Stock fighter models often describe the same pixels many
  times. Battle and menu rendering share one upload per set of identical
  CMPR data and dimensions within each model. Edited and repainted assets
  retain their original image indices. The disc and v3 cache stay unchanged.
  Stages and props decode the selected pieces, including obstacle bases,
  and share images while keeping separate texture wrapping and alpha masks.
  On stock stages the same model supplies the root joints for hittable
  decorations. Floor, wall and ceiling collision still use the disc meshes.
  Challenge prepares reserves in squad order during the VS screen, one
  from each commander in turn. Up to 4 MiB of unpacked fighter archives
  can pass directly from skeleton loading to the graphics thread.
  The limits are 16 additional appearances and 40 MiB of reserve textures.
  The loader also checks heap and graphics memory; an unprepared fighter
  still loads on arrival. Reserve uploads require 64 MiB free. The first
  twelve in attract mode can start with 62 MiB because there is no battle HUD.
  If memory is tight, the loader releases cached archive bytes from the back
  of the queue and checks the same limit again before it uploads a model.
  With at least 80 MiB of heap available, Challenge prepares up to 16
  distinct reserve script maps and demos prepare four. Independently, the
  battle engine prepares the read-only definitions for each squad's linked
  modes and both roles of its fusions, including Victory King's ground and
  air modes. Switching forms still runs entry actions and computes live
  state on the normal tick. The Vita queues distinct alternate appearances
  within the same graphics budget, starting with the opening fighters.
  A squad reuses its own read-only rules and fighter maps across replacements, including
  repeated fighters. Each arrival still starts with fresh AI and memory.
  A demo with 64–79 MiB free can still prepare its opening AI while
  leaving reserve maps for later. The 32 MiB low-memory guard still applies.
- Shots use disc models, scene pieces,
  beams, links and trails. The renderer groups repeated pieces by texture and
  blend mode, including jet flames, muzzle flashes and impacts. Cached effect
  meshes share identical corners before counting each instance against the
  12,000 decorative vertices allowed per frame. Shots and jets are exempt.
  Lighting, blend modes, trail curves, transparency ordering and alternate
  colours are simplified. Shots with no visual definition have no marker.
  Rigid body meshes use GPU buffers and a single joint transform. Flexible
  meshes reuse identical corners and are skinned on the CPU. A failed GPU
  buffer upload also falls back to CPU skinning. The font atlas is ASCII;
  names may show IDs or `?`.
- The single-view battle HUD reads `ckpt00_mdl.arc` from the player's disc.
  It shows team energy, HP, ammunition, reload and charge, boost or air
  jumps, burst, target range and health, allied marks, threat arrows, combos,
  empty-weapon warnings, the timer in timed battles and battle banners.
  The enemy reticle turns yellow during knockdown protection. Forced falls
  and full sideways throws are protected in the air. A recoverable launch
  allows follow-up hits until the fighter enters the downed action. Protection
  continues through rolls and ends when the fighter gets up.
  The weapon chambers show Square (attack) and Circle (special) using
  generated Vita glyphs that stay upright as the chamber rims turn.
  The health wheel, flight gauge and air-jump markers use a separate
  depth pass with the disc's face culling. The dark shells outline the
  coloured surfaces, and the wheel turns under a fixed panel light.
  The panel keeps the original proportions and anchors its corners to the
  wider screen. It samples changing gauges at fixed increments and simplifies
  lighting and transitions. The pause menu uses the disc's board, gear and
  lettering over the frozen battle. Start resumes immediately; the selected
  choice blinks for one second when confirmed with Cross.
  The target's commander name appears above the health bar when known.
  The NEXT panel shows the selected reserve, with blinking arrows. It reuses
  the VS miniatures for the player's squad, including the current fighter
  when it returns to reserve. With nobody waiting, the panel disappears.
- In Story and Mission Test, the player's burst or fusion brings the
  commander's portrait across the screen. A partner can answer as their
  portrait leaves. The slides use the disc's movement table, with their
  travel extended to the Vita's aspect ratio. Only the player's team
  needs these pictures, which load before combat.
- The Vita mixes banked effects and ADX tracks. Battle sounds pan with the
  camera and lose volume in distance steps. Held sounds such as jets stop
  when their owner releases them. Time stop holds the music. Pause lowers
  music to a quarter of its volume and clears voices and effects.
  Opening, title and result tracks use the same mixer.
  Quick Versus and Force Battle use the disc's nine-track Versus table.
  Challenge uses a different pool every fifth round and the regional
  finale for the last round of each course. Capsule Debug logs the track
  number and decoded source frame count when you leave a VS battle.
  Option adjusts music, effects and voice levels independently. Story clips
  load on a worker; the battle lesson loads before the match starts.
  Story and Mission Test preload the current mission's scripted speech,
  portraits and track changes, including the final boss's regional track.
  Two voices can speak at once. Faces follow the disc's mouth timings, with
  the screen's three-tick beat where no drawing is specified. Battle remarks
  and conversations use desktop Capsule's speaker, priority and line choices.
  A separate worker reads these clips on demand and caches up to 12 recent
  recordings within 512 KiB. A slow read can delay a line; a higher priority
  voice can interrupt it before playback.
  A temporary worker prepares audio while the display thread uploads the
  stage and HUD. If the worker cannot start, preparation runs sequentially.
  Local battles check readiness before updating fighters. The last arrival
  is recognized on the next tick. A mission objective lasts 120 ticks and
  Get Ready lasts 90. Animation and speech continue throughout. As in the
  USA game, clearing the control lock and reading the first command take
  separate ticks. Fight starts the match timer and both sides' controls.
  A button held at that first read counts as a press; a tap released
  during Get Ready does not carry over.
  The host checker and preview mix into memory silently.
- The battle runs at up to 60 ticks per second. The default pool has two
  workers. A third is optional; it shares the Vita's three user cores with
  the display and audio threads. In three-worker mode only two workers at a
  time run AI decisions, leaving capacity for drawing the previous tick.
  Only ready AI fighters enter the work queue. Movement can use the entire
  pool. Volleys of at least 12 attacks split the collision search in two.
  Guards are resolved first, then hits are applied in attack order. The display thread polls
  input, loads models and draws the latest complete snapshot. A slow draw can
  skip intermediate snapshots; each simulation tick still runs in order.
  Heavy simulation can still slow game time. Audio output has its own thread.
  For the stock battle rules, the Vita evaluates common per-unit calculations
  in Rust, including attack ranges, recovery, weapon charges and movement.
  It checks all three update tables against the bundled rules before enabling
  this path. Hit processing also checks all eight combat tables before
  using the typed hit report and damage curves directly. Attack plan
  expressions are checked individually. Unchanged
  stages reuse their existing copies until a script or transition replaces
  them. A repeated attack may reuse its plan if the role, side, form and
  script values are unchanged. Different expressions and unsupported cases
  use the original scripts. Shots without active solids skip separation
  from bodies and scenery. They still travel, hit and interact with shields.
  On attack entry and during sustained fire the common aim, button,
  animation, sound, volley and movement calculations run in Rust. Upper
  body shots use the current leg animation and stance. Each calculation writes its result in
  script order. A blocked exit can be discarded early; the script decides
  which exit to take when a shot can repeat, end or change stages.
  Actions share a table of transitions indexed by the current stance.
  Automatic endings run separately. Stock rules can reject an unavailable
  command before looking up the next action; ties still favour the action's
  own transitions. Floating bodies, weapon selection, left-hand changes,
  launcher loads and springing, turning and gliding attachments have native
  updates when their routines match the originals. The original scripts
  still handle Wire Girl's special presses, shield throws, summoning a
  double and reloading the blade ring. Scatter fragments keep the original
  random speed draw and both collision checks. Ground blasts sample their size and opacity tracks
  directly, including blasts timed to the fighter. Dragon flames follow
  their joint each tick after the script picks their initial turn. Growing
  projectiles with authored sway still use the script. Stationary and
  wall-piercing projectiles test the arena bounds directly.
  The AI still makes a decision every eligible tick. When the fighter mind
  and its helpers match the stock scripts, each AI unit copies only the
  decision timer rows for its commander and skill. Opening fighters prepare
  their private timer and attack data while the battle loads. Their first
  decision still reads the live position, facing and targets. Later arrivals
  and form changes use the full start function.
  While a fighter keeps a valid lock and its target timer is still running,
  Rust updates its view and timers. Target selection, wake-up, siege orders,
  partner requests, weapon choices and random draws remain scripted.
  The executable requests a 192 MiB newlib heap, a 4 MiB game stack and a
  3 MiB stack per simulation worker.
  The loading screen primes the textured and untextured effect shaders.
  Common effects load at battle startup. Fighters and their projectiles
  share one decoded scene and one set of textures per appearance. The loader
  keeps the opening fighters and prepares up to six default appearances
  (8 MiB of decoded texture data) and six sets of wave script constants when
  at least 80 MiB of heap is available. These stay resident until teardown.
  Additional scenes stay loaded while visible and for 300 unused display
  frames afterwards. Unprepared fighters, alternate colours and external
  scenes can still cause a loading pause. If less than 32 MiB of heap
  remains at a loading checkpoint, the app returns a low-memory error. Large
  missions and repeated loads still need memory and timing tests on Vita.

## Optional hardware movies

The Vita looks for `opening.mp4` and `ending.mp4` in
`ux0:data/capsule/movies/<disc ID>/`. Without these files the original
disc decoder is used. To prepare your own local copies, use the host
build, Python 3 and FFmpeg with `libx264` and `ffprobe` on PATH:

```sh
export CAPSULE_MOVIE_DIR="$HOME/capsule-private/movies"
cargo run --locked --release -p capsule_vita -- movies /path/to/game.iso /path/to/battle.cvdata
dir="$CAPSULE_MOVIE_DIR/GG4P08" # GG4E08 for US, GG4J08 for Japan
python3 vita/prepare_movies.py "$dir" "$dir"
```

Use a fresh output directory. Copy only the two MP4s into the matching
disc ID directory on the Vita. Keep all recordings private. The converter
deinterlaces at the original 30000/1001 frame rate, rebuilds timestamps
and resamples the soundtrack to 48 kHz stereo. The handheld uses
SceAvPlayer for H.264 and AAC, displays YUV frames through vitaGL and
sends the PCM to the existing mixer. Start skips either decoder.

## Build a VPK

Tested on x86-64 Linux under WSL with **hard-float** VitaSDK
[20261226.1046.1](https://github.com/vitasdk/autobuilds/releases/tag/sdk-snapshot-20261226.1046.1),
the nightly package channel and Rust nightly 2026-12-31. Use LF line endings.
Set `VITASDK` to the extracted SDK directory.

```sh
export VITASDK="$HOME/vitasdk"
export PATH="$VITASDK/bin:$PATH"
vdpm refresh nightly
vdpm install vitaGL libzip
rustup toolchain install nightly-2026-12-31 --profile minimal --component rust-src
RUSTUP_TOOLCHAIN=nightly-2026-12-31 bash vita/build.sh
```

The script builds `armv7-sony-vita-newlibeabihf`, generates a safe SELF, and
prints the VPK path. The default is `target/armv7-sony-vita-newlibeabihf/release/Capsule.vpk`.
`rustc.sh` enables nightly's ARM target-feature gate for `wide` only. The
desktop texture upscaler and CPAL speaker backend are excluded from this build.
Region profiles, licences and LiveArea files accompany `eboot.bin`.
The indexed PNGs are checked in; `python vita/art.py` regenerates them using Pillow.

For the integrated vitaGL credit without a separate boot splash, build
the vitaGL revision in `vita/licenses/vitaGL.txt` in a clean checkout:
`make NO_SPLASHSCREEN=1 HAVE_SHADER_CACHE=1 HAVE_UNFLIPPED_FBOS=1 ENABLE_LEGACY_PIPELINE=1`.
Copy `libvitaGL.a` to a private directory as `libcapsule_vgl.a` and export
`CAPSULE_VITAGL_DIR` pointing there before building. The SDK's installed
library remains the default when the variable is absent.

### Update an installed debug build

After the initial VPK install, a code-only change needs just the matching
`eboot.bin`. With VitaDebugger set up as described below, run:

```sh
VITADEBUGGER_DIR="$HOME/VitaDebugger" CAPSULE_PASSIVE_CLOCKS=1 \
  bash vita/build.sh --eboot-only
```

This builds only Capsule Debug and skips SFO and VPK generation. Keep the
matching ELF for GDB. Close the app, mount `ux0:` in VitaShell USB mode,
check the installed title ID and back up `ux0:app/CAPSDBG01/eboot.bin`.
Copy `debugger/eboot.bin` to that path, verify the copy and safely disconnect.
Launch the existing bubble. This does not update other files; check changes
to runtime assets separately. Use a VPK for initial installation or changes
to app registration.

## Offline room check

The globe, title settings and lettering are embedded in the executable.
Online shows the offline page until a multiplayer session is available.
In Capsule Debug, use Up / Down and Cross, or tap a row,
to run a scripted NEO G RED versus G BLACK match. Host view shows the
first camera, Guest view the second, and Join in progress follows a spectator.
Completing or cancelling returns to the same row. The Versus shortcuts still
work: hold L and R **on the Versus gear**, then press Cross for the first
player, Circle for the second or Triangle to join a running match.
These shortcuts return to Versus. The check opens no
socket, changes no save and does not need a PC. The second controller
pauses, moves the highlight to Quit, then resumes with Start. The final
screen shows the session digest and time spent processing inputs, the
battle and the screen scripts. These timings exclude mixing, drawing and
display waits. Cross or Circle closes the summary.

Press **Square** on Host view or Guest view to replace that controller
with the Vita's for 600 screen ticks. The other fighter follows scripted
inputs without opening the pause menu. Square attacks, Circle uses the
special, Cross jumps, Start pauses and tapping Select alone exits early.
The test sends the local camera heading, target lock, stick and buttons
through the same `WrittenTick` and lockstep path as the other seat. Both
peers must play the same decoded inputs each tick, including after packet
loss. The number of paused ticks depends on your inputs.

Both controllers go through desktop Capsule's `HostRoom`, packet codec
and lockstep clocks on the handheld. The host assigns places, receives
synthetic offers with no save fields and starts once both have arrived.
Each view has its own camera, gauges, spatial sound and
scenery visibility. The original `online_battle` script drives
the battle clock and pause state. The opening music, effects and combat
voices use the saved audio settings. The room clock chooses the recording
and channel before the loader starts, so a late read cannot change what
the scripts see. The offline check times voices from the local disc.
A session using other editions can have different timings
because the peers agree on the longer recordings.

The late viewer follows the second player's camera. Its checkpoint,
compressed input histories and end marker use desktop `PeerMessage`
frames (`Past`, `Log`, `PastTold`). The viewer uses the host's trip time
and entrance count, waits for the end marker, and ignores datagrams from
older games or rosters. It replays 280 ticks without drawing the battle
or playing old sounds. The host then announces the viewer's entrance tick
to all three clients. The viewer sends neutral input for its own place and
verifies both fighters' inputs for the next 320 ticks. The first displayed
frame is during the pause, with Quit selected. Circle cancels during catch-up.
The timing summary excludes catch-up, which has a separate log entry.

The handheld logs the full display rate separately and profiles the entire
room test in `ux0:data/capsule/room.vptrace`. The frame
wait section includes the input exchange, simulation, scripts, sound
requests, digest checks and snapshot. Ordinary battles keep their own
`battle.vptrace`. The log records session and battle digests at 120-tick
intervals. A full run has 600 screen ticks, 555 battle advances and 45
paused ticks. To compare a handheld run, use `CAPSULE_CAPTURE=room`,
`room_guest` or `room_join` in the host preview. Without a display, run
`capsule_vita room DISC CACHE` or `capsule_vita room_join DISC CACHE`. Use the same disc
and cache. The check uses the existing v3 cache. It decodes the HUD once
and keeps just its joints, lights and animation data for the scripts after
the renderer has prepared the graphics. `CAPSULE_CAPTURE=room_cancel` and
`room_join_cancel` exercise cancellation and verify the return to the desk.
`CAPSULE_CAPTURE=online` navigates from Story through the globe, runs all
three checks, plays each seat, cancels a late join and verifies that the
player and selection survive the return. It requires in-memory saves.

## Local Capsule server test

Capsule Debug has an opt-in connectivity test separate from the scripted
rooms above. It uses the desktop server's `capsule-server/2` and `capsule/7`
protocols. It checks the server's public key, creates a temporary test
account, requests the ranking, opens a private party and checks that the
server assigned the expected player. It disconnects after the check. No
player file, game image, friend list or password is sent.

1. Run `cargo run --release --locked -p capsule_server --example loopback`
   on the same computer as the emulator. This starts the Capsule account
   and party services on IPv4 loopback with a fresh key and database.
   Press Enter to stop, or let it stop after three minutes. Its accounts
   are deleted on shutdown.
2. Copy the printed line (`127.0.0.1:PORT PUBLIC_KEY`) to
   `ux0:data/capsule/test-server.txt` in the **isolated emulator profile**.
   Use the address as seen by the client. WSL and Windows can have separate
   loopback interfaces. Only loopback and private IPv4 addresses are accepted.
   The second field is the server's 64-digit hexadecimal public key. Never
   copy a private key to this file.
3. Open Online, press Triangle, and confirm with Cross. Circle cancels.
   The test only appears when the file exists. Use disposable servers only:
   every confirmed run registers a new identity and discards its credentials.
   The host preview can run the same connection check with
   `capsule_vita server-test PATH_TO_TEST_SERVER_TXT`.

### Two players through the server

On the Triangle page, press **L** to host or **R** to join. Both clients
need the same disposable server. The host lists a test party on that
server until the second player joins. The guest looks for a single
compatible test party for up to one minute. Circle cancels during setup.
The Vita controller is enabled by default; press Square before choosing a
side to use scripted inputs instead. During play tap Select to exit, or
Circle if using scripted inputs.

For a PC opponent, use the host preview executable with the other role:

```
capsule_vita room-guest DISC CACHE PATH_TO_TEST_SERVER_TXT
capsule_vita room-host DISC CACHE PATH_TO_TEST_SERVER_TXT
```

These commands use scripted inputs. Both sides exchange the disc edition
and voice durations, with empty save offers. The server routes input
updates for 600 ticks of NEO G RED versus G BLACK. Each side waits for
both inputs and compares its session digest every 120 ticks. Network
waits count toward the reported time per tick. A successful test requires
all five comparisons and a return to the party. The fixed battle has its
own test fingerprint. Regular desktop lobbies, player saves and ranked
matches are outside this test.

From the repository root, a two-process regression test can use different
editions. Use your Cargo target directory in place of `target` if set.

```
cargo build --locked --release -p capsule_server --example loopback
cargo build --locked --release -p capsule_vita --features preview
python3 vita/test_room.py target/release/examples/loopback target/release/capsule_vita DISC1 CACHE1 DISC2 CACHE2
```

The client uses `noq-proto` with rustls and the same pinned Ed25519 raw
public keys as Iroh. The Vita supplies its own nonblocking UDP socket.
There is no directory lookup, relay discovery or persistent login in this
test. `debug-pc.txt` and the debugger's access controls are independent.

Use `vita/build.sh` for the ARM test. It sets `opt-level=1` for
`noq-proto` only. With the 2026-12-30 nightly at level 3, the Vita3K
client completed sign-in but counted the wrong packets as acknowledged
and stalled during the battle. After a compiler or transport update,
verify both seats all the way through the final comparison.

## Host verification

### Local network compatibility checks

`capsule_network` keeps its desktop transport by default. Disable default
features to compile the input exchange, lockstep clock and digest checks
without Iroh. Its `noq-udp` dependency currently requires socket operations
such as `recvmmsg` that the Vita Rust target lacks.

```sh
cargo check --release --locked -Zbuild-std=std,panic_abort \
  --target armv7-sony-vita-newlibeabihf -p capsule_network --no-default-features
cargo test --locked -p capsule_game --bin capsule online::shared::player_tick
CAPSULE_DISC=/path/to/game.iso CAPSULE_CACHE=/path/to/battle.cvdata \
  CAPSULE_PEER_DISC=/path/to/other-edition.iso \
  cargo test --locked --release -p capsule_vita --features preview online:: -- --include-ignored
```

The host test runs two copies of the duel with different local seats, one
using the full desktop screen library and one using the Vita cache. Both
run `ScreenPlayer`, including the screen clock, speech and camera-dependent
threat warnings. They share the desktop follow camera for both seats. Both
use `GameExchange`, `WrittenTick` and `PeerUpdate`. The relay drops packets
in both directions and duplicates and reorders others. The test checks the
wait, recovery and pause inputs, compares every tick, and exchanges session
digests through the host every 120 ticks. One battle uses the original
scripts and one uses optimized rules.

To check those ticks independently with the full desktop `GameSession`
and mixer, export a **new private file** and replay it. The trace includes
the plan, voice lengths, initial arguments, controller bytes and digests.
Keep it out of the repository.

```sh
export CAPSULE_ROOM_TRACE=/private/path/duel.json
CAPSULE_DISC=/path/to/game.iso CAPSULE_CACHE=/path/to/battle.cvdata \
  CAPSULE_PEER_DISC=/path/to/other-edition.iso \
  cargo test --locked --release -p capsule_vita --features preview \
  online::two_players -- --ignored --nocapture
CAPSULE_TEST_DISCS=/path/to/game.iso:/path/to/other-edition.iso \
  cargo test --locked -p capsule_game --bin capsule vita_duel_matches \
  -- --ignored --nocapture --test-threads=1
unset CAPSULE_ROOM_TRACE
```

To check the reverse direction, have desktop Capsule write a new private
checkpoint using that trace. The desktop starts with a line already in
progress, different screen and lockstep clocks and an independent voice
seed. The Vita host test checks all 600 battle and session digests,
including the handoff from overlapping logs to regular input updates.

```sh
export CAPSULE_ROOM_PAST=/private/path/late.dat
CAPSULE_ROOM_TRACE=/private/path/duel.json \
  CAPSULE_TEST_DISCS=/path/to/game.iso:/path/to/other-edition.iso \
  cargo test --locked -p capsule_game --bin capsule desktop_exports_a_running_duel \
  -- --ignored --nocapture --test-threads=1
CAPSULE_DISC=/path/to/game.iso CAPSULE_CACHE=/path/to/battle.cvdata \
  cargo test --locked --release -p capsule_vita --features preview \
  take_up_desktop -- --ignored --nocapture
unset CAPSULE_ROOM_PAST
```

Another test compares the cached Vita import with the full desktop library.
Both use `RoomOffer` to pack the seed, edition, voice timings, shared save
parts, gifts, prizes and player note as JSON inside `SharedData`. Both
choose the host's seed and edition by room place and take the longest
duration of each clip. The tests cover both host orders, missing or
duplicate seats and incompatible clip lists. The desktop test sends a
synthetic save through the portable JSON representation and back.
Force Battle reads a separate copy of the campaign fields used by
`brought_files.rhai`. The host test sends a synthetic copy through the
desktop `RoomOffer` and `SavedData` codecs, checks its late-join digest
and compares the resulting native deployments with `versus_plan` for
saved and random forces. The menu never transmits a player's save.
`CAPSULE_CAPTURE=force_battle` exercises cancellation, refusal of an
over-budget choice, previewing a gold copy, stage choice and deployment
through the VS introduction and into battle.
`CAPSULE_CAPTURE=reserves` checks a three-borg squad, commander lettering,
the arrow blink, changing the selection in both directions and exchanging
the active fighter for the selected borg.
`CAPSULE_PEER_DISC` is optional; omit it to compare the same edition.
The late viewer currently accepts only the diagnostic duel without gifts
or prizes. `capsule_network`'s `peer-messages` feature includes the desktop
party and message types without Iroh, account signing or socket access.
It does not authenticate peers. The `direct` feature adds authenticated
QUIC to known addresses. The Vita executable still needs a multiplayer lobby,
room transitions, choices from remote saves and multiplayer results.
Live desktop crossplay is unavailable.

### Battle checks

`check` runs scripted fights in versus and the first mission, checking for
hits, audio events and outcomes. `sweep` tries the beginning of a range of
matches, rotating through all roster entries and mission plans. It does not
check that every mission can be finished. `bench` runs the first mission with
scripted input, using the original and optimized rules on one and two workers.
Set `CAPSULE_WORKERS=3` for a three-worker pool in `bench`, `barrage` or `attract`.
Add `CAPSULE_FULL_AI=1` to compare unrestricted AI scheduling in the same pool.
It reports microseconds per tick by phase and compares all four final battle
digests. `CAPSULE_PLAYER` selects the fighter (default `pl062a`), `CAPSULE_SEED`
sets the battle seed, and `CAPSULE_IDLE_TICKS` keeps the player stationary for
a positive number of ticks. To reproduce a five-fighter opening wave:

```sh
CAPSULE_SEED=284857219 CAPSULE_IDLE_TICKS=1200 \
  cargo run --release --locked -p capsule_vita -- bench /path/to/game.iso battle.cvdata
CAPSULE_TEST_DISCS=/path/to/game.iso \
  cargo test --release --locked -p capsule_simulation --test real_disc native_updates_match_scripted_battles
```

The second command compares intermediate simulation digests across groups of
fighters and stages. Re-run it after changing any stock rule or its Rust
implementation. Host timings are useful for comparison; measure actual ticks/s
on the console at the same CPU clock, worker count and active unit count.

`attract` replays a four-CPU title battle from its logged seed. Build with
`--features preview`; the command runs without a window, audio or display
pacing. It compares battle digests and the roving camera every 120 ticks,
on arrivals and at the end, using scripted and optimized single-threaded
updates and the optimized worker pool. Use the same disc edition and seed
as the handheld. The default is 3,496 simulation ticks; `CAPSULE_TICKS`
overrides it and `CAPSULE_PHASES=1` includes individual tick timings.

```sh
CAPSULE_SEED=696739180 CAPSULE_WORKERS=2 \
  cargo run --release --locked -p capsule_vita --features preview -- attract /path/to/game.iso battle.cvdata
```

`barrage` repeatedly fires, jumps and uses special attacks in the opening
mission for up to 1,200 ticks. It defaults to Gatling Gunner (`pl0102`).
It compares peak shot count, hits and final simulation state across the
scripted and native paths, and groups simulation timing by projectile count.
With the preview feature and `CAPSULE_CAPTURE=1`, it also renders sampled
frames and saves local `barrage-*.ppm` captures when a new peak is reached.
Use `CAPSULE_CAPTURE=all` to draw and log every tick while still saving
only peaks. This catches short bursts of `omitted` particles between samples.
`CAPSULE_SEED` and `CAPSULE_TICKS` override the replay seed and duration.
For an arrival test, use `CAPSULE_BEAM=1 CAPSULE_SEED=31330681 CAPSULE_TICKS=1900`.
The checker compares battle state at each wave arrival and reports the tick
cost. The preview also reports `arrivals` and `loads` on those ticks.
`CAPSULE_BEAM=1` defaults to G BLACK, charges and releases its special
repeatedly, and reports timing for ticks with both a ray and a hit. It
checks the battle state at every such tick and every 60 ticks.
For a Challenge replay set `CAPSULE_CHALLENGE=10:6` (course length and
one-based round), `CAPSULE_PLAYER=pl0102`, `CAPSULE_SEED=105` and
`CAPSULE_TICKS=1800`. This draws both teams from the course tables.
It checks the simulation digest every 60 ticks and at each replacement.
`CAPSULE_PHASES=1` prints the four simulation phase timings for each tick.
With `CAPSULE_DISC` and `CAPSULE_CACHE` set, the ignored host test
`profile_fighter_loading` reports whole archive bytes, selected sectors,
expanded model bytes and decoded texture bytes. Its CPU measurements
exclude GPU uploads. Capsule Debug logs reserve preparation and upload
times separately on the console.

```sh
cargo run --release --locked -p capsule_vita -- barrage /path/to/game.iso battle.cvdata
CAPSULE_BEAM=1 CAPSULE_WORKERS=3 cargo run --release --locked -p capsule_vita -- barrage /path/to/game.iso battle.cvdata
SDL_VIDEODRIVER=offscreen CAPSULE_CAPTURE=1 CAPSULE_PLAYER=pl062a \
  cargo run --release --locked -p capsule_vita --features preview -- barrage /path/to/game.iso battle.cvdata
```

On Linux with SDL2 and OpenGL development headers:

```sh
cargo test --release --locked -p capsule_vita --features preview
CAPSULE_DISC=/path/to/game.iso CAPSULE_CACHE="$PWD/battle.cvdata" \
  cargo test --release --locked -p capsule_vita --features preview -- --ignored --skip take_up_desktop
cargo run --release --locked -p capsule_vita --features preview -- preview /path/to/game.iso battle.cvdata
```

Use arrows, Enter, WASD, Space, J, K, U, Q/E, Escape and Backspace in the
preview. H/L and I/M turn the Story camera horizontally and vertically.
The left mouse button emulates a front touch. `SDL_VIDEODRIVER=offscreen
CAPSULE_CAPTURE=1` saves local opening, menu, setup and battle snapshots and
exits. Set `CAPSULE_CAPTURE=pages` to see all seven choices or `finish` for
an automated duel through the results screen (`loss` leaves the player idle).
Add `CAPSULE_MISSION=3` to run Mission 3 through the same sequence.
`CAPSULE_CAPTURE=wave CAPSULE_MISSION=1` runs the first mission for 750
ticks and samples each distinct speaking pose. Use missions 2 and 3 for
the first two other commanders. `CAPSULE_CAPTURE=chatter CAPSULE_MISSION=5`
runs for up to 1,200 ticks and logs unscripted lines as they start.
`CAPSULE_CAPTURE=burst CAPSULE_MISSION=15` plays a fixed G BLACK lineup
with commander 02 as the partner. `burst_solo` uses the mission's usual
ally slot instead. Both run the battle until the team earns a burst,
check the portrait numbers and duration, and save five frames covering
arrival, drift, departure and the return to battle.
`CAPSULE_CAPTURE=pause CAPSULE_MISSION=3` opens the battle pause menu,
switches simulation workers, resumes and then gives up on the second pause.
`CAPSULE_CAPTURE=replay` repeats the opening and exercises rapid fighter
selection and cache reuse. Add `CAPSULE_COMPARE=1` to capture intermediate
warp and title effects in the preview.
`CAPSULE_CAPTURE=demo` skips the idle wait, runs the demonstration and
returns through the opening. Use `demo_load`, `demo_intro` and `demo_skip`
to test Start during loading, VS and gameplay respectively.
`CAPSULE_CAPTURE=collection` checks all four list orders and samples the
pages, idle and victory poses for owned and encountered borgs.
`CAPSULE_CAPTURE=garage` renders the force menus and inventory lists and
exercises copying, renaming, disbanding, sorted pickup, warehouse moves
and crystal discard with an in-memory inventory.
`CAPSULE_CAPTURE=players` also captures every regional keyboard page.
`CAPSULE_CAPTURE=trade` checks both sides of an in-memory exchange, including
the warehouse, crystal codes, declining the second approval and completing a set.
`CAPSULE_CAPTURE=parts` samples the tilted desk and both Death Eye models,
with and without the repeated legs. `CAPSULE_CAPTURE=chrono` charges
Chrono Samurai's special and compares the same pose with and without
the negative pass, with the HUD on and off, then checks time resumes.
`CAPSULE_CAPTURE=blade` replays the Dark Knight demonstration and samples
the coloured blade shells and additive cores during combat.
`CAPSULE_CAPTURE=shield` circles Normal Knight in twelve steps. Check
the white cross on the front and the dark plate and fittings on the back.
Fighter surfaces marked `Unseen` that write depth preserve the colour
already drawn below them.
`CAPSULE_CAPTURE=full_stock` fills the box and warehouse, declines a
reward, then opens the full crystal list and makes room for a new part.
`CAPSULE_CAPTURE=options` checks volume steps and mono output, runs the
staff roll to its end and tests cancelling back to Option.
`CAPSULE_CAPTURE=film` plays all 1,400 pictures of the disc ending with
decoded audio, then tries Start to skip it. `CAPSULE_CAPTURE=records`
exercises both pages, scrolling, cancellation and the last illustration.
`CAPSULE_CAPTURE=ending` simulates an interrupted final victory, resumes
through the records and checks the handoff to the next playthrough.
`CAPSULE_CAPTURE=prologue` plays the opening movie and narrated panels
and tests skipping them. `CAPSULE_CAPTURE=story_menu` checks restarting,
level selection, Mission Test and a replay through the actual simulation.
`CAPSULE_CAPTURE=story` renders the opening conversation, early map,
illustrations, briefing, a reordered force and its lesson. It also plays
Mission 1 through the simulation, returns to the map, uses the pause menu
and travels to Mission 2 in a temporary in-memory campaign. A separate
exercise checks cancelling, refusing an unaffordable force and editing
Force 20 before deployment.
`CAPSULE_MISSION=1 CAPSULE_CAPTURE=lesson` captures the four battle
panels and resumes play after the last one.
Use `CAPSULE_CAPTURE=versus` to sample the VS introduction, optionally
with `CAPSULE_MISSION=3`. `CAPSULE_CAPTURE=roster` checks the miniature
rows and the GF cutoff with temporary forces. `CAPSULE_CAPTURE=rewards` samples the seven
reward scenes without changing inventory.
Keep these snapshots private.

### Hardware test checklist

1. Launch with the shader compiler installed and verify the opening and desk.
   Choose Versus (Left from Story) and start the default duel.
2. Move the left stick in a circle. Check that centring it stops movement.
   Jump, fire, and confirm that hit points decrease and effects are audible.
3. Use Start to pause and resume. Finish the duel, check the statistics and
   return with Cross. Use Circle to go back to the desk and choose Story.
   Start a mission and check targeting, audio and new enemies entering the stage.
4. Pause, press Circle and repeat with another stage. If a failure occurs,
   record the mode, fighter, opponent or mission number and stage along with
   the error text. Avoid sharing disc images or cache files.

### Diagnostics

The app records startup, memory, graphics, audio, loading and battle milestones
in `ux0:data/capsule/debug.log`. A launch moves the last run to `previous.log`.
`error.txt` and `panic.txt` are written on failures and may be from older runs.
Select during a fight toggles the FPS, simulation tick rate, CPU clock and approximate
remaining newlib heap display. Every three seconds during play a `Perf` line
with `cpu_mhz` is queued for a background writer, even when the overlay is
hidden. If the card stalls and eight messages are pending, the game skips
additional log messages. Startup and crash logs still write immediately. The first window
includes asset uploads and shader setup. `wait`, `assets`, `draw` and
`present` are average microseconds per displayed frame. `wait` measures time
waiting for a fresh snapshot, including normal pacing. `draw` includes CPU
skinning and GL submission, `present` includes any wait for the display.
`fighters_us` measures the fighter portion of `draw`. `rigid_draws` and
`cpu_vertices` count rigid draws and CPU-skinned vertices per frame.
`hud_us` measures panel preparation and submission within `draw`. The debug
log also records `Wave` lines with arrivals, scene loads and phase timings.
Arrivals refer to the displayed tick.
`prep`, `ai`, `move` and `resolve` are average microseconds per simulation tick.
`move` includes action scripts and poses. `work_us/tick` also includes sound
events and snapshot capture. Simulation and drawing overlap, so their times
cannot be added to estimate frame time. `skipped_frames` counts snapshots the
display skipped. `stationary_ai` and `steering_ai` count active AI units
with little movement and with directional input respectively in the latest
snapshot. They can overlap. `frozen` indicates battle standstill or time stop.
The opening practice mission intentionally restricts attacks and includes waits.

`Slow frame` records any active display frame taking at least 100 ms, including
frames after the initial profiler capture. Each entry gives the battle tick,
shot count, number of scenes loaded and individual phase times in microseconds.
`fx` is included in `draw`. The debug build also keeps the last 32 such frames
in `slow_frames` across battles for live inspection with GDB. `slow_count`
counts entries since launch. Each row holds nine unsigned 64-bit values:
process time in microseconds, battle tick, shots, loads, wait, assets, draw,
effects and present. Read these while paused.

By default both Capsule and Capsule Debug request 444 MHz CPU and 222 MHz
bus through the Vita power API when the reported clocks are lower. They check
at startup, before loading battles (including title demos and multiplayer
rooms) and on Start-button resume. If the CPU still reads below 333 MHz,
the app requests 333 MHz as a fallback. The log records the resulting clocks
and return codes. The profiler records the reported CPU speed each frame.
Firmware or external profiles can limit these requests. A successful return
code alone does not establish the CPU speed. For example, PSV VSH Menu's
[default profile](https://github.com/joel16/PSV-VSH-Menu/blob/3047e026e6687c1e451a7579a470734356a055db/source/menus.c#L17-L23)
specifies 333 MHz and its [clock hook](https://github.com/joel16/PSV-VSH-Menu/blob/3047e026e6687c1e451a7579a470734356a055db/source/vsh.c#L199-L205)
can substitute the profile frequency for an application's request. Check
`CPU MHz` throughout the trace and the bus and GPU readings in the worker
log before comparing runs. The app changes no persistent settings.

For a controlled comparison, build with `CAPSULE_PASSIVE_CLOCKS=1 bash vita/build.sh`.
This keeps the title ID and `param.sfo` unchanged and omits CPU and bus clock
requests entirely. The build checks the linked ELF for clock setters. The
Option screen displays the reported CPU frequency.
Compare the same mission and worker count, leaving plugin settings unchanged.
In Capsule Debug, `p clock_count` and `p clock_history` in GDB show up to 32
recent clock samples in a circular buffer (oldest index `max(clock_count-32,0) % 32`).
Event 0 means a change during input polling, 1 a startup/load/resume check,
2 the result of a clock request, and 3 completion of vitaGL initialization.

To compare scheduling on the same stage, play with two fighters for at least
ten seconds, press Start, toggle Triangle, and resume with Start. Keep both
fighters active for another ten seconds. The setting changes only the simulation
worker count. Compare two and three workers by starting fresh battles from
selection. If the pool fails to start, the game retries with fewer workers.
No debug plugin or network connection is required. For the Linux preview, set
`CAPSULE_TRACE=1` to emit checkpoints to stderr.

After a problem, close Capsule and reconnect VitaShell USB mode to read the
log files. If the Vita reports a `psp2core` dump, note its filename. Keep
memory dumps private. If no log appears, check that VitaShell exported `ux0:`
and record the exact error code shown at launch.

`vita/build.sh` keeps the matching `capsule_vita.elf` with frontend line
information beside the VPK on the build machine. Save that ELF before
rebuilding. The short Git revision (or `CAPSULE_BUILD` override) is recorded
in the log. For an address in the executable, use `arm-vita-eabi-addr2line
-f -C -e capsule_vita.elf ADDRESS` with the address adjusted to the ELF's
link-time base. The `.elf` does not need to be copied to the Vita.

### Optional Capsule Debug build

The separate developer app (`CAPSDBG01`) links the application-only libraries
from [VitaDebugger](https://github.com/zm2283145/VitaDebugger). It shares the
disc and cache with Capsule. The ordinary build has no remote debugger.
Use this build locally; VitaDebugger has no project-wide redistribution licence.
Tested build inputs: VitaDebugger `75432c06511bdaff4f5a236adcdad17e1bbf60dd`
and VitaSDK's `kubridge` import stubs. After the usual SDK setup:

```sh
export VITADEBUGGER_DIR="$HOME/VitaDebugger"  # local checkout of the above revision
vdpm install kubridge
make -C "$VITADEBUGGER_DIR" KUBRIDGE_DIR="$VITASDK/arm-vita-eabi/include"
make -C "$VITADEBUGGER_DIR/profiler" vita-check
RUSTUP_TOOLCHAIN=nightly-2026-12-31 bash vita/build.sh
```

Install `debugger/Capsule-Debug.vpk` and keep `debugger/capsule_vita.elf`
on the PC. This uses the standalone profiler and application GDB server,
without VitaDebugger's kernel companion. GDB requires a compatible KuBridge
already loaded on the console (upstream tests use `v0.3.1_hotfix` on 3.65).

- **Offline:** Capsule Debug records the entire fight to
  `ux0:data/capsule/battle.vptrace`. Room tests and attract battles use
  `room.vptrace` and `demo.vptrace`. Each new run replaces the previous
  file of that type. Copy captures you need before playing another round.
  Allow about 5 MiB per minute at 60 FPS, plus contact and slow-event data.
  A worker drains the 32,768-event queue in the background and batches
  card writes in 64 KiB blocks. Pausing requests a flush. Resuming appends
  to the same file and starts a new timing interval, excluding the pause.
  Leave the results normally to finish the file. Force-quitting may lose
  buffered data. `debug.log` reports writer errors or queue overflow.

  Export complete intervals and detail records to CSV beside the trace:

  ```sh
  PYTHONPATH="$VITADEBUGGER_DIR/profiler/tools" python3 vita/battle_trace.py battle.vptrace
  ```

  This reads events incrementally, including captures beyond the upstream
  viewer's event limit. The summary counts frames at each reported CPU
  frequency so a change during the battle is visible. A complete capture ends with a matching frame
  count and zero dropped events. The exporter returns a failure status for
  missing or inconsistent end records, truncated events and overflows.
  Short captures can also be opened in the upstream profiler GUI.

  The trace includes display waits, asset loading, drawing, presentation,
  `Simulation tick` (the latest displayed tick), ticks per displayed frame,
  per-tick phase averages, AI movement, battle
  standstill and CPU MHz. `Projectiles` counts all active simulation shots,
  including those outside the view. `Visual pieces`, `FX vertices`, `FX draws`
  and `Omitted FX` distinguish requested graphics, submitted geometry, draw
  calls and over-budget decorations. `FX us` is the CPU portion of `Draw`
  used to prepare and submit effects; GPU execution may finish later.
  `Hit reports` counts the latest tick's hits and `Simulation workers`
  records the selected worker count after any pool startup fallback.
  On a live GDB connection `trace_info` holds three unsigned 64-bit values:
  capture start in process microseconds, source (0 battle, 1 room, 2 demo)
  and deployment seed. Read it before and after a transfer. Discard frame
  data if the start is zero or changes. The demo seed reproduces the squads,
  stage and camera on the same edition in the preview. In Capsule Debug,
  `set language c` then `set variable demo_seed_once = 67643390` in GDB
  at the title requests that seed for the next demonstration only. Zero
  cancels the request. It has no effect on player battles or saves.
  To repeat a Challenge draw, set `challenge_seed_once` before starting
  the round, for example `set variable challenge_seed_once = 65339132`.
  Use the same course, round, disc and force. This separate one-use value
  never applies to Story, Versus, demos or rooms.
  The host preview accepts `CAPSULE_CAPTURE=challenge CAPSULE_SEED=65339132`
  to capture the first round of the five-battle course through VS, Ready
  and Fight. For the hardware timings, `Reserve preparation` includes
  the total decode time, CPU geometry work staged before upload, and the
  time spent on display-thread setup. `slowest` gives the zero-based
  reserve index and those three times in microseconds for that reserve.
  To profile menus, use `set language c` and `set variable editor_sample_once = 1`
  during the opening, then detach. Capsule Debug consumes the flag once at
  the end of the opening. It shows a 200-copy box and 20 full forces, scrolls
  the selector and editor, then draws the Story map and Mission 5 partner
  panel. It uses temporary campaigns without opening a player file. Start
  cuts the sample short. Look for `Full selector`, `Full editor`, `Force Edit:`
  and `Story sample` in `debug.log`. The map timing includes all preparation;
  normal play can overlap it with another screen. The host preview uses
  `CAPSULE_CAPTURE=full_editor` and includes screenshot time in its samples.
  For live inspection pause first. `profiler.enqueue_pos` is the next
  position while recording; `trace_events` retains the final count after
  closing. For each of the last 32,768 positions `p`, read `slots[p % 32768]`.
  Its sequence is `p + 1` before draining or `p + 32768` after draining.
  Check the cursor again after transfer. Use the starting frame marker's
  correlation ID for `frame`. `job_stats[frame % 1216]` holds sixteen unsigned 32-bit
  values for each zero-based frame: decisions, distinct AI workers,
  total decision time on the busiest worker, time before the first decision,
  time after the last decision, display thread preemptions during Draw,
  fighter draw time, rigid draws, CPU-skinned vertices, HUD draw time,
  the number of units arriving on the latest tick, then five timings
  within Resolve: launches and unit requests, unit separation, projectile
  movement and separation, stage limits and effects, and strikes and
  explosions. Resolve also includes wave replacements and event handling.
  Durations are
  elapsed microseconds, including interruptions. The AI measurements
  refer to the latest tick; compare to AI phase time on single-tick
  frames. Preemptions are sampled every eighth draw (`UINT32_MAX` otherwise).
  The file stores these counters for every frame, omitting unsampled preemptions.
  `slow_moves` retains the last 64 individual fighter updates taking at
  least 8 ms. Inspect `move_count` in GDB
  and read row `(move_count - 1) % 64` for the latest sample. It records
  process time, simulation tick, elapsed microseconds, unit index, action
  tick, fighter ID, body action, acting layer's action and role. Simultaneous
  writers may skip a live table entry. Both still enqueue their file records.
  `slow_volleys[(volley_count - 1) % 64]` records the latest projectile
  phase taking at least 3 ms. The 64-entry history includes phase start
  time, tick, elapsed microseconds, total shots and the first eight groups
  by owner, fighter, shot and behaviour. `other` counts shots outside those
  groups. Labels are truncated to fit their fields. The snapshot precedes
  new launches joining the list and expired shots being removed. The time
  covers the entire phase, including separation and any preemption.
  Use `trace_info[0]` to exclude samples from earlier fights in the live histories.
  `shot_contacts[(contact_count - 1) % 256]` records a projectile's response
  to hitting a unit, including blocks omitted from the regular damage list.
  Flags 1, 2, 4, 8 and 16 indicate a guard, a held shield, a beam (including
  held rays), a held ray and a piercing strike, respectively.
  The sample includes health immediately before and after that hit, how
  far the shot position moved during resolution, displayed impact point, both
  fighter IDs, projectile name and projectile number. For held rays the
  endpoints are emitter and strike tip; for moving shots they are previous
  and current position. Response time includes applying
  the hit to both units. Hit search, spark and sound work are outside it.
  For example, G BLACK's charged Circle special is a held ray. Its position
  follows the emitter, so zero recoil alone says nothing about where the
  beam ends. Compare the `from_*` and `to_*` coordinates with the shield
  impact (`x`, `y`, `z`). To find another unit struck by the same attack,
  match both the simulation tick and projectile `number`.
  `long_frames[(long_count - 1) % 256]` records battle and demo frames
  of at least 22 ms. Columns are start time, last tick, ticks covered,
  units, shots, wait, load, draw, present, effects, prepare, AI, movement,
  resolve, projectiles and strikes. Times are microseconds, summed over
  all covered ticks for simulation phases. Effects are part of draw;
  projectiles and strikes are part of resolve.
  The file stores these detailed records in eight-byte custom events grouped
  by thread and correlation ID. Join contacts to display intervals using
  `Simulation tick - Ticks < contact tick <= Simulation tick`.
- **Remote:** Write the PC's private IPv4 address as plain text in
  `ux0:data/capsule/debug-pc.txt`. Capsule Debug automatically starts GDB
  (TCP 1234) after the startup logos if Wi-Fi is connected and the PC is
  configured. Hold Square through the logos to skip it for this launch.
  Without a session, press Square at the desk, then Cross for live logs
  (UDP 18194) or Triangle to retry GDB. Connection status appears under
  Option. Quit before switching modes. Remove the PC file to stay offline.
  The GDB accept filter permits the configured PC address only. Neither
  transport is authenticated or encrypted. Use a trusted private LAN only,
  never forward these ports, and close Capsule Debug after use.
- For logs use `python3 "$VITADEBUGGER_DIR/tools/debugnet_listener.py" --bind PC_IP --source VITA_IP`.
  For GDB use `arm-vita-eabi-gdb -nx path/to/debugger/capsule_vita.elf`
  and `target remote VITA_IP:1234`. Detach before quitting. The app-only
  debugger does not stop all threads together. For reliable timing, use
  offline capture or live logs without GDB stops.

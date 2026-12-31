# Changelog

```
NEW IN 0.33.1
Clips, after a code review
- When SteamVR closes, the last 30 seconds from the headset can still be saved. Where the screen was filmed after that,
  it gets a clip of its own.
- A recording that ends because SteamVR closed says "Clip saved", no longer "No clip".
- The earlier turn on the graphics card is always given back, also when a clip could not be started.

NEW IN 0.33.0
Clips (page Clips)
- In VR a clip now shows what you see in the headset: the game with the helmet visor and the HUD on it, and nothing of
  your desktop. It needs SteamVR. The section "In VR" has which eye, how much of your view, higher or lower, and the way
  back to filming the screen. Without a picture from SteamVR the screen is filmed, and the log says why.
- Steadier clips while VR keeps the graphics card busy: this app's work gets an earlier turn on it, no picture is
  fetched that is not used, and where there is still no time for 60 a second it makes fewer, evenly spaced ones.
- The log says what is filmed, and how many pictures a second there was time for.

NEW IN 0.32.1
Eye tracking, after a code review
- The ring where you look takes ten pictures a second at most, and the gaze ends when SteamVR closes.
- An eye check that is off by more than 10 degrees is not kept: the headset's own calibration comes first then.
- Coming from 0.31.0, the visor keeps the height and distance you set there.

NEW IN 0.32.0
Eye tracking, for headsets that tell SteamVR where you look (page VR, section "Eye tracking")
- Look at a part of the visor for a moment and it grows, comes nearer to the middle and clears up; it goes back once
  you look away. Off by default. You set how long you look first, how large it gets, how far it comes in, how much
  clearer it is, and whether it is only the sides or everything.
- The Test button shows it with examples for 30 seconds, with a ring where you look. Without a gaze it plays by itself.
- The eye check: a few dots to look at in the headset. SC Edge finds how far off your gaze is and makes up for it, and
  gives you the two values for the game's own eye cursor. On the page and in the pad menu (Mute + touchpad).
- The page says when the gaze stands still, which SteamVR itself does not.

NEW IN 0.31.1
Setting the visor up with the controller, after a code review
- A trigger still held as you finish does nothing in the game, and L1 no longer opens the keyboard meanwhile.
- A slider you move on the page at the same time counts at once, and is not put back.
- Cross switches the visor on, should it have been off. A visor from an older build is brought over once, not at every start.

NEW IN 0.31.0
The helmet visor (page VR), after its first evening in a headset
- Set it up while you look at it: the button "Set it up in the headset", or in the pad menu (Mute + touchpad) "visor: move
  parts". The controller has it to itself then and the game sees nothing of it. D-pad left and right choose, first the whole
  visor, its shape, how near the middle things stand and its lines, then each of ten parts by itself. The left stick moves,
  the right one sizes, Square leaves a part out, Triangle puts it back to normal, Cross is done, Circle takes all of it back.
  Parts with nothing to show just then have an example in them.
- The same as sliders: width and height apart from each other, size of everything, nearer the middle from the sides and from
  above and below (the lines stay), distance from your eyes, curve, higher or lower, left or right.
- What is on the visor keeps its size however wide it is. Up to now a narrower one made everything smaller.
- Seven more designs for the lines: arcs, brackets, hexes, circuit, ticks, wings, hairline.
- A bright line under a see-through box no longer turns green.

NEW IN 0.30.2
- Enough fuel for the way back: a jump cut short teaches the app nothing, where it learned far too low a cost from it. Out
  of the seat and back in the middle of a jump, the rest of the way is not taken for all of it.
- Who destroyed your ship: every loss names its own killer, where after the first death the name could stay out. A ship you
  went down with keeps its own last thirty seconds, and the card for your gear comes then too.
- Injuries that were healed are not told of again with the next one.
- Logbook: a jump that was cut short says so, and saves no clip of an arrival.

NEW IN 0.30.1
- Logbook: a death counts once. It counted for as long as the game's word of it stood there, dozens of times.
- A look taken from somebody else changes how the HUD looks, and never what it warns you of.
- Phone panel: a device in the network that sends its question a byte at a time no longer holds a place.

NEW IN 0.30.0
Everything here is a switch, and off until you turn it on, unless it says otherwise. Page Ideas has a Test button for nearly
each: it shows the thing for a few seconds without the game.
The helmet visor, for VR (page VR)
- A HUD of its own that wraps around you like the inside of a helmet, with all of it along the edges and the middle free.
  It starts up as you put the helmet on and fades as you take it off, by the game's log. Sliders for how far it reaches
  around you, its curve and its height. SteamVR bends it; for OpenKneeboard the bend is drawn into the picture.
- Without helmet: nothing but what is urgent, or the plain HUD.
Cards at the side (page Ideas)
- Who destroyed your ship, the last thirty seconds of a lost fight, where your gear lies, whose law holds, whether the
  quantum fuel takes you back, what helps with an injury, a run sheet for hauling contracts, what to switch off to be seen
  from less far, and from how far you are seen (an estimate from the ship's published figures).
Instruments (page Ideas)
- A quantum jump as arcs, your ship as a hologram, the point where R2 fires, large names of places, rolling scales, where a
  hit came from, a spark that runs to your hand, warning lamps, how loud you are on foot, your heartbeat, frost and haze on
  the visor, a bobblehead.
What the HUD can do (page Ideas)
- It turns over in a fight and shows only what helps there. Its parts crack where the ship is broken. Words go once you know
  a button. Everything that pulses shares one beat. A mark on each tank shows where it will stand in a minute.
Looks (page HUD)
- Three finishes: worn, comic, ink. Eight more ways for buttons to change: flip, drop, glide, lock, rise, lens, ink, maker.
- Liquid in the rim of the dials only, or in the whole dial as before.
- Your looks: keep all you chose under a name, go back, give it to a friend as a file.
- Parts can line up as you move them, and can stand elsewhere in each ship.
The controller (page Ideas)
- Its small lights climb with your speed. Gusts as you fly through air. A word when a jump point is in reach, and which
  button opens it; a word when you fly fast with the gear out. Scanning on R1 + R3.
Also
- Phone: how your ship is, and large buttons, on a phone or tablet in your home network. Off until you switch it on; its
  address holds a key and comes as a code to scan.
- Logbook: flights, jumps, landings and earnings of each evening, on this PC only.
- Clips that save themselves: after a fight, a jump, a landing or a loss.
Put right
- The bar with the pages fits narrower windows.

NEW IN 0.29.0
Your ship, live (page HUD, a section of its own, with a button that shows it all without the game)
- The dials of cluster, orbit, ring and core hold liquid that swings as you turn, brake and are hit: hydrogen on one side
  and quantum fuel on the other in a ship, health and water on foot. Compact names both fuels in its middle.
- A box with your ship filled with what is left of its hull, each shield face round it, and both tanks where the HUD does
  not hold them, with the minutes left at the rate of late. Always there, only when hit, or off.
- Altitude on a scale that rolls, with an arrow for climbing and sinking. As you land it becomes a pad that comes up at
  you, and says how soft you came down, with stars.
- SINK RATE and PULL UP across the view when the ground comes at you too fast, with an alarm and the co-pilot's voice.
- Landing beeps, like a car as it parks: from the computer, the controller's speaker or both.
- The HUD has weight: it swings a little against your turns and flinches when you are hit.
- All of it in the headset too, liquid standing still there.
In your hands
- Landing ticks are longer and stronger, the engines step back for them, L2 taps along and the light bar blinks green.
- Pull up: left and right blows, L2 shakes, the light bar flashes red. Page Haptics has a slider for it.
- At a steady speed the engines fade to 15 per cent after about five seconds; speeding up, braking or boost bring them
  back. The slider is "Engines when cruising".
- R2 grows heavier while the quantum drive spools. Little hydrogen or quantum fuel: an amber blink now and then.
Voice
- "Gear down", "gear up", "shields off", "lights on", "open doors", "travel mode", "combat mode" and the like put a switch
  that way, whatever it was; the bare word still turns it round. New: "scan mode", "request docking", "hail target",
  "turret one" and "turret two", while the game takes commands by name.
- "Wing config" could never be understood, as the recogniser does not know the word: it is "wings" now.
- The co-pilot also speaks of low quantum fuel.
Put right
- The height when landing: with a ship that had landed before, it showed 0 while there were still about three metres to go,
  and it went away while you hovered. Now it counts to the touch-down itself.

NEW IN 0.28.3
- Answers read aloud, for the headset, where a chat window is hard to read: the chat replies and the AI helper's answers,
  and a word when your voice note is saved. Ten voices, thirty languages, made on this PC. Page Voice has the download
  (163 MB), the switch (in the headset, always, off), voice, pace, volume and "Hear it". Any talk button makes it stop.
- Headset: the HUD no longer flickers there. It goes to SteamVR as a texture, in a picture that keeps its size, thirty times
  a second at most; as plain bytes it went blank for a moment each time something in it changed.
- Zero-g: Cross held brakes, as in a ship. Both paddles still do; the key of the first paddle (strafe up or down) no longer
  goes out just before the brake's own.
- VR: Mute + R3 stays after a respawn or another server.
- A restart with "the app sends the buttons" or "hide the real Edge" just switched off gives the real Edge back to the game.
- Test mode that a note started ends by itself twenty minutes after the last note.

NEW IN 0.28.2
- VR has buttons of its own, there only while the game runs in the headset (the game's log says when): Mute + R3
  recenters, held it goes to theater mode and back. By voice: "center view" and "theater mode".
- When the radio stalls while the microphone is on, a word to the microphone no longer takes the place of "motors off".
- The feel test, and any other restart of the app from its own window, no longer shows the real Edge to a running game
  for a moment, which could make presses count twice until the game was started again.
- "Talk to Claude" (Mute + Cross held) records with test mode off too: it switches test mode on by itself. It did nothing
  before, without a word. Test mode has its button on page Start as well as on page Logs.
- Headset: the chat's newest lines and the AI's answers stand above the HUD there as well, for as long as it takes to read.
- AI helper: a free Gemini key may not search the web; the question is asked again without that instead of failing.

NEW IN 0.28.1
- Clips: pulling out the headset no longer ends a recording; it goes on, silent until there is sound again. Quitting while
  one runs finishes the file and its list of presses, however long that takes. Pressing twice in a hurry loses nothing.
- The controller: when the radio stalls, the last word, such as motors off, is the one that gets through.

NEW IN 0.28.0
One program
- Everything is inside sc-edge.exe: no folders beside it, no .cmd files, no black window. What is yours lies in
  one folder, sc-user: settings, log files, voice files, test sessions.
- Your settings of 0.27 and before are found and taken along, sc-edge.toml with the passphrase too.
- Page Start: whether the pad, the game, the buttons and the shots are there, and what to do where one is not. The
  passphrase, the voice downloads, and the feel test are buttons there; test mode is on page Logs.
- Start with Windows (page General): it waits by the clock, wakes when the game starts and goes back to waiting after it.
- Logs: a page to read and search them, a file for each start, and one button that packs a report without your
  passphrase and keys.
Clips
- Mute + D-pad right: tap to save the last 30 seconds, hold to start and end a recording. The last 30 seconds are only
  kept ready after you switch that on, page Clips. Ctrl+Alt+S and Ctrl+Alt+R do the same.
- They land in Videos, SC Edge, with a list of what you pressed and what the game got. The HUD can be left out.
AI helper
- Page AI helper: a chat with the AI of your choice, with your own key or one that runs on this PC.
- In the game, Mute + D-pad left asks about what is on the screen, and the answer stands in a box of its own. Hold it
  to say your question.
The controller
- A second way of reading it, for this app alone, timed by the controller's own clock. Page General, "Reading the
  controller", has the shared way as well, and how soon a second press counts as a bounce of the first.

NEW IN 0.27.4
- A missile while you hold L1 or R1: the red light could stand on a button that does something else there, such as guns
  off. Now it says "Missile! Let go for decoys" instead.
- The inventory or the map opened from the pilot's seat no longer makes the ship's start play again.

NEW IN 0.27.3
Four things the HUD does by itself. "Show a missile, three hits and a ship's start" on page HUD plays three of them.
- Red alert: with a missile on its way everything else fades and the button for decoys stands large in its place, with
  how many are left. It jumps a little with every one you drop. After that the HUD comes back from the middle outwards.
  All your buttons work all the while. The light bar flashes slower than before, under three times a second.
- Start up with the ship: take a pilot's seat and its systems are checked line by line, from the game's own data, while
  the dials sweep round and the buttons snap in; under three seconds, and any press ends it. Getting up folds the HUD
  to a line. Up for less than twenty seconds it does not play again.
- Buttons spring out: a new way to change layers, "spring", and the one that is set now. Slide is one click away.
- What a hit cost you: shields and hull in a ship, your health on foot. The bar drops at once, what you lost stays red
  for a moment and then drains.
Your six ideas. Each has its switch; page HUD, "Above the HUD", unless it says otherwise.
- Check lists for ships: take-off, landing, before a jump, leaving. The game's own data ticks a line, the button for
  the next one is named and lit. You press every one of them. A list goes away by itself when it is done or ignored.
- Landing by feel: below 150 m the height and how fast you sink stand above the HUD, and the grips tick, quicker as
  the ground comes nearer, silent while you hover. With the gear still up its button calls. Page Haptics: Landing.
- Contract line: what is next, how far you are and how long is left, while you hold L1, and by itself when the
  objective changes and at ten and two minutes left.
- Rest: after ten seconds without news the HUD thins out to 15%. Any press, change or warning brings it back.
- Breath and heartbeat: out of breath you feel your heart, with little oxygen your breath. Page Haptics.
- Co-pilot voice: 23 short lines (missile, shields down, gear still up, ten seconds, heights while landing...) in
  four recorded voices, Sarah, Emma, George, Michael. In the headset, on the controller's speaker, or off, and "Hear
  it", on page Voice. Quiet while your microphone is on. The lines were made with Kokoro (Apache-2.0); nothing is
  synthesised on your PC.
Looks
- Nine HUD designs: compact, keys, orbit, core, cluster, classic ring, line, rails, strip. Four finishes: solid,
  glass, hologram, bare. Seven ways to change layers: fade, sweep, slide, spring, unfold, glitch, still. A visor curve.
  New from the start: classic ring, glass, spring. What you set yourself stays.
- Take the HUD apart: left hand, right hand, middle and the rest are boxes of their own to drag and size. Every
  design keeps its own arrangement.
- The HUD draws on a thread of its own: a slow picture no longer holds up a button.
Also
- The Edge is hidden from the game however it connects, and the log of the last run is kept as sc-edge.old.log.
- Typing by voice loses no double letters when the PC is busy, and falls back on the commands' recogniser when the
  downloaded files do not work.

NEW IN 0.27.2 (with everything of 0.27.1, which had not run on Windows before either)
- Voice commands: while you hold Mute + R1 a list above the HUD shows what you can say where you are, in your own
  words if you set some, and a dot for what is on. After you let go it shows what it understood. You have twelve
  seconds now instead of five. In the settings, page Voice, it can come up with Mute alone, or not at all.
- More to say: wing config, vertical mode, change view, inventory, accept, reject. "Unlock target" sent the hangar
  call; it unlocks now. Subtarget is gone, as from the buttons.
- Typing by voice: with the pad keyboard up (Mute + D-pad up for chat, L1 held in the inventory, mobiGlas and the
  map) hold R1, talk, let go. The words are typed, not sent: Enter (Options) stays yours. L2 takes them back.
  Run "Get dictation files.cmd" once for it, about 680 MB, all of it runs on this PC. Until then the small
  recogniser of the commands does it, with many more mistakes. It knows the game's names; add your own on page Voice.
- Ship: braking in bursts (Cross, let go, Cross held) brakes; it could switch the master mode.
- Quantum: getting up from the seat after a jump and sitting down again no longer shows the drive as ready.
- Headset: switched on in the middle of a session, the HUD is there at once.

NEW IN 0.27.1 (notes from testing 0.27.0)
- Tilt to aim: no more jumps with the right stick. While you push the stick, tilting waits, and comes back a moment
  after you let go. In the settings, "Aim and fly", you can have both at once instead.
- Rails HUD: the left and the right part stand just above the game's own info, each at its own height; the middle
  stays at the bottom. To move them: "Move and resize the boxes on screen" in the settings, page HUD, and drag.
- R1 and L1 pressed together twice is all power and nothing else. It could switch the submode as well, or only
  that, when L1 was a touch earlier.
- Zoomed in a vehicle (L1), braking and firing with both paddles no longer resets the buttons.
- Tractor beam: both triggers are limp until something hangs on the beam (the game tells, over the D-BOX feed).
  Then one click on both, and while it holds a low hum with long, slow pulses, the same on both triggers. The
  trigger you pull ticks as the load moves. A light tap as it lets go. Strength, and purr, swell or only the
  click, are in the settings, page Haptics. The hard knocks on R2 were its beam mistaken for shots.
- Other tools with a beam (cutter, mining, salvage, extinguisher) no longer stutter for the same reason.
- Voice: the microphone listens only while Mute + R1 are held. Any button or stick without an action of its own
  could start it before; what it heard was matched on this PC and thrown away. Mute and R1 may go down together.
- Finer haptics (off unless you switch it on): stronger, on both sides, without gaps between feels, and with a Test.
  While it is on it takes the place of the ordinary rumble, so switch it off if you feel nothing.
- Ship: hold both back paddles and the right stick looks around, in the outside view too, while the left stick, Fn
  and the triggers go on flying. The space brake moved to Cross held (Cross twice is still the master mode).
  Create is as it was: tap for another view, hold for the camera. Zero-g keeps both paddles for the brake.
- Ship engine hum, in place of the idle hum: the ship's class gives the weight, its maker the character, and boost,
  speeding up and hard turns make it work harder. Strength on page Haptics; per ship and per maker on page
  "Haptics: feel". The old idle_hum setting is no longer used.
- Quantum: the tile above the HUD is back when the drive is ready. The game reports a ready drive as idle.
- The Hammerhead and other ships known only by an edition get their proper class for the feel.
- The boxes with your button presses and the pad keyboard stay clear of the HUD wherever you moved it.
- The popups above the HUD move: one bar for spooling and calibrating, a green ring that keeps breathing when the
  drive is ready, filling as you pull R2, and the way there as a bar with the time left. Missiles and the med pen
  do the same in red. Four ways in the settings, page HUD: unfold, jump, lock-on, still; "Show a quantum jump's
  popups" plays them on screen. They are a box of their own now: they follow the HUD until you drag them away.
- Compact HUD: the card in the middle is only as high as what it shows, and has health, water and food (on foot) or
  shields, hull and fuel (in a ship). A need that gets low is told once and then stays red there. Off: page HUD.

NEW IN 0.27.0 (the button layout gone over)
One thing, one button, wherever you are.
- Vehicles use the ship's buttons: D-pad up next target (hold: let go), left lights, down twice doors,
  R3 ping, Square decoy (hold: noise), and the R1 layer. The horn is on D-pad right.
- Turrets: target on D-pad up, gyro on Circle.
- Leaving a seat is only L1 + Circle held. Cross no longer throws you out of a remote turret.
- R1 is power, guns and modes: + D-pad up gimbal (or more missiles), + down mining or salvage, + left/right gun
  groups, R1 twice the submode. All power off or on is R1 + L1 twice, no longer once.
- L1 is you: lights, helmet, inventory, leaving the seat.
- Ship: hold D-pad right for VTOL (it was a second ping). Strafe stays as it was. Cross once does nothing;
  twice is still the master mode.
- On foot: flashlight is L1 + D-pad left, beside the laser (L1 + right).
- Melee on R3, with a weapon in hand or empty hands: tap to hit, hold for non-lethal. Not while aiming, and
  not with a tool, the med gun or an item in hand.
- Zero G: brake is both back paddles, as in the ship. Fn rolls.
- Every screen the same: Cross click, Square right click, Circle back, L2 and R2 scroll. Star map: Triangle
  sets the route. Interaction mode too: Circle leaves it, R3 is the middle click.
- Camera: Triangle resets the view.
- While aiming, the D-pad and Create can no longer take the gun away, and Triangle no longer drops the sights.
- Mining: opening Power (R1 held) no longer switches the laser; a short press does.
- Buttons out of step with the game? L1 or R1 with both back paddles starts afresh (in a vehicle only
  R1, as L1 zooms there). Also in the pad menu (Mute + touchpad), "reset buttons". L1 + Circle on foot no longer resets.
- Mended from 0.26.0: stepping gun groups while the speed limiter was moving, and the controller staying still
  after the app was switched off with a panel open.

NEW IN 0.26.0 (all of it can be switched off, most of it in the settings under "Aim and fly")
- Tilt to aim: with a gun out and L2 held, tilting the controller moves the aim a little. Strength, and
  left/right or up/down swapped, are in the settings. On/off also in the pad menu (Mute + touchpad).
- Gun groups: R1 + D-pad right is the next one, R1 + D-pad left the previous one. "All weapons" is one of
  them. No keys to bind: it is the game's own mouse wheel.
- Speed limiter: in a ship, slide a finger up or down the touchpad. (The game's own Left Alt + mouse wheel.)
- Quantum: R2 starts the jump only when pulled right to its end, past a click.
- Another window in front: the game gets nothing from the controller any more, sticks and triggers included.
  Settings, General.
- After mobiGlas or Comms closes, a trigger you still hold does nothing until you let go of it.
- Direct commands: landing gear, lights, doors, power and others go to the game by name instead of as a key.
  What the game refuses goes out as its key. Each has a Test button and an off switch in the settings.
- Ship setup menu (R1 + touchpad): lag pips, staggered fire, precision lines, aim assist, gravity hold and
  proximity assist, as far as the game takes them.
- A HUD design of its own for on foot, ships and ground vehicles. Settings, HUD.
- The small lights go out when switched off, and Rails no longer moves the other designs.

NEW IN 0.25.0 (the redesign; never run on Windows yet)
- Four HUD designs: compact, ring, rails and strip (the one you had). Each says quiet, compact or full.
  Change them while playing: Mute + touchpad, "HUD design" and "HUD amount". Or in the settings, page HUD.
- Things that switch say whether they are on: lights, gear, wings, VTOL, decouple, power, helmet.
  A filled tile is on, a ring is off, "?" is a guess the game does not confirm.
- Ships and vehicles bring their maker's colours and corners.
- New above the HUD, only while it matters: drive spooling and calibrating, helmet off in no air, water, food
  or oxygen under a quarter, a new CrimeStat, drug level too high for another med pen.
- Fire says "armistice" where nothing fires, and which gun group fires.
- Quiet HUD: rest a finger on the touchpad and the words come back.
- The five small lights under the touchpad show your shields, or your health on foot.
- New settings window. The old look is under General, "This window".
- Trying out a feel in the settings no longer changes what your buttons do.
- Triggers that go dead in a ship: your own shots now bring them back. Please report it if it still happens.
- Haptics come back when the game's own shot data stops.
- D-BOX recordings only in test mode, and only the newest three are kept.

NEW IN 0.24.3
- No more HUD flicker on Fn or paddle strafing.
- Subtarget is gone; zoom shows the parts.
- Ships: right stick click only pings (no horn, no master mode; Cross twice still does that).
- L3 + R3 together hides the HUD, or brings it back.
- Quantum travel is suggested only while the drive is lined up on a target and ready.

NEW IN 0.24.2
- Unlock target (hold D-pad up, in vehicles hold Square) is now one quick LAlt+T. It sent LAlt+N,
  which calls ATC.
- Ship and turret fire on R2 is the left click. The pad trigger also stepped the weapon groups.

NEW IN 0.24.1
- Release target works (it is a long press).
- A held button is lit where it stands, and its hold part once held long enough. Only L1 and R1,
  pressed first, open a view of their own.
- Ship interaction (Triangle) locks like on foot, with the same options.
- Ship setup menu: R1 + touchpad. D-pad chooses, Cross uses, Circle closes.
- Options menu: Mute + touchpad. HUD size and place, trigger and rumble strength, hide HUD.
- Game menu: L2 is right click on the start menu too. Options also switches to the menu controls;
  press Options again if the two get out of step.

NEW IN 0.24.0 (first build of the big update, none of it run on Windows yet)
- Settings: click the diamond icon by the clock. Sliders with test buttons, every feel playable,
  HUD designer, button editor, "My changes". Your changes are kept in sc-user.
- Haptics: per weapon, ship weapon and ship profiles, trigger bump, footsteps, sync delay and lead,
  Learn a weapon. Finer haptics and the controller speaker are off until you switch them on.
- Headset: run the game through SteamVR and the HUD appears. Other runtimes: add
  http://127.0.0.1:51777 in OpenKneeboard as a Web Dashboard tab. Settings page "VR".
- Voice: hold Mute + R1, say one command, let go. First run "Get voice files.cmd" once.
  Typing by voice: "Get dictation files.cmd" once.
  Proximity voice (Mute + Triangle) also needs a virtual audio cable for the pad's microphone.

NEW IN 0.23.1
- Ground vehicles feel again, also the ones that send no telemetry (Ursa, MDC): R2 wall and kickdown
  click, brake on L2, and an engine rumble that follows the game's real revs.
- Ship space brake is both back paddles (it was both Fn, which the game did not take).

NEW IN 0.23.0
- mobiGlas, the star map and contacts opened with PS keep their controls in ships, turrets, ground
  vehicles and seats until closed (Circle or PS). Meanwhile nothing flies, drives or fires. If the game
  closed it another way, L1+Circle resets.
- A second SC Edge refuses to start while one is running.

NEW IN 0.22.6
- Setting an item down empties your hand on the HUD too; "Held item" stayed up.
- The game logs nothing when you throw, drop or eat an item, so "Held item" now goes after 20 seconds
  without use, or as soon as you press Square to put away. L2 or R2 brings it back.

NEW IN 0.22.4
- You feel your feet: a faint tap in the left or right grip for each step, stronger when you run, a
  small push as you jump and a thud as you land. "steps" in sc-edge.toml: 0 turns it off.

NEW IN 0.22.3
- Automatic fire (seen on the CQ7) kicks round by round; it was read as a beam and hummed.
- Request hangar sends Right Alt+N (it sent Left Alt+N).
- Release target sends Left Alt+N (it sent Left Alt+T).
- Master mode (Cross x2 in a ship) holds B for 1.2 s; it only tapped it.

NEW IN 0.22.2
- Out of rounds: R2 goes limp and each pull is one dry click. Reloading, changing gun or a shot brings the
  trigger back. It works once a gun has fired at least once (with the feed live), not on charged weapons.
  After a single-shot gun's last round, give it a second before the next pull is counted as dry.

NEW IN 0.22.1
- An empty gun stays quiet from the first pull: while the D-BOX feed is coming in, a hand gun kicks only
  when the game fires it. R2 keeps its resting resistance. A gun the game did not report would be quiet too.

NEW IN 0.22: the whole saved list
Start: close the D-BOX recorder window first (both use port 51666), then SC Edge, then the game.
Felt
- Quantum: R2 tightens while the drive spools and gives way at the press that goes. The rumble is
  strong as the jump takes hold and gone within 8 seconds, a buzz 10 s before arrival, a thud on arrival.
- Braking: both paddles in a ship grind while speed is being shed.
- Ground vehicles: full throttle by the wall at about half R2; past the click it also boosts (LShift).
  Heavier vehicles have a heavier wall and click.
- Tractor beam (L1 or R1 held): both triggers are a spring that firms up the further you pull.
- Missiles: launch feel by size. The size is a guess from the feed and not yet checked.
- Ship guns: bigger ones hit longer. R2 goes slack when no chosen gun is ready to fire.
- Hits from ahead on four-face ships: both triggers. Behind: both grips.
- Whatever the game itself rumbles on a gamepad now reaches your Edge.
- No idle throb any more (idle_hum in sc-edge.toml brings it back). Warnings and hits mute the rest.
On the HUD
- Health under half (foot, Zero G): Med pen and, with a medgun as your pistol, Medgun tiles flash
  above the strip, and the light bar flashes red. Gone above 52%.
- Quantum ready: a green tile above the strip. In a jump: time left, distance and destination.
- Craft without shields show no shield tiles. Words a little larger; changes fade over.
New in sc-edge.toml (100 is as made): master, weapons, hits, vehicle, alerts, steps, idle_hum.
"Feel test.cmd" plays every feel without the game, including ship guns by size.
Not in: speaker and fine haptics over Bluetooth (the next step after you have judged these), power and
doors through the game's own action list (still key presses), the wormhole prompt (on hold), a "target
locked" flash and an ammo count (the game tells neither).
Not tried in the game yet.

NEW IN 0.21: what the game really does, felt (D-BOX feed)
- SC Edge now takes the game's own D-BOX motion feed. No D-BOX software runs.
- Start SC Edge first, then the game. The HUD status reads "GAME DATA + DBOX" once the feed is live.
- Your shots kick as the game fires them (each gun keeps its own feel). Once a gun has been seen to
  report, a pull that fires nothing goes slack. A gun that reports nothing keeps the old guessed kick.
- Ship guns: a kick per real shot, stronger for bigger guns. Missile launch, explosions, jump point shake.
- Hits: ships with four shield faces keep the side from the game's telemetry. Others (fighters, small
  ships) take it from the D-BOX feed: left grip, right grip, both grips for behind, both triggers for
  ahead. Which way is which there is NOT yet checked in play.
- Tractor and weapon beams hum while the game says the beam is on.
- Telemetry must still be on: it says what you hold and where you sit.
- Everything the game sends over D-BOX is written to dbox-<number>.jsonl in this folder, and each hand
  shot is noted in sc-edge.log. It can grow by a few MB a minute; delete old ones when you like.

The D-BOX connector folder is C:\ProgramData\D-BOX\Gaming\LiveMotion\StarCitizen . It needs D-BOX's dbxLive64.dll, which is not part of this package, a config pointing at
127.0.0.1:51666 and livemotion.crt. SC Edge needs that certificate with its key in sc-user\dbox. To undo: use the restore command of the tool that set it up.
To switch it off only: dbox = false in sc-edge.toml.
CIG has not said this is allowed. See DISCLAIMER.md.
Required Notice: Copyright m1ndgames (https://github.com/m1ndgames/sc-api). The protocol and event
meanings come from sc-api and poxin13/sc-shaker (PolyForm Noncommercial 1.0.0). Personal use only.
Not tried against the game yet.

NEW IN 0.20
Ship
- D-pad up: tap lock target, twice subtarget, hold unlock. Down: gear, twice all doors, hold hangar.
  Left: lights, hold lamp. Right: wing config, hold to charge the ping and let go to send it.
- R1 is the power layer and never reaches the game. Twice: switch submode. Held: Triangle ready,
  L1 all power off / on. Cross engines, Circle shields, Square guns: press twice for on / off, or keep
  one held and use the D-pad (up more, down less, left max, right reset all).
  In mining and salvage R1 still runs the laser.
- Square: decoy, hold noise. Hidden in NAV. It flashes above the HUD when a missile is coming.
- Strafing shows above the HUD only while you do it.
- Quantum drive ready: the R2 tile pulses green, so does the light bar, and two short buzzes every
  3 seconds until you jump.
- R2 reads Fire, or Quantum travel in NAV. "Target locked" is not in: the game reports no lock.
- Change view and Wing config / VTOL / Engines are gone from the camera and the strip where they repeated.
Everywhere
- Back (both back paddles) stands beside the legend, only when there is something to leave.
- Held item: its own pill with Left click and Right click.
- Zero G has its own set, brake on both Fn. Tractor beam tiles say Left MB and Right MB.
- Torch and laser "shown state" switch only while their combination is held.
Not tried in the game yet: the ping charge, the quantum ready moment, lamp, wing config, power keys.

NEW IN 0.19
- Changes from testing 0.18.0 (ship power on L1, paddles strafe left / right, Fn down / up).
- Triangle locks again: Circle on foot no longer leaves the app thinking a menu is open.
- Right stick look is faster, mostly in the middle of its travel.
- mobiGlas and map: where to go on the top row, what to do below, keyboard in the middle. Its tabs stay mobiGlas.
- Contacts (D-pad right in mobiGlas): left and right click, scroll, keyboard.
- Ship HUD is the same in SCM and NAV. What the game says is on has a filled pill.
- Holding PS does nothing.

NEW IN 0.18
Driving
- Right stick looks round as the mouse alone, evenly at every angle (look_speed, look_curve).
- R2 / L2 drive by how far you pull. No W or S is sent.
- Triangle held 2 s locks interaction: Triangle leaves, Cross / Circle click, D-pad up / down scroll,
  the triggers keep driving.
- Hold L1 for power: Triangle ready, Circle shields (hold: leave seat), Square guns (hold: gimbal mode),
  Cross engines (hold: all off).
- D-pad: left mode, right doors, down scan ping. Square: lock target (hold: unlock).
On foot and menus
- Keyboard: hold L1 in the inventory, mobiGlas or star map. The X key or Circle closes it.
- PS menu only while PS is held. Camera moved to Create.
- Back in mobiGlas and map sends Esc, so it cannot reopen them. L1 + Circle on foot resets the HUD.
- Rotate Obj no longer sticks. Tractor: D-pad down puts it away, the finger aims, Cross does nothing.
- Quick transfer holds Shift longer. A locked mode makes the light bar flash.

NEW IN 0.17.1
- Camera panels: the four saved views are listed last.

NEW IN 0.17
- Your own keys: the app reads the game's actionmaps.xml and sends what you bound. Its window lists each one.
- Tractor beam: hold D-pad up for Rotate Obj. Finger = fine turn, right stick = turn, R2 / L2 = roll.
  Outside it R2 / L2 move the load away or closer, faster the deeper you pull. A swipe alone does nothing.
- Interaction mode: Cross clicks, Circle right-clicks, Square customizes. Other buttons do nothing there.
- Empty hands: Square is Customize (middle click).
- Slips: for 0.2 s after a layer opens or closes presses are ignored (guard in sc-controls.toml), and in a
  layer the same button twice in a hurry counts once.
- Camera views with Options + Fn or a paddle now hold F4.
- HUD: lean, crouch and jump are not shown (they still work; hide = [] in sc-user\hud.toml shows them).
  A dot shows on (green) or off; "?" means guessed from your presses. L1 + Options turns the torch guess over.
  The drawn weapon's name is shown.
- The controller's light bar takes the colour of the layer or panel you are in.
- [tuning] in sc-controls.toml: turning speed with stick and finger, trigger curve.

NEW IN 0.16
- Back: both back paddles together closes whatever panel is open. L1 + touchpad resets the HUD without sending anything.
- Left paddle: tap crouch, hold prone. Circle does nothing on foot.
- D-pad: up = rifle (hold: weapon wheel), right = pistol (hold: grenade wheel), left hold = med pen wheel.
- Triangle held 3 s locks interaction mode; Triangle again leaves. Cross clicks, R2 / L2 zoom.
- Camera: Options held, then press the touchpad for the advanced camera.
- mobiGlas and the star map have their own panel on foot.
- Customize is gone from the pad.
- The folder sc-user (beside this version's folder) keeps your look, pictures and own buttons into new versions.
  Changes to it, and to sc-controls.toml, apply while the app runs.
```

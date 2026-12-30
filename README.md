# SC Edge

**A DualSense Edge controller that knows where you are in Star Citizen.** Button layers that follow what you are doing, a HUD that shows only what works right now, and haptics, triggers, lights and voice to go with it. For Windows.

**Early, rough, and looking for help.**

> This project is unofficial and independent. It is neither endorsed nor supported by Roberts Space Industries or Cloud Imperium Games.

> [!WARNING]
> The optional "game data" haptics use D-BOX's connector, `dbxLive64.dll`, in a way it was not made for.
> CIG has not said this is allowed, and nobody knows how Easy Anti-Cheat treats it. You could lose your account.
> It is off until you set it up yourself. **Read [DISCLAIMER.md](DISCLAIMER.md) first.**

[![The layout following what you are doing](docs/img/layouts.gif)](docs/video/sc-edge-montage.mp4)

**[Watch the full video (about 3 minutes, no sound)](docs/video/sc-edge-montage.mp4)** (made before 0.27.3)

**New in 0.27.3, not yet tried on Windows or in the game:** nine HUD designs, a HUD you can take apart, red alert, a ship start-up check, check lists, landing by feel and a co-pilot voice. See [CHANGELOG.md](CHANGELOG.md).

[The story](#the-story) · [Screenshots](#screenshots) · [Features](#features) · [What it is built on](#what-it-is-built-on) · [Help wanted](#where-help-is-wanted) · [How to use it](#how-to-use-it-version-0273) · [Build](#build)

## The story

My son mildly damaged my Xbox Elite V2, I sent it off for repair, and for Christmas I got a DualSense Edge. I had no idea where that would take me.

First I hit the limits of DualSense haptics on PC, especially over Bluetooth. So I built my own GTA 6 PC mod for enhanced haptics and engine rumble, and even tested it from 150 km away from my PC.

Then I remembered the CouchCitizen days, back in the 3.x builds, when I longed for something better so I wouldn't have to buy flight sticks.

The thing that always got me about playing Star Citizen on a controller is memorising everything: what each button does, and what it does on foot, in a ship, in a car, in a fight. So what if the controller just *knew*?

The game's telemetry and logs say when you have a weapon in your hand, when you are in a seat and what you are flying. SC Edge changes the button layers to match. And why stop there? Triggers that feel different per weapon, lights when a missile is coming, a HUD on screen or in the headset, and voice for the things hands are too busy for.

I feel we are 95% there. What is left is the hard part: testing, design, and other people's setups. It was made with AI help, because I don't have the skills to build it myself.

## Screenshots

### In the game

From testing, with an earlier build and its HUD. Player names and chat are blurred.

| On foot | In a ship |
|---|---|
| ![HUD on foot](docs/img/ingame-on-foot.jpg) | ![HUD in a ship](docs/img/ingame-ship.jpg) |
| **Tractor beam** | **Aiming** |
| ![HUD with the tractor beam](docs/img/ingame-tractor.jpg) | ![HUD while aiming](docs/img/ingame-aiming.jpg) |
| **Inventory** | **Star map** |
| ![HUD in the inventory](docs/img/ingame-inventory.jpg) | ![HUD on the star map](docs/img/ingame-starmap.jpg) |

### Nine HUD designs

![The nine HUD designs, drawn by the app](docs/img/hud-designs.png)

![The strip in different situations](docs/hud.png)

### Popups, keyboard and voice

![A quantum jump walked through by popups](docs/img/quantum.gif)

These four are **mock-ups**: the app's own popups and keyboard drawn over game screenshots.

| Quantum ready | Missile incoming |
|---|---|
| ![Mock-up of the quantum popup](docs/img/mockup-quantum.jpg) | ![Mock-up of the missile popup](docs/img/mockup-missile.jpg) |
| **Keyboard in the inventory** | **Keyboard on the star map** |
| ![Mock-up of the keyboard over the inventory](docs/img/mockup-inventory-keyboard.jpg) | ![Mock-up of the keyboard over the star map](docs/img/mockup-starmap-keyboard.jpg) |

![The list of voice commands](docs/img/voice-commands.png)

### Settings window

Pictured without the game, with a few sample ships and ship guns listed.

| Controls | Haptics |
|---|---|
| ![Button editor](docs/img/app-controls.png) | ![Haptic strengths](docs/img/app-haptics.png) |
| **Per hand weapon** | **Per ship weapon and ship** |
| ![Per hand weapon tuning](docs/img/app-per-hand-weapon.png) | ![Per ship weapon and ship tuning](docs/img/app-per-ship-weapon-and-ship.png) |
| **Learn a weapon** | **HUD designer** |
| ![Learn a weapon](docs/img/app-learn-a-weapon.png) | ![HUD designer](docs/img/app-hud-designer.png) |
| **Voice** | |
| ![Voice settings](docs/img/app-voice.png) | |

### Controller feels

![Illustration of the designed controller feels](docs/haptics.gif)

This one is an illustration of what the feels are designed to do, not a measurement.

## Features

Every action starts with your own press or spoken command. Game data only decides what the next press means. The app changes no game files.

One person plays with it on one PC. **(new)** marks what has not been tried in the game yet, or barely.

### Layers that follow you

- The Edge becomes a layered controller: presses reach the game as a virtual Xbox pad, keyboard keys and mouse.
- Separate sets for: on foot with empty hands, weapon drawn, aiming, tool, medical gun, med pen, grenade, held item, melee, tractor beam, zero-G, seated, ship, turret, ground vehicle, mining, salvage, scanning, missiles, inventory, mobiGlas, star map, contacts and game menus.
- Held layers: **L1** for yourself (inventory, helmet, lights, visor, leaving the seat), **R1** in a ship for power, guns and modes, **Mute** for comms, **Create** for the camera (with four saved views and an advanced camera), and a rotate layer for the tractor beam.
- Taps, holds, double taps and two-button combinations, so one button can carry several actions.
- Back paddles strafe or crouch and jump; Fn buttons lean and roll; both paddles together look around in a ship.
- Reads your own key bindings from `actionmaps.xml` and sends what you bound.
- Ship commands can go to the game **by name** through its action service (gear, lights, doors, power, flight ready, master mode, weapon pips, gravity hold and more), so no key binding can clash. What the game refuses goes out as its key.
- With another window in front, the game gets nothing from the pad.

### Touchpad, tilt and typing

- The touchpad is a mouse on screens with a cursor, and aims finely with a gun drawn.
- Swipe to set the speed limiter in a ship.
- **Tilt to aim** with a gun out and L2 held, in turrets too.
- A small keyboard on the HUD, typed from the pad, for the inventory, star map, mobiGlas and chat.

### HUD

- Shows the buttons that work at this moment, and whether things like lights, gear, wings, power or helmet are on.
- **Nine designs (new):** Compact, Keys, Orbit, Core, Cluster, Classic ring, Line, Rails and Strip. A different one can be used on foot, in ships and in ground vehicles.
- **(new)** Four finishes (solid, glass, hologram, bare), seven ways to change layers, and a visor curve.
- **(new)** Take the HUD apart: left hand, right hand, middle and the rest are boxes of their own to drag and size. Every design keeps its own arrangement.
- Three amounts of detail: quiet, compact, full.
- Health, water and food on foot; shields, hull and fuel in a ship.
- Takes the colours and corners of your ship's maker.
- Warnings only while they matter: helmet off with no air, low oxygen, water or food, a new CrimeStat, too many drugs.
- **Popups (new)** for quantum spool, calibration, ready and arrival, incoming missiles and med pen, in four styles of animation.
- **(new)** Rest: after ten seconds without news the HUD thins out, and any press or warning brings it back.
- Drag and resize the boxes on screen. Ctrl+Alt+H or L3+R3 hides them.

### Moments (all new)

- **Red alert:** with a missile on its way everything else fades and the decoy button stands large, with how many are left.
- **Ship start-up:** take a pilot's seat and its systems are checked line by line while the dials sweep.
- **What a hit cost you:** shields, hull or health drop at once, and the lost part drains away in red.
- **Check lists** for take-off, landing, before a jump and leaving. The game's data ticks a line; you press every button.
- **Landing by feel:** height and sink rate above the HUD, and ticks in the grips that quicken as the ground nears.
- **Contract line:** what is next, how far and how long is left.
- **Breath and heartbeat** you feel when out of breath or low on oxygen.
- **Co-pilot voice:** 23 short lines in four voices, in the headset or the controller's speaker, or off.

### Triggers, rumble and lights

- Adaptive triggers per hand weapon and fire mode, and per ship gun family and size: single shot, automatic, charge and release, beams, scatterguns, rockets.
- A dry click and a limp trigger when the magazine is empty (needs D-BOX).
- Steps in the left and right grip, a push as you jump and a thud as you land (needs D-BOX).
- Quantum: R2 tightens while the drive spools and breaks at its very end, then the jump, a buzz before arrival and a thud.
- Ground vehicles: a throttle wall with a kickdown click, weight by vehicle class, engine rumble.
- Braking, hits with their side, missile launches and explosions.
- **(new)** Ship engine hum: weight by ship class, character by maker, working harder with boost and hard turns.
- **(new)** Tractor beam: triggers stay limp until something hangs on the beam, then a click and a slow hum.
- Light bar shows the layer and warnings; the five small lights show shields or health.
- **(new)** Finer haptics through the voice coils and sounds from the controller speaker, over Bluetooth. Off by default.

### Voice

- Offline voice commands through the controller's own microphone: hold Mute + R1, say one, let go. About twenty commands, and your own words if you like.
- **(new)** A list shows what you can say where you are, then what was understood.
- **(new)** Typing by voice into chat and search boxes. It types the words; Enter stays yours.
- **(new)** Proximity chat with the pad's microphone, through a virtual audio cable.

### VR

- **(new)** The HUD as a SteamVR overlay, or through OpenKneeboard for other headset runtimes.

### Make it yours

- A settings window from the tray icon: a button editor, a HUD designer, "My changes", and test buttons for the feels.
- Grip strength, trigger force, bump position and delay for **each hand weapon and each ship weapon**, and feel and engine hum for each ship and maker.
- **Learn a weapon:** press start, fire it, press stop, and get a draft profile.
- Two menus worked from the pad: ship setup (R1 + touchpad) and app options (Mute + touchpad).
- Your changes live in their own folder and carry over to new versions.

## What it is built on

**What the app listens to**

- The official **Star Citizen telemetry service** and RSI's Star Citizen SDK (in `sdk/`): what you hold, where you sit, ship state, quantum drive, and commands by name.
- `Game.log`, read only: the item in your hand.
- `actionmaps.xml`, read only: your key bindings.
- Optionally the game's **D-BOX motion feed**: real shots, hits, blasts, footsteps.

**Other people's work**

| Project | What it gave SC Edge |
|---|---|
| [m1ndgames/sc-api](https://github.com/m1ndgames/sc-api) and [poxin13/sc-shaker](https://github.com/poxin13/sc-shaker) | The D-BOX protocol and what its events mean |
| [dualsense-companion](https://github.com/vingt-2/dualsense-companion) by vingt-2, [SAxense](https://github.com/egormanga/SAxense), dualwave and Nielk1's captures | The Bluetooth reports for haptics and speaker |
| scunpacked | Weapon and ship data from the game |
| [PetitCastor/inventory-tracker](https://github.com/PetitCastor/inventory-tracker) | Sample log lines for the tests |
| [HidHide](https://github.com/nefarius/HidHide) and [ViGEmBus](https://github.com/nefarius/ViGEmBus) by Nefarius | Hiding the real pad, and the virtual one |
| [Vosk](https://alphacephei.com/vosk) | Voice commands |
| [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) | The co-pilot's recorded lines (synthetic voices, not real people) |
| NVIDIA Parakeet, run by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Typing by voice |
| [OpenVR](https://github.com/ValveSoftware/openvr) and OpenKneeboard | The HUD in the headset |

Written in Rust. **Ideas** came from the CouchCitizen profiles of the 3.x days and from the adaptive-trigger mods for GTA. Licences are in [NOTICE.md](NOTICE.md).

## Where help is wanted

1. **Testing on other setups:** other ships and vehicles, other bindings, other headsets.
2. **HUD, UI and animation design.**
3. **Xbox and Elite layouts.** A pad without paddles is the hard one, mostly for strafing up and down. One idea: the D-pad for strafe, and more layers on the right-side buttons combined with the contextual ones.
4. **Menus.** Telemetry does not say when the inventory, mobiGlas or weapon customisation is open, so the app guesses from your presses and can get out of step. Is there a better signal?
5. **Actions the game does not report:** fire mode, throw, drop, eat, empty magazine, scan ping, target lock.
6. **Haptics:** which side a D-BOX hit comes from (unchecked), and guns not yet tried (pistol, LMG, energy).
7. **Is the D-BOX method acceptable?** An answer from CIG, or what you know about it.

Open an issue for any of these. Please leave logs with names, ids and your passphrase out.

## Needs

- Windows, Star Citizen with Game Telemetry turned on, and a DualSense Edge. The layout uses the Fn buttons and back paddles.
- [HidHide](https://github.com/nefarius/HidHide), which hides the real pad while the app runs.
- [ViGEmBus](https://github.com/nefarius/ViGEmBus), the virtual pad. Its author has retired it and archived the repository.

## Build

There is no ready-made download yet. With Rust and `protoc` installed:

```
cargo test
cargo build --release
```

Then copy the `ui` and `pages` folders beside `sc-edge.exe`. For the headset HUD through SteamVR, also put
Valve's [`openvr_api.dll`](https://github.com/ValveSoftware/openvr/tree/master/bin/win64) there.

For voice, copy the `.cmd` files from `package` there and run them once. `Get voice files.cmd` downloads the
Vosk recogniser and a small English model (about 55 MB, Apache 2.0). `Get dictation files.cmd`, for typing by
voice, downloads NVIDIA's Parakeet model (CC BY 4.0) and sherpa-onnx (about 680 MB).

Cross-building from Linux: add `--target x86_64-pc-windows-gnu` (needs `mingw-w64`).
`cargo run --example preview <existing folder>` draws the HUD pictures without the game.

## How to use it (version 0.27.3)

### Before the first start

- Install [HidHide](https://github.com/nefarius/HidHide) and [ViGEmBus](https://github.com/nefarius/ViGEmBus), and close HidHide's settings window.
- In the game: Options > Comms, FOIP, VR & Head Tracking. Turn **Game Telemetry** on and copy the passphrase. Turn **Game Telemetry Actions** on too if you want commands by name.
- Run the game in a window or borderless, or the HUD will not show.

### Close other controller tools first

Close **reWASD, DSX** and anything like them, and Steam too if presses count twice (Steam Input can hold the Edge).

Why: SC Edge reads the real Edge, hides it, and gives the game a virtual Xbox pad instead. Another tool that reads the Edge passes your presses on a second time, so one press does two things, or does something from that tool's layout. It can also overwrite the triggers, rumble and light bar. HidHide keeps the real pad from programs that open it later, but whatever already holds it may go on seeing it. That is also why the order below matters.

### Starting, in this order

1. Connect the DualSense Edge.
2. Start `sc-edge.exe`. The first time, paste the telemetry passphrase when asked.
3. **Wait for the OK** in its window: `Checked: other programs cannot open the real Edge while this runs.` and then `Virtual Xbox pad ready. Start the game now if it is not running yet.`
4. **Only then start Star Citizen.** If the game was already open, close it and start it again, because it may still hold the real Edge.

If the window says the Edge is NOT hidden, the app stops instead of sending double input. Close the other tools, reconnect the pad and start again.
Once you are in the game, the HUD should read that game data is coming in.

To stop, close the app's window or pick Quit from the diamond icon by the clock. The real Edge comes back.
If it stays hidden after a crash, run `sc-edge.exe --restore`.

### Shortcuts

| Do this | What happens |
|---|---|
| Ctrl+Alt+H on the keyboard, or L3 + R3 together | Hide or show the HUD |
| Mute + touchpad | App menu: HUD design and amount, size and place, trigger and rumble strength, tilt to aim, hide HUD, reset buttons |
| R1 + touchpad (in a ship) | Ship setup menu |
| Rest a finger on the touchpad | A quiet HUD shows its words again |
| Hold Create + Options for a second | Switch SC Edge's layers off (plain gamepad) and on again |
| L1 or R1 with both back paddles | Start the layers afresh if the HUD and the game get out of step (in a vehicle use R1) |
| Both back paddles | Close the open panel |
| Diamond icon by the clock | Settings, hide or show the HUD, move the HUD boxes, quit |

In the menus the D-pad chooses, Cross uses and Circle closes.

### Testing functions

**This is still a testing build**, and some of its testing tools are part of it. Start them from a command prompt in the app's folder:

| Command or button | What it does |
|---|---|
| `sc-edge.exe --demo` | Plays the feels without the game. The D-pad moves between them |
| `sc-edge.exe --test` | Test mode: records what you pressed and what went to the game, in `test\` beside the app |
| Mute + Cross, held (test mode) | A short hold saves a screenshot; hold longer to record a voice note with it |
| `sc-edge.exe --restore` | Shows the real Edge again after a crash |

The settings window also has test buttons for the feels, commands and popups. Test mode saves pictures of your screen and your voice, so look through the folder before you share any of it.

## Optional: D-BOX game data

Read [DISCLAIMER.md](DISCLAIMER.md) first. D-BOX's `dbxLive64.dll` is not part of this repository.

The connector setup is not scripted here. The tools in [poxin13/sc-shaker](https://github.com/poxin13/sc-shaker)
or [m1ndgames/sc-api](https://github.com/m1ndgames/sc-api) make a certificate and point the connector at port 51666.
Then copy their `livemotion.crt` and `livemotion.key` into a folder `sc-user\dbox` beside the app's folder.
This path has not been tried from a clean PC. To undo, use the restore command of the tool you used.
To switch only this app's part off, set `dbox = false`.

## Your data

- The app talks to the game on your own PC and sends nothing to the internet. Its settings window and
  OpenKneeboard page are served to this PC only.
- Voice is recognised on your PC. Proximity chat passes the pad's microphone to the game while you use it.
  Only the two "Get ... files" scripts download anything.
- Your telemetry passphrase is kept in `sc-edge.toml`. Do not share that file.
- `sc-edge.log` and, with D-BOX on, `dbox-*.jsonl` record what happened in play. They stay on your PC until you delete them.
- `--test` mode also saves screenshots, button presses and voice notes from the controller's microphone in `test\`.

Support and privacy questions: open an issue on this repository.

## Credits and licence

Free, for non-commercial use only, under [PolyForm Noncommercial 1.0.0](LICENSE.md).
The `sdk/` folder is RSI's Star Citizen SDK under its own [terms](sdk/LICENSE). See [NOTICE.md](NOTICE.md).

Game screenshots and game art in the pictures and video belong to Cloud Imperium Games and are not covered by
this project's licence. Much of this code was written with AI help (Claude). Review it before you trust it.

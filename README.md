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

**New in 0.33.0, not yet tried on real hardware:** one single program with a Start and a Logs page, start with Windows, a clip recorder, an AI helper and a new way of reading the controller. Since 0.27.3 also: nine HUD designs, a HUD you can take apart, red alert, check lists and a co-pilot voice. See [CHANGELOG.md](CHANGELOG.md).

[The story](#the-story) · [Screenshots](#screenshots) · [Features](#features) · [What it is built on](#what-it-is-built-on) · [Help wanted](#where-help-is-wanted) · [How to use it](#how-to-use-it-version-0330) · [Build](#build)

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

### Helmet visor for VR

Drawn by the app itself, not yet proven in a headset.

![Setting up the visor with the controller](docs/img/visor-setup.png)

![Line designs for the visor](docs/img/visor-lines.png)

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

### Your ship, live (new)

- Liquid tanks in the dials that swing as you turn, brake and are hit: hydrogen and quantum fuel in a ship, health and water on foot.
- A box with your ship filled with what is left of its hull, each shield face around it, and fuel with the minutes left.
- Altitude on a rolling scale that becomes a landing pad as you come down, then scores how softly you landed.
- **SINK RATE** and **PULL UP** warnings with an alarm, felt in the grips and L2.
- Parking-style landing beeps, and a HUD with weight that sways against your turns.

### Extras (all new, each a switch that is off until you turn it on)

- **Helmet visor for VR:** a HUD that wraps around you like the inside of a helmet, with the middle left free. Set it up in the headset with the controller, with a place and size for each part, and pick from several line designs.
- **Eye tracking in VR:** on headsets that tell SteamVR where you look, the visor part you look at grows, comes nearer the middle and clears up. Off by default, with a Test button and an eye check that makes up for how far off your gaze is. Not yet tried in a headset.
- **Cards at the side:** who destroyed your ship, where your gear lies, what helps with an injury, a hauling run sheet, what to switch off to be seen from less far, and more.
- **Instruments:** quantum jump arcs, a ship hologram, where a hit came from, warning lamps, your heartbeat, frost on the visor and a bobblehead.
- A HUD that turns over in a fight and cracks where the ship is broken; three more finishes (worn, comic, ink); saved looks you can share.
- **Phone panel:** your ship's state and large buttons on a phone or tablet in your home network.
- **Logbook** of each evening's flights, jumps, landings and earnings, and clips that save themselves.

Most have a Test button on page Ideas that shows them without the game.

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
- **(new)** Answers read aloud, made on your PC, for the headset or always. Ten voices, thirty languages. Off until you download the voice (163 MB) on page Voice.
- **(new)** In zero-g, Cross held brakes, as in a ship. Both paddles still do.
- **(new)** Commands that set a state whatever it was: "gear down", "shields off", "lights on", "travel mode", "combat mode" and the like.

### VR

- **(new)** The HUD as a SteamVR overlay, or through OpenKneeboard for other headset runtimes.
- **(new)** While the game runs in the headset: Mute + R3 recenters, held it goes to theater mode and back. By voice too: "center view" and "theater mode".
- **(new)** The chat's newest lines and the AI's answers stand above the HUD in the headset as well.

### One program (new)

- Everything is inside `sc-edge.exe`. Your settings, logs and voice files live in one folder, `sc-user`, and carry over to new versions.
- A **Start page** says what works and what is missing: controller, buttons, game data, D-BOX. The passphrase, voice downloads, feel test and test mode are buttons there.
- **Start with Windows:** it waits by the clock and wakes when Star Citizen starts.
- A **Logs page**, with one button that packs a report without your passphrase, keys or names.

### Clips (new, not proven yet)

- Mute + D-pad right: tap to save the last 30 seconds, hold to start and end a recording. Ctrl+Alt+S and Ctrl+Alt+R do the same.
- The last 30 seconds are only kept ready after you switch that on. Clips land in your Videos folder with a list of your presses, and can leave the HUD out.
- In VR a clip shows what you see in the headset, the game with the visor and HUD and nothing of your desktop. It needs SteamVR, and it has not been tried with a real headset yet.

### AI helper (new, not proven yet)

- **Bring your own AI.** It is off until you pick one on page AI helper: Claude, ChatGPT, Gemini, Ollama, LM Studio, or anything that talks like OpenAI's chat completions.
- Claude, ChatGPT and Gemini need your own API key, billed by them apart from any chat subscription. Ollama and LM Studio run on your PC.
- Bring your own key, and mind your provider's terms: they set who may use the service and where.
- **Gemini users in the EEA, Switzerland or the UK:** [Google's terms](https://aistudio.google.com/docs/terms) say that only Paid Services may be used when making API clients available to users there, and that you must be 18 or older to use the API. Read them before you pick Gemini.
- In the game, Mute + D-pad left asks about what is on the screen; hold it to say your question.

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
| scunpacked, and StarCitizenWiki's scunpacked-data | Weapon and ship data from the game |
| [PetitCastor/inventory-tracker](https://github.com/PetitCastor/inventory-tracker) | Sample log lines for the tests |
| [HidHide](https://github.com/nefarius/HidHide) and [ViGEmBus](https://github.com/nefarius/ViGEmBus) by Nefarius | Hiding the real pad, and the virtual one |
| [Vosk](https://alphacephei.com/vosk) | Voice commands |
| [Supertonic 3](https://huggingface.co/Supertone/supertonic-3) by Supertone | Reading answers aloud (downloaded by you; its OpenRAIL-M licence limits what the voice may be used for) |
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

The result is one file, `sc-edge.exe`. For the headset HUD through SteamVR, put Valve's
[`openvr_api.dll`](https://github.com/ValveSoftware/openvr/tree/master/bin/win64) into `package` before you build, or beside the program.
The voice files are downloaded when you press their button in the settings: Vosk with a small English model
(about 55 MB, Apache 2.0) and, for typing by voice, NVIDIA's Parakeet (CC BY 4.0) with sherpa-onnx (about 680 MB).

Cross-building from Linux: add `--target x86_64-pc-windows-gnu` (needs `mingw-w64`).
`cargo run --example preview <existing folder>` draws the HUD pictures without the game.

## How to use it (version 0.33.0)

### Before the first start

- Install [HidHide](https://github.com/nefarius/HidHide) and [ViGEmBus](https://github.com/nefarius/ViGEmBus), and close HidHide's settings window.
- Put `sc-edge.exe` in a folder of its own.
- Run the game in a window or borderless, or the HUD will not show.
- In the game: Options > Comms, FOIP, VR & Head Tracking. Turn **Game Telemetry** on and copy the passphrase. Turn **Game Telemetry Actions** on too if you want commands by name.

### Close other controller tools first

Close **reWASD, DSX** and anything like them, and Steam too if presses count twice (Steam Input can hold the Edge).

Why: SC Edge reads the real Edge, hides it, and gives the game a virtual Xbox pad instead. Another tool that reads the Edge passes your presses on a second time, so one press does two things, or does something from that tool's layout. It can also overwrite the triggers, rumble and light bar. HidHide keeps the real pad from programs that open it later, but whatever already holds it may go on seeing it. That is also why the order below matters.

### Starting, in this order

1. Connect the DualSense Edge.
2. Start `sc-edge.exe`. Its icon appears by the clock; a click opens the settings window.
3. The first time, on page **Start**, paste the telemetry passphrase under Game data and save it.
4. **Wait for the OK:** on page Start, *Controller* is green and *Buttons* says that the game gets a virtual controller and your real Edge is hidden from it.
5. **Only then start Star Citizen.** If the game was already open, close it and start it again, because it may still hold the real Edge.

If *Buttons* says they are off, it also says why. Close the other tools and press **Try again**.
*Game data* turns green once you are in the game.

To stop, pick Quit from the icon by the clock. The real Edge comes back.
If it stays hidden after a crash, start the app once more and quit it, or run `sc-edge.exe --restore`.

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
| Mute + R3 (in VR) | Tap: recenter. Hold: theater mode and back |
| Mute + Cross, held | Record a note with a screenshot; switches test mode on by itself |
| Mute + D-pad right | Tap: save the last 30 seconds. Hold: start or end a recording |
| Mute + D-pad left | Ask the AI about what is on screen; hold to say the question |
| Diamond icon by the clock | Settings, hide or show the HUD, move the HUD boxes, quit |

In the menus the D-pad chooses, Cross uses and Circle closes.

### Testing functions

**This is still a testing build**, and some of its testing tools are part of it. The feel test and test mode are buttons on page Start, or start them from a command prompt:

| Command or button | What it does |
|---|---|
| `sc-edge.exe --demo` | Plays the feels without the game. The D-pad moves between them |
| `sc-edge.exe --test` | Test mode: records what you pressed and what went to the game, in `sc-user\test` |
| Mute + Cross, held | A short hold saves a screenshot; hold longer to record a voice note with it. Switches test mode on if it was off |
| `sc-edge.exe --restore` | Shows the real Edge again after a crash |

The settings window also has test buttons for the feels, commands and popups. Test mode saves pictures of your screen and your voice, so look through the folder before you share any of it. The Logs page packs a report for a bug, without passphrase and names.

## Optional: D-BOX game data

Read [DISCLAIMER.md](DISCLAIMER.md) first. D-BOX's `dbxLive64.dll` is not part of this repository.

The connector setup is not scripted here. The tools in [poxin13/sc-shaker](https://github.com/poxin13/sc-shaker)
or [m1ndgames/sc-api](https://github.com/m1ndgames/sc-api) make a certificate and point the connector at port 51666.
Then copy their `livemotion.crt` and `livemotion.key` into the folder `sc-user\dbox`.
This path has not been tried from a clean PC. To undo, use the restore command of the tool you used.
To switch only this app's part off, set `dbox = false`.

## Your data

- **Nothing goes to the internet unless you ask for it.** If you use the AI helper, your words, the last few questions and answers,
  and a picture of your screen if you asked with one, go to the AI you picked, on your own account. The game's telemetry is only
  given to an AI that runs on your PC.
- Your API keys are encrypted by Windows for your own account. The settings window and OpenKneeboard page are served to this PC only.
- **Phone panel (off until you switch it on):** it then answers devices in your home network that have its address with the key in it.
  Anyone who has that address can see the panel and, if its buttons are on, press them. You can make a new key at any time.
- Voice is recognised on your PC. Proximity chat passes the pad's microphone to the game while you use it.
- Clips stay on your PC. They record everything the PC plays, voice chat too, so ask your friends before you share one.
- Your telemetry passphrase is kept in `sc-user\sc-edge.toml`. Do not share that file.
- Logs and, with D-BOX on, recordings of its feed stay on your PC.
- Test mode also saves screenshots, button presses and voice notes from the controller's microphone.

Support and privacy questions: open an issue on this repository.

## Credits and licence

Free, for non-commercial use only, under [PolyForm Noncommercial 1.0.0](LICENSE.md).
The `sdk/` folder is RSI's Star Citizen SDK under its own [terms](sdk/LICENSE). See [NOTICE.md](NOTICE.md), and [LICENCES.txt](LICENCES.txt) for everything inside the program.

Game screenshots and game art in the pictures and video belong to Cloud Imperium Games and are not covered by
this project's licence. Much of this code was written with AI help (Claude). Review it before you trust it.

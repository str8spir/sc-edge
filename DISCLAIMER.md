# Disclaimer: read before you use SC Edge

Use it at your own risk. It comes with no warranty.

## The D-BOX DLL (`dbxLive64.dll`)

Star Citizen loads D-BOX's connector from `C:\ProgramData\D-BOX\Gaming\LiveMotion\StarCitizen`.
The optional game-data haptics change that connector's settings and certificate so that it talks to SC Edge
instead of D-BOX's own software.

- **CIG has not said this is allowed.** SC Shaker, which uses the same method, warns it may break the game's terms of service.
- **Anti-cheat risk is unknown.** The DLL is loaded into the game's process. A warning, suspension or ban cannot be ruled out.
- **It is a third party's program running inside your game.** Take `dbxLive64.dll` only from D-BOX's own installer.
  A DLL from anywhere else could be anything.
- **It changes files outside this app's folder**, and D-BOX software or hardware you own may stop working until you restore them.
- **A certificate's private key is on your disk.** Do not share `livemotion.key`.
- **D-BOX has not approved this use** either, and its own licence terms apply to its software.

Without this setup SC Edge never receives D-BOX data.

## The rest of the app

- RSI's terms forbid macro and automation programs. SC Edge only acts on your own presses and spoken
  commands, but it does send holds, double taps and key combinations, and no one at CIG has reviewed it.
- It reads `Game.log` to know what is in your hand. That is not one of the SDK's telemetry interfaces.
- It installs nothing by itself, but it relies on the HidHide and ViGEmBus drivers. While it runs, your real pad is hidden from games.
- A wrong guess about which screen is open can send a key you did not expect.

If CIG says any of this is not allowed, stop using it.

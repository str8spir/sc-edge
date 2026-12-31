# Notices

Required Notice: Copyright (c) 2026 str8spir (SC Edge)
Required Notice: Copyright m1ndgames (https://github.com/m1ndgames/sc-api)

| Part | From | Terms |
|---|---|---|
| `src/dbox/`, `proto/LiveMotion.proto` | Follows m1ndgames/sc-api and poxin13/sc-shaker. The proto was reconstructed by sc-api from D-BOX's software. | PolyForm Noncommercial 1.0.0 |
| `sdk/` | Cloud Imperium Games, Star Citizen SDK | `sdk/LICENSE`, `sdk/NOTICE`, `sdk/THIRD_PARTY_NOTICES.txt` |
| `src/fine.rs`, `src/speaker.rs` | Bluetooth report layout and pacing as documented by [dualsense-companion](https://github.com/vingt-2/dualsense-companion) (MIT, Copyright (c) 2026 vingt-2), after dualwave, [SAxense](https://github.com/egormanga/SAxense) and Nielk1's captures | MIT for dualsense-companion |
| `src/headset/steam.rs` | Uses Valve's OpenVR (`openvr_api.dll`, not included) | BSD-3-Clause, `package/openvr-LICENSE.txt` |
| Rust crates `opus-pure`, `unsafe-libopus` / `libloading` | crates.io | BSD-3-Clause / ISC |
| Vosk and its English model (downloaded by you, not included) | Alpha Cephei | Apache 2.0 |
| NVIDIA Parakeet TDT 0.6B v2 model (downloaded by you, not included) | NVIDIA, as prepared by sherpa-onnx | CC BY 4.0 |
| sherpa-onnx (downloaded by you, not included) | k2-fsa | Apache 2.0 |
| `voices/*.bin`: co-pilot lines | Made offline with the [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) text-to-speech model (the model is not included). Sarah, Emma, George and Michael are its stock voices, not recordings of real people. | Kokoro-82M is Apache 2.0 |
| Supertonic 3 voice (downloaded by you, not included) | [Supertone](https://huggingface.co/Supertone/supertonic-3), as prepared by sherpa-onnx | OpenRAIL-M, with use restrictions |
| `fonts/` | B612, Bebas Neue, Inter | SIL Open Font License, files in `fonts/` |
| `tests/data/*.log` | PetitCastor/inventory-tracker, names and ids replaced | MIT, `tests/data/LICENSE-inventory-tracker.txt` |
| `src/crafts.tsv` | Ship signatures and speeds, read from the game files by [StarCitizenWiki's scunpacked-data](https://github.com/StarCitizenWiki/scunpacked-data) | Game data belongs to Cloud Imperium Games; that repository states no licence |
| `src/tables.rs`, `src/arms.rs` | Game data as published by community tools (scunpacked) | Game data belongs to Cloud Imperium Games |

`tests/dbox/test.key` is a throwaway key made only for the tests.

Star Citizen and related names are trademarks of Cloud Imperium Games. D-BOX is a trademark of D-BOX Technologies.
DualSense is a trademark of Sony Interactive Entertainment. None of them endorses this project.

Game screenshots and game art in `docs/` belong to Cloud Imperium Games and are not covered by the project's licence.

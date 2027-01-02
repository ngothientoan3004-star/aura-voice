# Aura Voice

![Go 4 speaks, Go 5 echoes](docs/linked.jpg)

**[Hướng dẫn tiếng Việt](README.vi.md)**

A Windows app that controls JBL portable speakers over Bluetooth: Auracast linking, volume, equalizer and battery, without
a phone. Written in Rust (WinRT Bluetooth, Tauri v2). Interface in English and Vietnamese.

Made for a **JBL Go 4 + JBL Go 5** pair, the only speakers it was tested on. Unofficial: not affiliated with JBL or Harman.

## Install

1. Pair both speakers in Windows: **Settings > Bluetooth & devices > Add device**.
2. Download the zip from [Releases](../../releases/latest) and unzip it.
3. Right-click `install.ps1` and choose **Run with PowerShell**.

It installs to `%LOCALAPPDATA%\Aura Voice` without administrator rights, adds Start menu and desktop shortcuts and starts the
app. The app is not signed, so Windows may warn you the first time.

To remove it, turn off **Start with Windows** in Settings, quit the app from the tray, then delete the shortcuts,
`%LOCALAPPDATA%\Aura Voice` and `%APPDATA%\Aura Voice` (settings and log).

## Use

### Link the speakers

Switch both speakers on. When Windows has connected them, Aura Voice links them by itself, usually within seconds.

![The main window with numbers](docs/guide-linked.jpg)

1. **Red** is the speaker that plays the PC's sound and transmits it.
2. **Blue** is a speaker that echoes it over Auracast. The ring around each speaker is its battery.
3. **Volume and mute.** While linked, this one sets the level for the group; a receiving speaker also has its own buttons.
4. **Media keys** for whatever is playing on the PC.
5. **Modes** you saved, and the button that saves a new one.
6. **Unlink speakers** turns Auracast off on all of them.

### Choose which one transmits

![Two speakers apart, with numbers](docs/guide-apart.jpg)

1. **Drag one speaker onto the other.** The one you drag transmits.
2. Or press **Link speakers**: the main speaker chosen in Settings transmits.

### Modes: what are you listening to?

A mode keeps the volume, the equalizer and the transmitting speaker. One click brings them back.

![The modes window, with numbers](docs/guide-modes.jpg)

1. Set the speakers the way you like, press **+ Mode** at the bottom and type a name: Music, Film, Podcast...
2. **Save mode.** Saving under the same name replaces the old one.
3. **Delete** what you no longer use.

### Equalizer and speaker options

Click a speaker to open its panel.

![The panel of a speaker, with numbers](docs/guide-panel.jpg)

1. **Presets** apply at once.
2. **Your own sound:** pull the string at any point, then press **Apply to speaker**.
3. **Transmit from here** makes this speaker the transmitting one.
4. **Turn off Auracast** takes only this speaker out of the group.
5. **Disconnect audio** frees the speaker for a phone. The app leaves it alone until you connect it again.
6. **Find this speaker** beeps on it. Linked speakers beep together.

**A linked Go 4 ignores equalizer changes.** Pick a preset, then press the Auracast button on the speaker once: the app sets the
preset and links the speakers again.

### Settings

![Settings, with numbers](docs/guide-settings.jpg)

1. **Language:** English or Vietnamese.
2. **Main speaker:** the one that transmits when the app links by itself.
3. **Automatic linking and reconnection.**
4. **Close to tray:** the app keeps linking and watching batteries with the window closed.
5. **Low battery notification**, off or on, with its level further down.

## When something does not work

| What you see | What to do |
|---|---|
| "... is not accepting control right now" | Press the Auracast button on that speaker once, or switch it off and on |
| A speaker is on but not listed | Check that Windows shows it as connected, then press **Refresh** |
| Two speakers have the same name | Windows and the app tell sound outputs apart by name. Rename one speaker in Windows' Bluetooth settings |
| The app says Bluetooth is off | Turn it on in Windows; the app notices within seconds |
| `install.ps1` reports missing WebView2 | Install the WebView2 Runtime from the address it shows; usually only an old Windows 10 lacks it |
| The speakers stop after a long pause | The app keeps the group on the air for 10 minutes after the last sound. After that the Go 4 rests, and starts again with the next sound |
| One speaker of a group falls silent | The app notices it within about 15 s and starts the stuck speaker again. The music can drop out for a few seconds |
| Linking takes long after a crash | A speaker can refuse control for about 20 s after a cut connection. The app keeps trying |

**Log** at the top of the window shows every step; the file is `%APPDATA%\Aura Voice\aura-voice.log`.

## Speakers

The 37 products in the JBL Portable app's list are recognised by name and colour. "Recognised" is not "tested":

| | Models |
|---|---|
| Tested | Go 4, Go 5 |
| Auracast, not tested | Xtreme 4, Xtreme 5, Flip 7, Charge 6, Clip 5, Go 4 Duo, Grip, Boombox 4, Tuner 3, Flip Essential 3 SE, Charge Essential 3 SE |
| PartyBoost, not tested | Flip 5, Flip 6, Charge 5, Pulse 4, Pulse 5, Boombox 2, Boombox 3, Xtreme 3 |
| Name and battery only | Flip 3, Flip 4, Charge 3, Charge 4, Pulse 3, Xtreme, Xtreme 2, Boombox, Charge 5 Wi-Fi, Boombox 3 Wi-Fi |

The equalizer works on the Go 4 and Go 5. The Grip, Flip Essential 3 SE and Charge Essential 3 SE use the Go 5 format, not tested.
Other models have none, because their format was never tried on a real speaker.

All 37 models, and every pair of them, are run through the tests with made-up adverts and connections. That shows that the app offers
the right things for each and does not fail; it does not show how the real speaker answers. If yours works, or does not, please open an
[issue](../../issues) or write to [ngothientoan3004@gmail.com](mailto:ngothientoan3004@gmail.com), with its name and the text of the **Log**. Speakers of other brands only show their battery level.

## Build

Needs Rust (stable, MSVC) and Visual Studio Build Tools with the C++ workload.

```
cargo test --workspace
cargo build --release
.\install.ps1
```

| Folder | Content |
|---|---|
| `crates/aura-link` | Bluetooth: finding speakers, the two control protocols, the model list |
| `crates/aura-voice` | The app: automatic linking, volume, tray. `ui/` is the window, `ui/i18n.js` the translation |

## Licence

[MIT](LICENSE). Third-party texts are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

## Contact and support

Ideas and bugs: please write to [ngothientoan3004@gmail.com](mailto:ngothientoan3004@gmail.com), with the name of your speaker and the text of the **Log**.

Aura Voice is free. If it is useful to you, you can support its author by scanning this VietQR code with a Vietnamese banking app:

<img src="docs/support-qr.png" alt="VietQR code, Techcombank" width="280">

## Sources

| Project | Licence | What Aura Voice took from it |
|---|---|---|
| [Auralis](https://github.com/ArthurA32/auralis) by ArthurA32 | none | The idea, and knowledge of the older `AA` protocol. Early private versions were built on its code; it was rewritten for 1.3.0 |
| [JBLControl](https://github.com/ffrafat/JBLControl) | MIT | Go 5 equalizer, Go 4 preset blocks, the approach to volume in Windows |
| [OpenJBL](https://github.com/NiceDayZc/openjbl) | MIT | Model and colour list, Protocol 4 framing |
| [Unbounded](https://github.com/googlefonts/unbounded), [Be Vietnam Pro](https://github.com/bettergui/BeVietnamPro) | OFL 1.1 | Typefaces |

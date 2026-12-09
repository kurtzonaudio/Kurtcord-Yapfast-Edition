# Kurtcord Yapfast Edition 1.0

Kurtcord's plugins and voice tools, rebuilt in Rust inside
[Yapfast](https://github.com/yapfast/yapfast), the native Discord client.

This is not a Discord mod and it is not an Electron app. It is Yapfast's own
native program, with Kurtcord's features implemented in it: the stereo voice
engine, the guards, the call panel, the fake voice state, the notifier, the
VU meters and more. It shares Yapfast's data folder, so your account, servers,
themes and settings carry over.

## Download

Get the newest build from the [Releases page](../../releases/latest).

- `Kurtcord-Yapfast-Edition-1.0.exe`: the program on its own.
- `Kurtcord-Yapfast-Edition-1.0-windows-x64.zip`: the same exe with the
  README, licence and dependency notices.

Windows 10 or 11, 64-bit.

1. Close any Yapfast that is open. Only one copy runs at a time.
2. Start the exe.
3. Settings -> Plugins -> HaloCord section.

Yapfast links a Discord account by QR code: Settings on your phone, Scan QR
Code. Discord does not allow third-party clients on personal accounts, so
linking puts the account at some risk of suspension. That is true of every
Yapfast build, not only this one.

## What is in it

### The stereo voice engine
The microphone goes to Discord in stereo, flat: no echo cancellation, noise
suppression, gain control or leveling, and up to 510 kbit/s, the most Discord
carries. This is the job Kurtcord's web stereo engine does through WebAudio;
here it is Yapfast's own Opus path. Turn the Stereo loader off and calls go
back to Yapfast's own 128 kbit/s processed sound.

### The guards, ported from Kurtcord
- **Stereo guard**: mutes, just for you, anyone sending stereo, wide or
  hard-panned sound, and brings them back once they are centred.
- **Mic spam guard**: mutes anyone who stays extremely loud, with optional
  volume balancing. Both guards show **LIVE LEVELS** in their settings, with
  a Mute/Unmute button for each person.
- **Voice state fix**: sends your mute and deafen again when Discord shows
  them wrong.
- **Rejoin calls**, **Anti-move** and **Auto camera off**.

### Voice features
- **Voice VU meters**: a stereo bar beside every name in a call and in each
  person's tile, green to orange to red. Your own tile reads your microphone.
  On by default.
- **Mute notifier**: a notice when a moderator server-mutes you, server-deafens
  you, moves you, or disconnects you, naming the channel.
- **Call panel** with round faces, watchers and who is watching.
- **Fake mute, fake deafen, fake camera, fake stream**.
- **Click to unmute**, **Volume booster**, **Force mono**, **Solo audio**,
  **Follow majority**, **Follow user**, **Random voice**, **Stream Deck keys**.

### Chat and everywhere else
About 120 more plugins carried over from HaloCord's ports of the Equicord set:
Staff tag and more user tags, custom user colours, clickable roles, custom RPC,
animated status, fake DMs, message logger, message latency, character counter,
better formatting, better forwards, embedded URLs, auto zipper, GIF transfer,
expression cloner, profile copy, better sessions, lyrics status, and the rest.
They are all on the Plugins page, with a search and area chips.

## What could not be ported

TestCord and Equicord plugins are JavaScript patches over Discord's web client
(webpack modules, React components, the DOM). Yapfast is native Rust with no
JavaScript runtime and no web UI, so those plugins cannot be loaded in it. Only
what a plugin does can be rewritten in Rust; that is what the plugins above
are. The same goes for Kurtcord's custom Kurtopus codec and its 96/192 kHz
microphone engine rate: Discord calls are 48 kHz Opus, and 510 kbit/s stereo
is the ceiling Discord carries.

Also not here: the Mute notifier's cooperative local-mute DM relay, audit-log
actor names, and FakeVoice's Watch Together activity, which needs embedded
activities Yapfast does not have.

## Building

Prerequisites and commands are in
[README.yapfast.md](README.yapfast.md) and
[docs/building.md](docs/building.md). In short, on Windows with Visual Studio
C++ Build Tools, LLVM and NASM:

```powershell
$env:Path = "C:\Program Files\LLVM\bin;$env:Path"
$env:LIBCLANG_PATH = "C:\Program Files\LLVM\bin"
$env:YAPFAST_EDITION = "Kurtcord Yapfast Edition 1.0"
cargo build --locked --profile fast
```

The exe is in `target\fast\yapfast.exe`.

## Licensing

Yapfast is GPL-3.0-or-later, and so is this repository and every build of the
combined program. Kurtcord's own new files are also available under MIT, at
your option; see [LICENSING.md](LICENSING.md), [LICENSE](LICENSE) and
[LICENSE-MIT](LICENSE-MIT).

## Credits

- [Yapfast](https://github.com/yapfast/yapfast), GPL-3.0-or-later.
- HaloCord's Yapfast fork, which carried most of these plugins over first.
- Kurtcord, whose plugins and voice tools this edition ports.
- Equicord and Vencord, where many of the original plugin ideas come from.

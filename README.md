# Mimi

[日本語](README.ja.md) · [Windows releases](https://github.com/Kikiyomi-Sakuraba/Mimi/releases) · [Browser setup (日本語)](BROWSER.txt) · [Companion privacy](docs/privacy/index.html)

Mimi is a Windows player for ASMR and spoken audio. Play a voice track alongside rain or a fireplace. Each of the three panes has its own queue, volume, pan, stereo swap, mono switch and EQ. Save the combination as a set.

![Mimi playing two demo tracks](Mimi-preview.png)

## Start listening

Extract the Windows x64 release and run Mimi.exe. Drop audio or video files into a pane. Mimi plays the audio and leaves your folders alone. Keep the Data folder when updating.

For YouTube, Niconico and Bilibili, pair the optional Mimi Companion extension in Settings → Playback and Output. Enter the code in the extension on the same computer. Playback runs in the browser and remains subject to site access and autoplay settings. Local playback works without the extension.

## Build from source

Use Node.js 24 and Python 3.11+ (available as python). Run npm ci, npm run build and npm test. Run npm run win to package Windows x64. See [build notes](BUILD.md) for Electron and integration tests.

## License and source

Mimi and the accompanying extension source are licensed under the Mozilla Public License 2.0. See LICENSE (Mimi-LICENSE.txt in Windows packages). Third-party components retain their own licenses.

Source for Mimi 0.6.2 and bundled Companion 0.6.1
https://github.com/Kikiyomi-Sakuraba/Mimi/tree/v0.6.2

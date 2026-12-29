# Mimi Classic

This branch preserves the original Electron edition. It receives fixes for critical problems only. New development continues in Rust on [main](https://github.com/Kikiyomi-Sakuraba/Mimi). [Get the current Mimi](https://kikiyomi-sakuraba.github.io/Mimi/en/) · [Download Mimi Classic 1.0.0](https://github.com/Kikiyomi-Sakuraba/Mimi/releases/tag/v1.0.0)

The original guide follows. Inside the Classic app, the product name still appears as Mimi.

[日本語](README.ja.md) · [Quick start & FAQ](https://kikiyomi-sakuraba.github.io/Mimi/en/) · [Windows releases](https://github.com/Kikiyomi-Sakuraba/Mimi/releases/tag/v1.0.0) · [Browser setup (日本語)](BROWSER.txt) · [Companion privacy](docs/privacy/index.html)

Mimi is a Windows player for ASMR and spoken audio. Play a voice track alongside rain or a fireplace. Each of the three panes has its own queue, volume, pan, stereo swap, mono switch and EQ. Save the combination as a set.

![Mimi playing two demo tracks](docs/player-en.png)

## Start listening

Extract **Mimi-1.0.0-Windows-x64.zip** to a writable folder and run **Mimi.exe**. Keep the files together. The Windows executable is unsigned. Drop audio or video files into a pane. Mimi plays the audio and leaves your folders alone. Keep the Data folder when updating.

Click the moon for a sleep timer or the clock for a one-time alarm. Double-click a preset to edit it with a slider or keyboard. The alarm can use a clock time or a countdown. Its volume rises over 60 seconds by default. Adjust the fade or turn it off in the alarm dialog. Leave Mimi running. If the computer is asleep at the scheduled time, the alarm sounds on wake.

Use Settings → Data to check missing files and preview folder changes. Mimi backs up the affected data before applying a batch repair.

Right-click selected tracks to move, copy or remove them. Click **?** or press **F1** for shortcuts, mouse controls, support and licenses. Use **Ctrl+O** to add files to the last pane you used, **Ctrl+,** for Settings and **Ctrl+M** to toggle the mini player.

For YouTube, Niconico and Bilibili, pair the optional Mimi Companion extension in Settings → Browser. Enter the code in the extension on the same computer. Playback runs in the browser and remains subject to site access and autoplay settings. Local playback works without the extension.

[Install for Firefox](https://addons.mozilla.org/firefox/addon/mimi-companion/) · [Check Chrome Web Store availability](https://chromewebstore.google.com/detail/mimi-companion/mmhfmoblkiahndlcaedelicofjcpdlbn). If the Chrome listing is unavailable, see [BROWSER.txt](BROWSER.txt) for manual setup with the separate **Mimi-Companion-0.6.1-Chrome.zip** download.

## Data and updates

Mimi defaults to `%APPDATA%\Mimi\Data`. To use the folder beside the executable, quit Mimi and create an empty `portable.ini` next to `Mimi.exe`. Check **Settings → Data** to see the active location. Copy your backed-up Data folder manually to bring existing settings along. Media files are referenced by path. Browser pairing and caches stay on the computer.

Check for updates from **Settings → ⓘ Mimi**. Quit the app and back up Data before updating. To upgrade from 0.9.7, extract the update ZIP over your existing installation. For a clean installation, extract the full ZIP in a new folder. Keep any unpacked Chrome extension in place until you have switched to another installation.

## Build from source

Use Node.js 24 and Python 3.11+ (available as python). Run npm ci, npm run build and npm test. Run npm run win to package Windows x64. See [build notes](BUILD.md) for Electron and integration tests.

## License and source

Mimi and the accompanying extension source are licensed under the Mozilla Public License 2.0. See LICENSE (Mimi-LICENSE.txt in Windows packages). Third-party components retain their own licenses.

The **Mimi-1.0.0-source.zip** release includes the sources for Mimi and Companion 0.6.1.

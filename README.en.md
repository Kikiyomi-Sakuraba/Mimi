# Mimi

**[Download Mimi 1.1.0 for Windows x64 (portable ZIP)](https://github.com/Kikiyomi-Sakuraba/Mimi/releases/download/mimi-v1.1.0/Mimi-1.1.0-Portable-Windows-x64.zip)** · [Try the demo](https://kikiyomi-sakuraba.github.io/Mimi/en/) · [日本語](README.md) · [Release notes](docs/CHANGELOG.md) · [Privacy](docs/PRIVACY.md)

Mimi is an ASMR player for Windows. Listen to a reading over rain and a crackling fire, then rewind the voice while the background sounds keep playing. Each of the three panes has its own queue, volume, stereo balance and equalizer. Save your mix as a set to play again later.

![Mimi with three independent playback panes](docs/player-en.png)

## Wake up to a favorite track

Let the sleep timer fade out the rain and your bedtime story. Choose a separate audio file for the morning alarm.

Set the dial to 7 AM, or choose “After a delay” for a 30-minute nap. Double-click a hand to set the alarm.

Give the alarm its own volume and let it fade in over a minute. Need a little longer? Snooze for five minutes.

![Mimi’s 24-hour alarm dial with a sun at noon and a moon at midnight](docs/alarm-en.png)

> Keep Mimi open and your PC awake. Mimi can prevent automatic sleep while the alarm is set, but it can’t wake a sleeping PC.

## Start listening

1. Extract the entire ZIP to a new writable folder and run `Mimi.exe`. Keep the `demo` folder beside it for the sample tracks and alarm. The executable is unsigned and requires no installer.
2. Mimi opens with two paused demo queues. Turn down the master volume and press Play at the top left to hear both. Switch to three panes to add a fire.
3. Drop files or folders on a pane, or click **Add audio, video or URLs** below its queue. The first addition replaces that pane’s demos. Later additions go to the end. Double-click a track or select it and press **Enter** to play.
4. Press **Ctrl+M** for the always-on-top [mini player](docs/mini.png). Drag a title or number to move it. Click a volume value to open its slider. Press **Esc** to close the slider and again to return to the full player. Closing the window quits Mimi.

Press **Ctrl+,** for settings or **F1** for the in-app guide. Under **Settings → General → Language**, choose Japanese, English, Simplified Chinese, Traditional Chinese or Korean. By default, Mimi follows the Windows display language and falls back to English.

Use **Settings → Appearance** to change the theme, [pane colors](docs/colors.png), cover art, tooltips and mini player width. Under **Background**, choose a [wallpaper](docs/wall.png) and adjust its position, opacity and blur.

## Queues and playback

The file picker accepts multiple files, folders or both. Double-click a folder to browse it. To add a folder, select it and use the folder button, or open the [menu beside Add](docs/add.png). Mimi scans up to eight subfolder levels in name order, skipping unreadable folders, symbolic links and junctions.

| Action | Controls |
| --- | --- |
| Play or pause | **1**, **2** or **3** for a single pane. **Space** pauses all playing panes or resumes them. Clear a row selection with **Esc** first. |
| Select and organize | **Ctrl+click** toggles a row. **Shift+click** or dragging row numbers selects a range. Drag titles to move tracks within or between panes. Hold **Ctrl** when dropping to copy. |
| Remove or undo | **Delete** removes selected rows and keeps the files. **Ctrl+Z** undoes up to 20 supported queue edits. Right-click or press **Shift+F10** for the [menu](docs/menu.png). |
| Seek | Click or drag the waveform. Arrow keys skip 5 seconds, circular arrows skip 10. Click the time to switch between elapsed and remaining time. Hold **Shift** to switch all panes. |
| Play a section | **Shift+click** the waveform to set the start and **Alt+click** to set the end. The [pencil](docs/track-gain-en.png) edits the name, range and fades. An end value of `-10` skips the last 10 seconds. Each fade can last up to 300 seconds. |
| Listen to one channel | For local files, click **L** on the waveform or pan control to mute the original left channel. Click **R** to mute the right instead. Click the muted side again to restore stereo. Turn on Mono to hear the remaining channel in both ears. |
| Adjust one track | Edit a queue item and set track gain from 0 to 150%. Each row is independent. Set 100% to reset. Higher values boost the signal. The final browser volume is capped at 100%. |
| Adjust sound | Scroll over volume for single steps or hold **Shift** for steps of five. Double-click pan to center it or an [EQ band](docs/eq.png) to reset it to 0 dB. Save custom 10-band EQ presets for all panes. |

Mimi plays local WAV, FLAC, MP3, Ogg Vorbis and AAC in M4A, plus supported audio tracks in video files. Opus and DRM-protected files are unsupported. If the output device changes or disconnects, check **Settings → General** and resume playback.

Under **Settings → Files**, you can add Mimi to Windows **Open with** while keeping your current default. By default, files opened from Explorer go to the end of pane 1 and the first new track starts playing. You can change the destination and choose to append, insert next or replace the queue. Dropping files targets the pane under the pointer when you release them and leaves playback unchanged.

## Save a mix and set a timer

- The [folder icon](docs/playlist-hint.png) opens playlists. The save icon saves one queue. **Sets** saves the visible panes together, including positions, volumes, repeat modes and EQ. Restoring a set keeps the master volume and output device. Drag saved items into folders to organize them.
- The [moon](docs/sleep-en.png) sets a sleep timer for 1–720 minutes. The [clock](docs/alarm-en.png) sets a one-time alarm for a time of day or [a delay](docs/delay-en.png). Click a hand or its label to select an alarm preset. Use the time buttons for the sleep timer. **Double-click to start the timer or set the alarm immediately.** Click the digits or press **F2** to edit, then press Enter to save the preset.
- Drag a hand to adjust the alarm in five-minute steps. Hold **Shift** for one-minute steps by default. In 24-hour mode you can place midnight at the top or bottom. In 12-hour mode a full turn switches between AM and PM.
- On Windows, turn on **Prevent automatic sleep** before setting an alarm to keep the PC awake through that alarm and its snoozes. The display can turn off. Stopping or cancelling the alarm or closing Mimi releases the request. Manual sleep, lid actions and low-battery policies can still put the PC to sleep.
- Alarm volume is independent of master volume. It starts at 20%. Set it to 0% for a visual alert or up to 150% with confirmation the first time you exceed 100%. Sleep and alarm fades can last up to 10 minutes. The elapsed time includes the time before you fell asleep and any five-minute snoozes.

**Keep Mimi running.** Quitting cancels the alarm. Mimi cannot wake a sleeping PC. If the scheduled time passes during sleep, Mimi tries to sound the alarm when the PC wakes.

## Play browser videos

Local playback works offline. To play YouTube, Niconico or Bilibili videos, use Mimi Companion for [Firefox](https://addons.mozilla.org/firefox/addon/mimi-companion/) or [Chrome](https://chromewebstore.google.com/detail/mimi-companion/mmhfmoblkiahndlcaedelicofjcpdlbn). The existing Classic extension works unchanged.

1. If paired with Classic, unpair it and quit Classic. Under **Settings → Browser**, generate and copy a pairing code. Open the extension, paste the code and connect within three minutes. Keep the code private.
2. Drop a video link on a pane or press **Ctrl+V**. For a playlist, load the desired entries in your browser, select them and copy. Use **Add video URLs or lists** beside the queue’s Add button, paste, [review the tracks](docs/batch.png) and press **Enter**. This also works with links copied from a private list you can view. A playlist URL alone cannot be expanded. You can also open a YouTube CSV or saved HTML containing video links.
3. Double-click a video to open it in your browser. Sign in or press Play on the page if needed. The browser handles audio output. Mimi’s EQ applies only to local files.

If the next video won’t start, check the site’s autoplay permission. In **Firefox**, press **Ctrl+I** on the video page, open **Permissions → Autoplay**, clear **Use Default** if necessary, select **Allow Audio and Video** and reload. In **Chrome**, check that the site is unmuted and sound is allowed. You may still need to press Play. See the [browser guide in Japanese](docs/BROWSER.md) for manual setup and troubleshooting.

## Update, migrate or remove Mimi

- Select the version number in Settings to open licenses and check GitHub for updates. Startup checks are optional and run at most once every 24 hours. Download and extract updates manually.
- Quit Mimi, back up `NativeData` and copy it beside the new executable to keep your settings, queues and library. This also works for Mimi Native 0.x. Audio and backgrounds stay at their original paths. Use **Settings → Data** to repair moved file paths.
- The original Electron edition is now [Mimi Classic](https://github.com/Kikiyomi-Sakuraba/Mimi/releases/tag/v1.0.0). Keep it in a separate folder. To import Classic playlists and sets, open **Settings → Data** and choose `playlists.v1.json` from `%APPDATA%\Mimi\Data` or Classic’s portable `Data` folder. This leaves Classic intact and skips existing entries with matching names and folders. Settings, individual EQ memories and pairing data stay separate.
- Before moving or deleting Mimi, unregister it under **Settings → Files** if you added it to **Open with**. Change the Windows default app first if necessary. To remove the pairing saved under your Windows user account, unpair under **Settings → Browser** and in the extension if disconnected. Quit Mimi, back up anything you want to keep and delete the extracted folder.

## Build and license

Mimi 1.1.0 is a Rust rewrite. Active development continues here. The [Classic branch](https://github.com/Kikiyomi-Sakuraba/Mimi/tree/classic) is maintained for critical fixes only.

For Windows, use Rust 1.91.1, Python 3, MSVC and the Windows SDK. Run these commands in PowerShell.

```powershell
cargo test --locked --release
cargo build --locked --release
python tools/demo.py
Copy-Item -Recurse -Force demo target/release/
./target/release/mimi.exe
```

See the [build and packaging instructions](README.md#ソースからビルド), [porting notes](docs/parity.md), [memory measurements](BENCHMARK.md) and [Companion compatibility tests](tools/companion/README.md) in Japanese.

Mimi is licensed under [MPL 2.0](LICENSE). It reuses demo generation code, artwork, icons and audio settings from Mimi Classic. The Windows ZIP includes the matching source code and [third-party notices](THIRD-PARTY.txt).

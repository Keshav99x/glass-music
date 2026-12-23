<p align="center"><img src="docs/icon.png" width="128" alt="Glass Music icon"></p>

# Glass Music

A music player for Windows with its own frosted glass look, written from scratch in Rust. The music comes from YouTube's official player, which stays visible in the window.

![Home page](docs/home.png)

![Now playing](docs/now-playing.png)

These pictures come from the `preview` build described below, with made-up songs over a sample background.

This is a personal project. It isn't made or endorsed by YouTube or Google.

## What it does

- **Home:** songs picked for you, what you played recently, your liked music, mixes from your songs, and the top songs in India.
- **Recommendations that learn:** they follow what you play, skip, like and dislike. The learning happens on your computer.
- **Queue:** a song you start is followed by songs like it. Songs you queue yourself always come before the recommended ones.
- **Right-click menu:** start radio, play next, add to queue, add to a playlist, like, don't suggest this, more from this artist, copy link.
- **Your library:** your YouTube Music playlists and liked songs, once you connect your Google account. You can add songs to your playlists and remove them.
- **Search:** finds songs the app already knows as you type. Press Enter to search all of YouTube, which needs a connected library.
- **History:** everything you play in the app, by day. It can also import your YouTube history from Google Takeout.
- **Visualiser:** optional soft lights that move with the sound.

It plays music without an account. Connecting one adds your library and YouTube search.

## Install

1. Download `glass-music.exe` from the [latest release](../../releases/latest).
2. Move it to a folder where it can stay, for example `C:\Users\<you>\Apps`.
3. Open it. Windows may say *Windows protected your PC*, because the program isn't signed. Choose **More info**, then **Run anyway**.

There is no installer. You need Windows 11 with the WebView2 Runtime, which Windows 11 already has.

## Open it from Windows search

Windows search finds programs that have a shortcut in the Start menu folder. You only need to add one once:

1. Press **Win + R**, type `shell:programs` and press Enter. The Start menu folder opens.
2. Right-click an empty spot in that folder and choose **New > Shortcut**.
3. Choose **Browse**, pick `glass-music.exe`, then choose **Next**.
4. Name it `Glass Music` and choose **Finish**.

Now press the Windows key, type `Glass Music` and press Enter. It can take a minute to show up the first time. To keep it closer, right-click it in the search results and choose **Pin to taskbar** or **Pin to Start**.

Or let PowerShell make the shortcut. Change the first line to where your file is:

```powershell
$app = "$HOME\Apps\glass-music.exe"
$link = (New-Object -ComObject WScript.Shell).CreateShortcut([Environment]::GetFolderPath('Programs') + '\Glass Music.lnk')
$link.TargetPath = $app
$link.WorkingDirectory = Split-Path $app
$link.Save()
```

If you move the program later, delete the shortcut and make it again. For a new version, replace `glass-music.exe` with the new file under the same name, and the shortcut keeps working.

## Connect your YouTube Music library

Google asks every app to identify itself, and this project doesn't share its own key. You make one for yourself, for free:

1. Open the [Google Cloud console](https://console.cloud.google.com/) and create a project.
2. Under **APIs & Services > Library**, turn on **YouTube Data API v3**.
3. Under **Google Auth Platform**, set up the app as **External**. Then, under **Audience**, add your own Google account as a test user.
4. Under **Clients**, create a client of type **Desktop app** and download its JSON file. Leave it in your Downloads folder with the name it has, which starts with `client_secret`.
5. In Glass Music, choose **Connect** at the bottom of the left panel and sign in in your browser.

Good to know:

- Keep the JSON file to yourself.
- While your Google project is in testing, Google ends the sign-in after 7 days. **Connect** then appears again.
- Google allows about 100 YouTube searches a day.
- Hearts in the app stay in the app. They don't change your likes on YouTube.
- Right-click **Liked music** or a playlist in the left panel to refresh or disconnect the library.

## Keyboard

| Key | What it does |
| --- | --- |
| Space | Play or pause |
| Left / Right | Back or forward 5 seconds |
| Ctrl + Left / Right | Previous or next song |
| Ctrl + F | Search |
| Esc | Close the menu, or go back |

## Limits

These follow from YouTube's rules for its player:

- The video stays visible while a song plays, and minimising the window pauses it.
- Ads are not blocked.
- There are no downloads.
- Songs played here may not show up in YouTube Music's own history. They didn't when it was tried.

## Your data

The app keeps its history, recommendations and settings in `%LOCALAPPDATA%\GlassMusic`. The Google sign-in there is encrypted by Windows for your user account. Delete that folder to remove everything.

## Status

Early version. The tests and checks of the drawing run under Wine, and earlier versions were tried on a Windows 11 PC. The newest parts, which are the queue, search and changing playlists, still need proper use on real Windows.

## Build

On Windows, with [Rust](https://rustup.rs/) and the Visual Studio C++ build tools:

```
cargo build --release
```

On Linux, with `mingw-w64` and the `x86_64-pc-windows-gnu` Rust target:

```
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc cargo build --release --target x86_64-pc-windows-gnu
```

- `cargo test` runs the tests.
- `--features preview` builds a version with sample songs and without the player, for looking at the drawing.
- Starting the program with `--notes` writes measurements and notes to `glass-music-notes.txt` beside it. Without it, nothing is recorded.

The code uses Direct2D for the drawing and WebView2 for the video only. `res/WebView2Loader.dll` comes from Microsoft's WebView2 SDK, under the licence in `res/WebView2-LICENSE.txt`.

See [CHANGELOG.md](CHANGELOG.md) for what changed in each version.

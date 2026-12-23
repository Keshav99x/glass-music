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
- **Playlists:** make as many as you like. They live on your computer, not on YouTube.
- **Search:** finds songs the app already knows as you type. Press Enter to look on YouTube, and click a song there to bring it into the app. You can also paste a YouTube link.
- **History:** everything you play in the app, by day. It can also import your YouTube history from Google Takeout.
- **Visualiser:** optional soft lights that move with the sound.

**No account needed.** There is nothing to sign in to and nothing to set up.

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

## Playlists

- **Make one:** press **+** next to *Playlists* in the left panel, type a name and press Enter.
- **Add a song:** press **+** on the song, or right-click it and choose *Add to a playlist*. You can make a new playlist there too.
- **Rename or delete one:** right-click it in the left panel, or choose *More* on its page.
- **Bring one over from YouTube:** copy the link of a public or unlisted playlist, paste it into the search box and press Enter. It brings up to 200 songs, and changes made on YouTube later don't follow.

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

Your playlists, liked songs, history and recommendations stay in `%LOCALAPPDATA%\GlassMusic` on your computer. To back up your playlists, copy `library.json` from there. Delete the folder to remove everything.

The songs, titles and pictures come from YouTube, which sees what you play and search, as it does in a browser.

## Status

Early version. The tests and checks of the drawing run under Wine. Playing, the queue, the YouTube search and bringing over a playlist were tried on a Windows 11 PC. The newest parts still need more everyday use.

## Optional: a YouTube Music library

You don't need this. It is for people who want the app to read and change their own YouTube Music playlists, and who are willing to make a Google key for it.

<details>
<summary>Steps</summary>

1. Open the [Google Cloud console](https://console.cloud.google.com/), create a project, and turn on **YouTube Data API v3** under **APIs & Services > Library**.
2. Under **Google Auth Platform**, set up the app as **External** and add your own Google account as a test user under **Audience**.
3. Under **Clients**, create a client of type **Desktop app** and download its JSON file. Keep it to yourself.
4. Save that file as `google-client.json` in `%LOCALAPPDATA%\GlassMusic` and start the app again.
5. Choose **Connect** at the bottom of the left panel and sign in in your browser.

While the Google project is in testing, the sign-in ends after 7 days and **Connect** appears again. Right-click a YouTube playlist to copy it to your computer, so it stays.

</details>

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

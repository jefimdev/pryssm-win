# Pryssm Win

A glass bar, Start menu, widgets and live wallpaper for Windows, written in Rust.

It works in two ways, from the same code:

- **On top of WinRust**, as a mod.
- **On regular Windows**, as a standalone app. WinRust is not required.

![The Pryssm Win settings panel](docs/panel.png)

## Download

Get the latest version from [Releases](https://github.com/jefimdev/pryssm-win/releases/latest).

| | File | Install |
|---|---|---|
| **Regular Windows** | `pryssm-win-app.exe` | Open it and choose to install. No administrator rights needed. |
| **WinRust** | `pryssm-win-mod.exe` | Run `pryssm-win-mod.exe --instalar`. |

Windows may show an "unknown publisher" warning, because the program has no paid code-signing certificate.

The standalone app does not start while WinRust is running, since both would control the bar and the tray. Use the mod in that case.

### Windows 10: use version 0.18.4 or later

Version 0.18.4 shows the icons on Windows 10 with nothing extra to install. In 0.18.3 they show up as empty rectangles, because the font they use only comes with Windows 11. If you need to stay on 0.18.3, install the font:

1. Download [Segoe Fluent Icons](https://aka.ms/SegoeFluentIcons) from Microsoft. It is also listed on [Microsoft's design downloads page](https://learn.microsoft.com/en-us/windows/apps/design/downloads/#fonts).
2. Extract the file if it is zipped, open the font and click **Install**.
3. Restart your PC, so Pryssm Win finds the font.

## Features

### Bar

Open and pinned apps, tray, clock, music, CPU, memory, network and other modules. Drag an app on the bar to move, pin or unpin it, or arrange them all in the panel. Right-click an app to see its open windows, go to one or close it, plus the shortcuts that app offers, your own shortcuts, music buttons on Spotify and a quick WhatsApp message. Choose the order, size, position and look, with a separate bar for each monitor if you want. When a window is maximized, the bar can shrink to a thin glass capsule, which moves with the sound (a wave, small bars or a pulse) and grows for a moment to show a new song, the volume or a finished download.

![The bar in three styles](docs/bar.png)

### Start menu

Search apps, files, calculations and commands. Each result type can be turned off.

![The Start menu and its search](docs/menu.png)

### Widgets and widget center

Clocks, calendar, music, CPU/GPU/memory, notes, tasks, countdown, photos, lyrics and weather. The widget center opens them together, with volume and brightness controls.

![Desktop widgets](docs/widgets.png)

<p align="center"><img src="docs/hub.png" alt="The widget center" width="420"></p>

### Live wallpaper

Seven animated wallpapers that follow your theme or the album cover, plus a music stage that shows the current track, or your own text. The stage can play the Spotify music video behind it.

![The music stage](docs/palco.png)

### Themes

Ten built-in themes. You can also save your own, make one from the colors of an image, share it as a `.glasstotal` file, or switch by day and night.

![The themes page](docs/themes.png)

### Also included

- Animated borders and light around windows
- Window thumbnails, Alt + Tab and window layouts
- Screenshots, text recognition and screen recording to video or GIF
- Quick settings on a right-click on the bar, with the buttons you choose
- App groups, and the mouse wheel over an app to change only its sound
- Focus timer on the folded bar, which holds notifications until it ends
- Clipboard history, notifications and on-screen volume, brightness and music alerts
- Per-app profiles and per-app volume
- Windows Terminal styling

Everything is optional and configured in the panel, in English or Portuguese.

*Panel images are screenshots of the program. The others are drawn by its own rendering engine, with sample content.*

## Updates

Pryssm Win can install updates by itself, only tell you about them, or not look for them. It accepts only versions signed with the author's key, keeps your settings, and returns to the previous version if the new one fails to start.

## Privacy

- The update check does not send information about you or your PC.
- Weather sends only the city you choose to Open-Meteo.
- Lyrics, when turned on, send the song and artist names to LRCLIB.
- Clipboard history is off by default. Only pinned items are saved to disk, encrypted, unless you choose to keep the rest after a restart too, also encrypted.
- Problem reports and themes are sent only when you click Send. You can read and edit the whole report first.

## Compatibility

Tested on Windows 11. The standalone app was also tested on Windows 10 22H2, in virtual machines. The mod has not been tested on Windows 10 yet. The mod is developed against WinRust 0.9.

## Uninstall

- **Regular Windows:** remove Pryssm Win from the Windows list of installed apps.
- **WinRust:** run `pryssm-win-mod.exe --desinstalar`.

## Build

Requires Rust on Windows.

```
cargo build --release
cargo build --release --features solo --bin glass-total-app
```

The first command builds the WinRust mod, and the second builds the standalone app. Code notes, in Portuguese: [docs/DETALHES.md](docs/DETALHES.md).

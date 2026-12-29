<div align="center">

<img src="packaging/icons/256x256.png" alt="Duskytunes icon" width="112">

# Duskytunes

A music player for Dusky and Arch Linux.<br>
YouTube Music, Spotify, SoundCloud, TIDAL, internet radio and your own files in one window.

[![Release](https://img.shields.io/github/v/release/Ubaidullah-Web-Dev/Duskytunes?style=flat-square&label=release&color=8fa8d6)](https://github.com/Ubaidullah-Web-Dev/Duskytunes/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0--or--later-8fa8d6?style=flat-square)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Arch%20Linux%20x86__64-8fa8d6?style=flat-square)

[Install](#install) · [Features](#features) · [Keyboard](#keyboard) · [Update](#update) · [Changelog](CHANGELOG.md)

<br>

<img src="docs/assets/home.webp" alt="Home: the song that is playing, an engraved Greek head in front of a striped sun, recent songs and the queue" width="100%">

</div>

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/assets/lyrics.webp" alt="Now Playing with the album cover and synced lyrics"></td>
    <td width="50%"><img src="docs/assets/visualizer.webp" alt="Full-screen visualizer with a statue holding a lyre"></td>
  </tr>
  <tr>
    <td align="center">Lyrics, word by word</td>
    <td align="center">Full-screen visualizer</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/light.webp" alt="Home in the light theme"></td>
    <td width="50%"><img src="docs/assets/colonnade.webp" alt="Home with the Colonnade visualizer, a row of ruined columns"></td>
  </tr>
  <tr>
    <td align="center">Light theme</td>
    <td align="center">Colonnade, one of twelve visualizer styles</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/equalizer.webp" alt="The equalizer: a curve over the live spectrum, with presets below"></td>
    <td width="50%"><img src="docs/assets/search.webp" alt="Search results for an artist in the quick search window"></td>
  </tr>
  <tr>
    <td align="center">Equalizer</td>
    <td align="center">Quick search with Ctrl K</td>
  </tr>
</table>

<div align="center">

<img src="docs/assets/mini-player.webp" alt="The mini player three times: album cover, lyrics and queue" width="100%">

The mini player with the cover, the lyrics and the queue

</div>

The colours in these pictures come from the album covers. By default they follow your wallpaper through Matugen.

## Install

You need an Arch-based distribution on x86_64 and a Wayland session. Duskytunes is made for Dusky with Hyprland.

```bash
curl -sSL https://raw.githubusercontent.com/Ubaidullah-Web-Dev/Duskytunes/main/install.sh | bash
```

The installer adds the packages Duskytunes depends on, sets up the Matugen skin and starts the background service. It asks for your password when it installs system files.

To install the pacman package instead, download it from the [latest release](https://github.com/Ubaidullah-Web-Dev/Duskytunes/releases/latest) and run:

```bash
sudo pacman -U ./duskytunes-*-x86_64.pkg.tar.zst
```

Then open Duskytunes from your launcher, or run `duskytunes`.

## Features

**Sources.** Browse and play YouTube Music, Spotify, SoundCloud and TIDAL, search internet radio stations, and scan folders of local music. With a free Spotify account, your Spotify library plays from the matching songs on YouTube Music.

**Lyrics.** Each word lights up as it is sung. Click a line to jump there, scroll to read ahead, or turn a line into a card you can save and share. Japanese, Chinese and Korean lyrics can be shown with a Latin reading.

**Sound.** Shape the equalizer by dragging its curve over the live spectrum. There are thirteen presets, and you can import profiles from AutoEq, Equalizer APO, GraphicEQ and ArchiveTune. Crossfade, stereo width, headphone blend and a sleep timer are built in.

**Interfaces.** Twenty-five of them, and none is a recolour of another: cut stone, a watch, a race track, a departure board, a grand piano, liquid metal, a mountain your song climbs. Each has its own pages, menus, icons, lyrics, mini player and movement, by day and by night. Switch with `U`.

**Moving lyrics.** Press `T` and the words fill the screen, with a camera that follows them. Every interface films them in its own way.

**Videos.** If a song has a music video, a switch on the cover plays it right there, in step with the song.

**Appearance.** The whole interface takes its colours from your wallpaper, from one of 24 skins, or from the album cover. Lithic has eleven engraved statues and twelve visualizer styles.

**Downloads.** Save songs in their original format or as MP3, Opus or FLAC, with cover art and synced lyrics. They keep playing without internet, and a cut connection only pauses a download.

**Recap.** Your week, month or year in minutes, top songs, top artists and hours, with cards to share. It is counted on your computer and never leaves it.

**Desktop.** Media keys, a tray icon, Discord status, Last.fm scrobbling and Listen Together. Music keeps playing when you close the window.

**Memory.** The program that plays the music is separate from the window, and no browser engine stays running. One starts only for a sign-in, or when YouTube will not play a song without it, then closes within seconds.

## Keyboard

| Key | Action |
| --- | --- |
| `Space` | Play or pause |
| `N` `P` | Next, previous song |
| `Left` `Right` | Back or forward 5 seconds |
| `Up` `Down` | Louder, quieter |
| `H` | Heart: like the song |
| `Ctrl K` `/` | Search everything |
| `Enter` | Now Playing |
| `L` | Lyrics |
| `T` | Moving lyrics on the whole screen |
| `Q` | Queue |
| `I` | Mini player |
| `W` | Watch the video |
| `E` | Equalizer and sound |
| `U` `Shift U` | Next interface, previous |
| `C` `Shift C` | Next colours, previous |
| `D` | Dark or light |
| `V` `Shift V` | Next visualizer, previous |
| `Ctrl Z` | Undo: bring back what you took away |
| `?` | All shortcuts |

You can change every shortcut in **Settings**, under **Keyboard**.

## Update

Open **Settings**, then **About**, and choose **Check for new version**. If there is one, **Update** opens the installer in a terminal. You can also run the install command again at any time.

Your library, playlists and settings are kept.

## Command line

`duskytunes-cli` talks to the background service, which makes it useful in scripts:

```bash
duskytunes-cli show                            # open the window
duskytunes-cli search '{"query":"daft punk"}'  # search, answered as JSON
duskytunes-cli events                          # print playback events as they happen
```

## Build from source

You need a current stable Rust toolchain and the packages listed in [`packaging/arch/PKGBUILD`](packaging/arch/PKGBUILD).

```bash
git clone https://github.com/Ubaidullah-Web-Dev/Duskytunes.git
cd Duskytunes
./scripts/build-binaries.sh
./scripts/try.sh target/release
```

`try.sh` runs your build without installing it. Press `Ctrl C` to return to the installed version.

Duskytunes is written in Rust. The window uses [iced](https://iced.rs) and playback uses [mpv](https://mpv.io). The source lives in `crates/`: `duskytunes-ui` is the window, `duskytunesd` the background service and `core` the part that handles accounts, the library and playback.

## Credits

Duskytunes is maintained by [Ubaid](https://github.com/Ubaidullah-Web-Dev).

It is based on [Ryotunes](https://github.com/Ryoku-dev/ryotunes) and [LiMusic](https://github.com/SimoHypers/limusic), both under the GPL. Official audio for music videos, SponsorBlock, headphone blend and the equalizer profile format follow ideas from [ArchiveTune](https://github.com/rukamori/ArchiveTune). The sources of the statues are listed in [`crates/duskytunes-ui/assets/stone/README.md`](crates/duskytunes-ui/assets/stone/README.md).

## License

[GPL-3.0-or-later](LICENSE). The bundled fonts are under the SIL Open Font License, and the Japanese dictionary keeps its own license. Details are in [UPSTREAM.md](UPSTREAM.md).

Duskytunes is an independent project and is not affiliated with YouTube, Spotify, SoundCloud, TIDAL or Discord.

<p align="center">
  <img src="docs/banner.png" alt="Akmē on the Display page: gamma and colour sliders next to a before and after preview of a game" width="100%">
</p>

<p align="center">
  <a href="https://github.com/realKarasu/akme/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/realKarasu/akme?label=download&color=ff4d5a"></a>
  <img alt="Windows, macOS and Linux" src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-2a0a0d">
  <a href="LICENSE"><img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-2f7d5b"></a>
</p>

<h3 align="center">Make your games easier to see, on every screen you own.</h3>

<p align="center">
  Akmē brightens dark corners, makes colours pop and puts a crosshair in the middle of your screen.<br>
  It runs on Windows, macOS and Linux.
</p>

<p align="center"><sub>Akmē was called Luna up to version 0.9.1. Installed copies of Luna update to Akmē by themselves and keep their settings.</sub></p>

---

## Free and open source, forever

Akmē costs nothing today and will cost nothing tomorrow. There is no paid version, no subscription, no licence key, no account and no advert. It collects nothing about you: your settings stay on your computer. The whole source code is public under the [MIT licence](LICENSE), so anyone can read it, check it, build it and keep it alive.

## Download

Pick your system on the **[latest release page](https://github.com/realKarasu/akme/releases/latest)**:

| Your computer | File to download | |
| --- | --- | --- |
| **Windows 10 or 11** (64-bit) | `Akme_x.y.z_x64-setup.exe` | Recommended. An `.msi` is there too. |
| **macOS 10.15 or newer** (Apple silicon and Intel) | `Akme_x.y.z_universal.dmg` | One file for every Mac. |
| **Linux** (64-bit, X11) | `Akme_x.y.z_amd64.AppImage` | Runs on most distributions. |
| **Debian, Ubuntu, Mint, Pop!_OS** | `Akme_x.y.z_amd64.deb` | Installs like any other package. |

Once installed, Akmē keeps itself up to date: new versions are downloaded and checked against the project's signature by the app itself. You can turn that off in Settings.

## What Akmē does

- **See into the dark.** Raise gamma and brightness so enemies hiding in shadows stand out, without washing out the rest of the picture.
- **Make colours pop.** Turn up vibrance so players and items jump off the background. Akmē finds your graphics card (NVIDIA, AMD, Intel) by itself and uses the best setting it has.
- **One setting per screen.** Each monitor gets its own look, saved for next time.
- **Presets in one click.** 27 ready-made looks, your own presets, and share codes to swap them with friends.
- **Crosshair overlay.** 10 designs, any colour and size, on top of any game, on the screen you choose.
- **Ultra Zoom** (Windows). Hold a key to magnify the middle of the screen.
- **Borderless window** (Windows). Takes the frame off a game in windowed mode, keeping its size or filling the screen, by key or by itself for the games you pick.
- **Game profiles** (Windows). Pick a gamma and colour preset, a crosshair, a resolution and refresh rate for each game, on one screen or several: Akmē sets them when the game starts and puts everything back when it closes. Games installed by Steam, Epic and GOG are listed for you.
- **FPS counter and Potato Mode** (Windows). A small frame counter in a corner of the screen, with a frame time graph and the load of the PC if you want them, and one switch that gives the game everything a slow PC has.
- **Look wheel.** Hold a key, point at a preset, let go: the look changes instantly.
- **Optimizer** (Windows). Ten common gaming tweaks in one place, each one with an undo.
- **Clean** (Windows and macOS). Finds the caches, temporary files, old logs and crash reports that pile up on a PC and deletes the ones you tick.
- **Debloat** (Windows). Ninety or so switches for the data Windows sends, the ads, Copilot and Recall, the taskbar, File Explorer, services and the apps that came with the PC, with Minimal, Recommended and Advanced presets or your own pick.
- **Cursor** (Windows). Draw your own Windows pointer (four shapes, two colours, any size from 32 to 128 px) or import a pointer pack you downloaded, and one press to get the old one back.
- **Six styles.** Change the whole look of the app: Akmē, Nebula, Observatoire, Calibration, Terrain or Studio. Akmē comes in eight colours of light.

Akmē never opens, reads or changes a game's files or memory. It only uses the screen settings your system offers to every program, like night light tools do.

The menu has six sections, each with its tabs: **Display** (Adjust, Presets), **Aim** (Crosshair, Zoom), **Games** (Performance, Borderless), **System** (Optimizer, Clean, Debloat), **Look** (Theme, Cursor) and **Settings** (General, Binds). Tabs that only work on Windows are hidden on macOS and Linux.

## Your first five minutes

1. **Install and open Akmē.** It sits in the system tray (the menu bar on macOS) while it runs.
2. **Pick your screen** at the top of Display, then try a preset or move the Gamma slider. The preview shows the change before and after.
3. **Set your keys** in Settings, Binds tab: one for the look wheel, one to switch tuning on and off, one for the zoom.
4. **Turn on the crosshair** in Aim if you want one, and choose its shape and colour.
5. **Done.** Quit Akmē or press Reset at any time and your screens go back to exactly how they were.

## First launch, system by system

<details>
<summary><b>Windows</b>: "Windows protected your PC"</summary>

<br>

Akmē is not signed with a paid certificate, so SmartScreen warns about it the first few times it is downloaded. This is not a virus alert. Click **More info**, then **Run anyway**. Akmē installs for your user only. When it opens, it asks Windows once to run as administrator so every page works (turn this off in Settings, Always start as administrator; refusing the prompt is fine too). With Start with Windows, a logon task then starts it as administrator without asking.

</details>

<details>
<summary><b>macOS</b>: "Akmē can't be opened" and the Accessibility permission</summary>

<br>

1. Open the `.dmg` and drag **Akmē** into **Applications**.
2. The first time you open it, macOS stops it because it does not come from the App Store. Open **System Settings > Privacy & Security**, scroll down and click **Open Anyway** next to Akmē, then confirm.
3. For your keys and mouse buttons to work in games, allow Akmē in **System Settings > Privacy & Security > Accessibility**. Akmē shows a reminder until this is on.

</details>

<details>
<summary><b>Linux</b>: AppImage, .deb and X11</summary>

<br>

- **AppImage**: make it executable, then run it.
  ```sh
  chmod +x Akme_*_amd64.AppImage
  ./Akme_*_amd64.AppImage
  ```
- **.deb**: `sudo apt install ./Akme_*_amd64.deb`, then open Akmē from your app menu.
- Akmē needs an **X11 session**. On GNOME or KDE with Wayland, pick the "on Xorg" session at the login screen. Under Wayland Akmē still opens but shows a note, because Wayland does not let programs change screen colours or read keys.
- NVIDIA cards get the driver's digital vibrance through `nvidia-settings`, which comes with the NVIDIA driver.
- The crosshair needs a desktop with a compositor (the default on GNOME, KDE, Cinnamon and Xfce) to be see-through.

</details>

## What works where

| | Windows | macOS | Linux (X11) |
| --- | :---: | :---: | :---: |
| Gamma, brightness, contrast, red, green, blue | ✓ | ✓ | ✓ |
| Presets, share codes, before/after preview | ✓ | ✓ | ✓ |
| Crosshair overlay | ✓ | ✓ | ✓ |
| Binds and look wheel | ✓ | ✓ (Accessibility) | ✓ (keyboard, mouse 1 to 3) |
| Vibrance, NVIDIA | ✓ | | ✓ |
| Vibrance, AMD | ✓ | | |
| Hue, saturation, colour boost | ✓ | | |
| Ultra Zoom | ✓ | | |
| Borderless window | ✓ | | |
| Game profiles, FPS counter, Potato Mode | ✓ | | |
| Optimizer | ✓ | | |
| Clean, Disk space | ✓ | ✓ (Full Disk Access for some folders) | |
| Debloat, Cursor | ✓ | | |
| Automatic updates | ✓ | ✓ | ✓ (AppImage) |

The empty boxes are not missing work: they rely on features that only Windows offers to ordinary programs, like the full-screen colour filter and the magnifier. Akmē hides what your system cannot do instead of showing buttons that do nothing.

## Questions

**Is it safe to use in online games?**
The crosshair is a separate see-through window above the game, and colour changes use the same system settings as night light tools. Nothing is loaded into the game. Rules still differ between games and tournaments, so check the rules of the game you play before using it in ranked matches.

**How do I put everything back?**
Press Reset on the Display page, switch tuning off in the sidebar, or quit Akmē. If Akmē ever closes unexpectedly, your screens are put back the next time it starts.

**Where are my settings?**
In plain JSON files: `%APPDATA%\Akmē` on Windows, `~/Library/Application Support/Akmē` on macOS, `~/.config/akme` on Linux. The Settings page has a button that opens the folder.

**Does Akmē connect to the internet?**
Only to check this repository for a new version, which you can turn off in Settings. Nothing about you or your computer is ever sent.

**I found a bug or have an idea.**
[Open an issue](https://github.com/realKarasu/akme/issues) with what you did, what you expected and your system. Akmē sends no reports by itself, so an issue is the only way we hear about it.

## All the details

<details>
<summary>Full feature list</summary>

### Display tuning (per screen)
- **Tone**: gamma (0.60 to 3.00), brightness (-20 to +20), contrast (70 to 130 %) and red, green and blue gain (20 to 180 %), applied through the screen's gamma ramp. A live curve graph shows the result against a dashed identity line.
- **Colour** (Windows): hue (-180 to +180) and saturation (0 to 350 %) through the Windows colour effect, plus vibrance (0 to 250 %). Vibrance uses the driver's own setting where there is one: NVIDIA digital vibrance or AMD saturation, both loaded at run time with nothing to install. Whatever the driver cannot reach, and every screen on Intel or other cards, gets a matching saturation boost instead.
- **Vibrance on Linux**: NVIDIA digital vibrance through `nvidia-settings`.
- **Before/after preview** on reference pictures with a draggable split, using exactly the same math as the real output.
- Originals are saved at start and put back on quit, after a crash (a restore file is replayed on the next start) and from the Reset button. A master **Tuning on/off** switch.

### Presets
- 15 built-in gamma presets and 12 colour presets as cards with live thumbnails.
- Save your own, rename, delete, and **Restore defaults** to bring deleted built-ins back.
- **Share codes** (`AKME-G-...`, `AKME-C-...`, `AKME-X-...`) with a checksum, so a mistyped code is caught.

### Game tools
- **Ultra Zoom** (Windows): hold a key or mouse button to magnify the middle of a chosen screen (1.5x to 8x).
- **Borderless** (Windows): pick an open window and click Make borderless, or press your key in game. By default the game keeps its size and place; it can also fill the screen, sit centred at 16:9, 21:9 or 4:3, or take a custom size. Remember a game and Akmē does it by itself each time it opens.
- **Game profiles** (Windows): add a game from the ones Steam, Epic and GOG installed, from the open programs, or by its program name. A profile can also set the mode of your other screens, for graphics cards that only offer a screen's best mode when another screen runs slower: the other screens change first and everything goes back in reverse. While it runs, Akmē applies its gamma preset, colour preset, crosshair (hidden, shown, or a saved slot), screen resolution and refresh rate, Potato Mode and Borderless. Everything goes back when it closes, when Akmē quits, and at the next start after a crash. Profiles start about two seconds after the game.
- **FPS counter** (Windows): frames per second, frame time and 1% low of the game in front, in the corner and on the screen you choose. It can show the frames, the PC details, or both, with the colour, size and background you choose (a background of 0 leaves only the numbers). A frame time graph and a block of PC details (processor and graphics card load, card temperature, video memory and memory in use) can be added under it. Frames are read from Windows' own events, from the game for Direct3D 9 to 12 and from the display for Vulkan and OpenGL, so counting needs Akmē to run as administrator; the PC details do not. It cannot show over exclusive full screen, and processor temperature is not read.
- **Potato Mode** (Windows): the game in front gets high priority, other programs in your session slow down with Windows' efficiency mode, and the power plan, Game Mode, background recording, transparency and animations switches go on if they were off. Voice chat, streaming, music and system programs are left alone. By switch, by key, or per game profile, and undone when it stops.
- **Binds**: keyboard keys or mouse buttons for Zoom, Borderless, FPS counter, Potato Mode, Tuning on/off, four colour keys and the look wheel. Click a key box and press the key to record it.
- **Look wheel**: hold F7 (changeable), point with the mouse at one of up to 8 presets, release to apply.

### Crosshair overlay
- Transparent, click-through, always on top, on the screen you choose.
- 10 designs, 8 colours (or any colour), sliders for ring, arm length, gap, thickness, centre dot, outline and opacity.
- 8 save slots, share codes, and an optional global **Ctrl + Alt + Shift + F11** toggle (off by default).

### Optimizer (Windows)
- **Optimize all** and **Undo all**, plus 10 switches: High performance power plan, Game Mode, background recording off, optimizations for windowed games, mouse acceleration off, Sticky Keys popup off, notifications off, background apps off, transparency effects off and window animations off.
- Every switch reads the current state and backs it up before changing anything, so Undo restores exactly what you had. Only per-user settings are changed.

### Clean (Windows and macOS)
- One scan measures what can go, grouped as Windows, Browsers, Apps and games, and Developer tools, with the size of each item.
- **Windows**: temporary files older than a day, crash dumps and error reports, Windows Update downloads, old Windows logs, the thumbnail cache and the Recycle Bin.
- **Browsers**: page and picture caches of Chrome, Edge, Brave, Vivaldi, Opera, Opera GX, Arc and Firefox, for every profile. History, passwords and cookies stay.
- **Apps and games**: Discord, Steam, Epic Games Launcher, Battle.net, Spotify, Teams and Slack caches, and the NVIDIA, AMD and Intel shader caches.
- **Developer tools**: npm, Yarn, pip, NuGet, Cargo and Go download caches.
- The safe items are ticked by default; the Recycle Bin, shader caches, thumbnails and package caches are left for you to choose. Files a program holds open are skipped, and Akmē says which program is open.
- Items that belong to Windows need administrator: **Restart as administrator** reopens Akmē on the Clean page after Windows asks for permission.
- Akmē never follows links or junctions out of a folder, and never touches documents, downloads or game saves.
- **On a Mac**: app caches in `~/Library/Caches` unused for a day (Apple's own are left alone), temporary files, logs older than a week, crash reports, old iPhone and iPad updates and the Trash; browser caches of Chrome, Edge, Brave, Vivaldi, Opera, Arc, Firefox and Safari; Discord, Steam, Spotify, Teams and Slack; Xcode build files and device support, and Homebrew, npm, Yarn, pip, CocoaPods, Cargo and Go caches. Nothing needs administrator. The Trash and Safari's cache need Full Disk Access, and the page opens the right System Settings pane. Other apps' sandboxes (`~/Library/Containers`) are never read.

### Debloat (Windows)

- The page reads the PC first: a switch is on when the setting is already in place, and apps that are not installed say so.
- **Minimal**, **Recommended** and **Advanced** tick more and more switches; **Custom** is your own pick. A preset never unticks what is already in place. Nothing changes until you press **Apply**.
- Every switch that is not an app saves the old value before changing it. Untick it and apply, or press **Undo everything**, and it comes back. Removed apps are not reinstalled by Akmē: they are free in the Microsoft Store.
- Switches that change the whole PC or Windows services need administrator. As administrator Akmē can also make a restore point first.
- The switches are the ones documented by open source tools: Win11Debloat by Raphire, WinUtil by Chris Titus Tech and Sophia Script. Akmē sets them with its own code, runs none of their scripts and downloads nothing.

### Cursor (Windows)

- Pick a shape (Classic, Sharp, Round, Dot), a colour, an outline and a size. The preview shows the ten pointers that change over a light and a dark background.
- **Use this pointer** writes the pointer files in Akmē's data folder and makes them the Windows pointer. The scheme and size you had are saved the first time; **Back to the Windows pointer** restores them.
- The busy and working circles stay the Windows ones, and games that draw their own pointer keep it.
- **Your own pointer**: pick the folder of a pointer pack (.cur and .ani files). Akmē finds which file is which pointer from the pack's `theme.json` or install `.inf`, or from the file names, copies the files into its data folder and makes them the Windows pointer. Pointers the pack does not have stay the Windows ones. Animated pointers keep moving, and the size stays the one set in Windows.

### Hardware (Windows)

- What is inside the PC, in the spirit of CPU-Z and GPU-Z: the processor (codename, cores, clocks, caches, instructions, socket), the motherboard and BIOS, each memory module (size, speed, maker, part number) and each graphics card (driver version and date, video memory, PCIe link). None of it needs administrator.
- Live values refresh every second while the page is open and stop when you leave it: load and clock of every thread, and the graphics card's load, clocks, video memory, temperatures, fan, power and voltage (AMD and NVIDIA).
- Processor temperatures, core voltages and package power come from [PawnIO](https://pawnio.eu), a signed driver, and need administrator. Akmē ships PawnIO's official installer (2.2.0, unmodified) and runs it silently when the driver is missing: at an elevated start (setting "Install PawnIO when missing", on by default) or from the Install PawnIO button. It also ships PawnIO modules (AMD Ryzen, Intel Core, Super I/O), all downloaded and checked by `npm run fetch:pawnio` before a release build; without them the page works and only those sensors are missing.
- **Copy as text** puts the whole report on the clipboard.

### Processes (Windows)

- Every running program on one line, all its copies added up: processor, private memory, disk read and write per second, graphics, number of copies, user and start time. Refreshed every 2 seconds, only while the page is open. Sort by any column and search by name, path or service.
- **Trust** comes from facts only: the file's digital signature and where it sits on disk. Trusted, Check or Suspicious, with the reasons; Pending while the signature is checked. It is a hint, not a virus scan.
- Click a program to open its file location, send it to the Virus scan page with **Scan this file**, or end it after a confirmation. Parts Windows cannot live without are refused.
- **Starts with Windows** lists the registry, startup folder and sign-in task entries with their signer and trust. Read only.
- Without administrator, Windows hides the path and disk use of some programs; **Restart as administrator** shows them.

### Checkup (Windows)

- **Run checkup** reads the PC in a few seconds and lists problems, warnings and what is fine, each with what to do: drive space, Windows updates, activation, antivirus and firewall, a waiting restart, memory below its speed, blue screens, program crashes and device errors of the last 30 days.
- An inventory sums up Windows, the processor, memory, graphics, disks, network, sound and settings. **Copy report** puts it all on the clipboard as plain text.
- Everything is read through WMI over COM inside Akmē, not one PowerShell per question: that would take close to a minute and flash windows. Nothing is changed.
- Disk wear and power-on hours need administrator; the page says what it could not read.

### Virus scan (Windows)

- Pick a file or drop it on the window. On this PC, Akmē reads its size, type and SHA-256, SHA-1 and MD5 hashes, and for programs the processor, build date, imported libraries, sections with their entropy, a packing hint and the Authenticode signature. Microsoft Defender then scans it without deleting or moving anything (when Defender is not the active antivirus, the page says so).
- **VirusTotal** uses your own free key, kept in Windows Credential Manager. **Check the hash** sends only the SHA-256. When VirusTotal does not know the file, **Upload the file** sends it after a warning: uploaded files become available to VirusTotal's paying customers.
- The last 20 scans are kept in Akmē's data folder.

### Discord (Windows)

- **Read this first**: these pages use your own Discord token to act as your account. Discord does not allow that, and it can get your account limited or banned. Deleted messages and removed friends cannot be brought back.
- **Account**: sign in with a QR code scanned in the Discord app on your phone, on Discord's own sign-in page (a private window: password, two-factor and captcha work as usual), or by pasting your token. Akmē checks the token with Discord, keeps it in Windows Credential Manager (never in its settings files or logs, never shown again) and sends it only to discord.com. Change your status, custom status, display name, about me and picture. When Discord asks for a password or a captcha, Akmē says so and stops. **Sign out** forgets the token.
- **Friends**: friends, received and sent requests, and blocked people, with search and select all. Remove, accept, decline, cancel or unblock many at once, one by one at a slow pace, with pause and stop.
- **Messages**: pick a conversation or paste a server channel id, and optionally dates. Akmē counts your own messages, asks, then deletes them about one a second or slower. It follows Discord's rate limits and slows down when asked. Jobs keep running when you change page.

### Styles and settings
- Six styles that change the whole look of the app, each with its own fonts and one detail of its own: **Akmē** (the default: black with curves of light in red, blue, green, violet, amber, cyan, pink or white, the logo and accent taking the same colour, or your own picture or GIF), **Nebula** (animated night sky, or your own picture or GIF), **Observatoire** (graphite night, tick marks under every slider), **Calibration** (light measuring lab, grey step wedge under the preview), **Terrain** (phosphor green, sight brackets, segmented sliders) and **Studio** (dense grading suite with a live histogram).
- Accent colour for every style.
- Start with your computer, start minimized to the tray, close to tray, and a tray icon with quick toggles.

### Updates
- Akmē checks this repository's latest release a few seconds after it starts, then every 6 hours.
- A new version is downloaded and its signature is checked against the public key built into the app, so only files signed by the project are accepted.
- Found at start: it installs right away and Akmē opens again. Found later: it waits and installs when Akmē quits, or at once from **Restart to update**, so a game is never cut off.
- **Automatic updates** can be turned off in Settings; **Check now** still works.

</details>

<details>
<summary>How it works, system by system</summary>

| Part | Windows | macOS | Linux |
| --- | --- | --- | --- |
| Tone | `SetDeviceGammaRamp` | `CGSetDisplayTransferByTable` | XRandR CRTC gamma |
| Hue, saturation | `MagSetFullscreenColorEffect` | | |
| GPU per screen | DXGI adapters and outputs | | `/sys/class/drm` |
| Vibrance, NVIDIA | NVAPI, from `nvapi64.dll` | | `nvidia-settings` |
| Vibrance, AMD | ADL saturation, from `atiadlxx.dll` | | |
| Ultra Zoom | `MagSetFullscreenTransform` | | |
| Borderless window | `SetWindowLongPtrW`, `SetWindowPos` | | |
| Binds and look wheel | Low-level keyboard and mouse hooks | Polling, needs Accessibility | Polling the X server |
| Start with the computer | `Run` registry key | LaunchAgent | XDG autostart entry |
| Optimizer | Per-user registry, `powercfg`, `SystemParametersInfo` | | |
| Clean | File system, `SHQueryRecycleBinW`, `SHEmptyRecycleBinW` | File system | |
| Disk space | `FindFirstFileExW`, `SHFileOperationW` | File system, `statfs`, `NSFileManager` Trash | |
| Updates | NSIS installer | `.app` bundle | AppImage |

Windows limits how far a gamma ramp may move from neutral for programs without administrator rights. When a curve is refused, Akmē applies the strongest version Windows accepts and tells you how much of it is active. macOS and Linux have no such limit.

</details>

## Build it yourself

You need [Node.js](https://nodejs.org/) 18 or newer and the [Rust toolchain](https://rustup.rs/).

<details>
<summary>Extra packages per system</summary>

- **Windows**: the MSVC build tools and WebView2 (already part of Windows 11).
- **macOS**: the Xcode command line tools (`xcode-select --install`).
- **Debian or Ubuntu**:
  ```sh
  sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
    libxdo-dev libssl-dev libx11-dev libxrandr-dev patchelf file pkg-config build-essential
  ```

</details>

```sh
npm install
npm run tauri build
```

The packages end up in `src-tauri/target/release/bundle/`. Other useful commands:

```sh
npm run tauri dev                 # run in development mode
npm run build                     # type-check and build the interface only
cd src-tauri && cargo test        # unit tests
```

Opening `dist/index.html` from a plain web server shows the interface in a browser preview mode with a demo backend: nothing on your computer is changed.

<details>
<summary>Publishing a release (maintainers)</summary>

```sh
npm run release -- 0.4.0 "What changed, in one or two lines"
```

The script bumps the version, builds and signs the Windows installers, pushes the tag, waits for GitHub Actions to build the macOS and Linux packages, signs those too, writes `latest.json` and creates the GitHub release that every installed copy reads. It needs the [GitHub CLI](https://cli.github.com/) signed in and the updater private key at `%USERPROFILE%\.tauri\luna-updater.key` (or in `TAURI_SIGNING_PRIVATE_KEY`). That key never goes in the repository or in GitHub: every signature is made on the maintainer's machine.

</details>

## Contributing

Bug reports, ideas, translations and pull requests are all welcome. If you are new to open source, an issue describing what you saw is already a real help. Testing on a Mac or a Linux machine with an unusual setup is especially useful.

> Akmē is an independent project. It is not affiliated with, endorsed by or connected to any other display tuning product or company.

## Licence

[MIT](LICENSE). Free to use, change and share, forever.


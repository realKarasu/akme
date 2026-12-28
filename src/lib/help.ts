// Questions and answers. The Questions button in the title bar shows the ones of the page in front.
export type HelpItem = [question: string, answer: string];

export const HELP: HelpItem[] = [
  [
    "How do I get Akmē?",
    "Download it for Windows, macOS or Linux from the project's releases page, or build it yourself from the source code with the two commands in the README. There is nothing to buy and no account to make.",
  ],
  [
    "How do I cancel or get a refund?",
    "There is nothing to cancel and nothing to pay back: Akmē is free, has no subscription and never asks for payment. To remove it, quit Akmē (your screens go back to normal), then uninstall it like any other app: Apps in Windows Settings, the Applications folder on macOS, or your package manager on Linux.",
  ],
  [
    "How do I contact you?",
    "Open an issue on the project's code page with what you did, what you expected, your system (Windows, macOS or Linux) and its version. Akmē sends nothing about you, so a report is the only way we hear about a bug or a question.",
  ],
  [
    "Are crosshair overlays and screen filters allowed in games?",
    "Akmē's crosshair is a separate see-through window drawn above the game, and its colour changes use the same system settings as night light tools, so nothing is loaded into the game. Rules still differ from one game and one tournament to another, so check the rules of the game you play before using them in ranked matches.",
  ],
  [
    "Does Akmē work on macOS and Linux?",
    "Yes, with fewer tools. Gamma, brightness, contrast, red, green and blue, the crosshair, the look wheel and binds work on all three systems. On macOS, binds need the Accessibility permission (System Settings > Privacy & Security > Accessibility). On Linux, Akmē needs an X11 session, and NVIDIA cards also get the driver's digital vibrance through nvidia-settings. Hue, saturation, Ultra Zoom and the Optimizer use Windows features and only exist there.",
  ],
  [
    "Does Akmē touch my games?",
    "No. Akmē never opens, reads or changes a game's files or memory, and it loads nothing into a game. It only uses the screen settings your system offers to every program: the colour curve of each display, the Windows magnifier colour effects and, where the driver allows it, the NVIDIA or AMD vibrance setting.",
  ],
  [
    "Why does strong gamma look weaker than the slider?",
    "Windows limits how far a program may bend the colour curve without administrator rights. When a setting goes past that limit, Akmē applies the strongest curve Windows accepts and shows a note under the sliders. macOS and Linux have no such limit.",
  ],
  [
    "How do I put my screens back to normal?",
    "Use Reset on the Display page, turn tuning off in the sidebar, or quit Akmē. Every screen also goes back to normal if Akmē closes unexpectedly or the computer restarts.",
  ],
  [
    "Does Akmē work on AMD and Intel graphics?",
    "Yes. Akmē finds the card behind each screen by itself. On Windows it uses NVIDIA's digital vibrance, AMD's saturation setting, and on Intel or any other card a colour boost that looks the same. Gamma, the crosshair and the look wheel work on every card and every system.",
  ],
  [
    "Can I undo the Optimizer?",
    "Yes. The Optimizer exists on Windows only, and Akmē saves the old value of every Windows setting before it changes it. Undo all, or switching a tweak off, puts that saved value back.",
  ],
  [
    "Where are my settings, and are they sent anywhere?",
    "They are plain JSON files in Akmē's settings folder (AppData on Windows, Application Support on macOS, ~/.config/akme on Linux), which you can open from the Settings page. Akmē has no account and no statistics: your settings never leave your computer. The only thing it fetches online is the update check, which you can turn off in Settings.",
  ],
];

// Shown on the Zoom page.
export const AUTOCLICKER_HELP: HelpItem[] = [
  [
    "How do I stop it right away?",
    "Press your Auto Clicker shortcut again, press Esc, or switch to Akmē and click Stop clicking. While Pause inside Akmē is turned on, moving into Akmē pauses clicks automatically so you never click controls by accident.",
  ],
  [
    "Can I bind a mouse button to click that same button?",
    "Yes. Akmē tags every click it sends and ignores injected clicks in its own hook, so holding Mouse 1 or Mouse 2 to auto-click never triggers a loop.",
  ],
  [
    "A game misses some clicks at high speed.",
    "Raise Press duration from 12 ms to 20 or 30 ms. Games that check mouse buttons once per frame can miss clicks that release before the next frame. If the game runs as administrator, start Akmē as administrator too so Windows delivers its clicks.",
  ],
  [
    "Are auto clickers allowed in online games?",
    "Akmē sends standard Windows mouse input and never touches a game's memory or files, but most competitive multiplayer games forbid automated clicking in their rules. Use it only in single-player games, idle games, private servers or desktop tasks where it is allowed.",
  ],
];

export const SHREDDER_HELP: HelpItem[] = [
  [
    "How is this different from the Uninstaller or the Recycle Bin?",
    "File Shredder overwrites selected files and deletes them without using the Recycle Bin. Use the Uninstaller for installed apps.",
  ],
  [
    "Can a shredded file be recovered?",
    "Treat deletion as permanent. Overwriting cannot guarantee physical erasure on SSDs. Backups, snapshots and Windows history can still exist.",
  ],
  [
    "Why are Windows and Program Files refused?",
    "To protect your system from an accidental drop, Akmē refuses whole drives, Windows, Program Files, top-level profile folders (like your entire Desktop or Documents folder itself) and Akmē's own folder. Pick the specific files or subfolders inside them instead.",
  ],
];

export const ZOOM_HELP: HelpItem[] = [
  [
    "The zoom does nothing in my game. Why?",
    "Check that a key is set above, then set the game to borderless or windowed mode: in exclusive full screen, Windows may not be able to magnify the picture. If Akmē says magnification is not available on this PC, the Windows magnifier itself is turned off or missing.",
  ],
  [
    "Is zooming allowed in games?",
    "Akmē uses the Windows magnifier, the same one the accessibility settings use, so nothing is loaded into the game. Some games and tournaments still forbid any zoom tool, so check their rules before using it in ranked matches.",
  ],
  [
    "Why only on Windows?",
    "Ultra Zoom relies on the Windows magnifier. macOS and Linux have no equivalent that Akmē can drive the same way, so the page only appears on Windows.",
  ],
];

// Shown on the Borderless page.
export const BORDERLESS_HELP: HelpItem[] = [
  [
    "The game still has a frame.",
    "Set the game to windowed mode in its own video settings first, not full screen. Some games draw their frame again when you change the resolution: Akmē takes it off again by itself for remembered games, otherwise press the key again.",
  ],
  [
    "Can the game fill my ultrawide screen?",
    "By default Akmē only takes the frame off and leaves the game where it was. Pick Fill the screen under Size to stretch the window across the whole screen, or 16:9 or 21:9 to centre it in the middle of the screen.",
  ],
  [
    "Nothing happens with one game.",
    "If the game runs as administrator, Windows does not let other programs change its window. Start Akmē as administrator too, or start the game normally. A few anti-cheat systems also lock their window.",
  ],
  [
    "Is it safe with anti-cheat?",
    "Akmē only changes the frame and position of the window through standard Windows calls, the same as moving a window by hand. Nothing is loaded into the game and its files are never touched.",
  ],
  [
    "How do I get the frame back?",
    "Press the key again, click Restore, or close the game. A window Akmē changed stays that way until then, even if you quit Akmē.",
  ],
];

// Shown on the Clean page.
export const CLEAN_HELP: HelpItem[] = [
  [
    "What does Akmē delete?",
    "Only files that programs make again by themselves: caches, temporary files, old logs and crash reports. Your documents, downloads, game saves, passwords, browsing history and cookies are never on the list, so you stay signed in everywhere.",
  ],
  [
    "Why does some space stay after cleaning?",
    "A program that is open keeps some of its files in use, and Windows does not let anyone delete those. Close the browser, Discord or the launcher marked as open, then clean again. Temporary files from the last day also stay, in case a setup is still using them.",
  ],
  [
    "Why do some items need administrator?",
    "Windows Update downloads, the Windows temp folder and system crash dumps belong to Windows itself. Restart Akmē as administrator from this page to clean them; Windows asks for permission first.",
  ],
  [
    "Should I clear the shader cache?",
    "Only when a game shows graphics glitches, or after a driver update. Games build their shaders again on the next launch, which can stutter for a few minutes, so it is not ticked by default.",
  ],
  [
    "Why does the space fill up again?",
    "Caches grow back as you use your programs, and that is normal: it is what keeps pages and games loading fast. Cleaning once a month, or when the disk is nearly full, is plenty.",
  ],
];

export const GAMES_HELP: HelpItem[] = [
  [
    "When does a profile start?",
    "Akmē looks at the running programs every two seconds. A couple of seconds after the game opens, its gamma, colour, crosshair and screen mode are set. When it closes, or if Akmē quits or crashes, everything goes back.",
  ],
  [
    "The resolution did not change.",
    "Only the modes the screen offers are listed. A game in exclusive full screen sets its own resolution and wins: use windowed or borderless mode, or pick the same mode in the game.",
  ],
  [
    "Why change another screen for a game?",
    "Some graphics cards cannot run two fast screens at full speed together, so the best mode of one screen only appears when the other runs slower. Under Other screens, pick the slower mode: Akmē sets it first, then the game's screen, and puts both back when the game closes. Modes marked not offered now are tried once the other screens have changed.",
  ],
  [
    "The installed games list picked the wrong program.",
    "Akmē reads where Steam, Epic and GOG installed each game and guesses which program in the folder is the game. If a profile never starts, delete it and add the game while it is open, or type its program name. Games from other launchers are added that way too.",
  ],
  [
    "The FPS counter shows dashes.",
    "It counts the game in front. Direct3D 9 to 12 games are counted from their own frames, Vulkan and OpenGL games from what Windows puts on screen. Windows asks for Akmē to run as administrator for this, and an overlay cannot show over exclusive full screen.",
  ],
  [
    "Can I see the PC details without the FPS?",
    "Yes. Under What it shows, pick PC only: the counter becomes two short lines with the processor and graphics card load, the card's temperature and the memory in use. This needs no administrator, because no frames are counted.",
  ],
  [
    "Can I take the background off?",
    "Yes. Set Background to 0 and only the numbers stay, with a thin dark edge so they read over bright scenes. The colour and the size are right below.",
  ],
  [
    "What do the PC details show?",
    "Processor and graphics card load, the card's temperature, and the video memory and memory in use, read every second. They work without administrator. The temperature comes from the AMD or NVIDIA driver; processor temperature is not shown because Windows does not share it without a driver.",
  ],
  [
    "Is Potato Mode safe?",
    "It only changes priorities and five Optimizer switches that undo cleanly, and it writes down what it changed. Turning it off, quitting Akmē or the next start after a crash puts everything back.",
  ],
];

export const DEBLOAT_HELP: HelpItem[] = [
  [
    "What do the presets tick?",
    "Minimal turns off the data Windows sends, the ads and the suggested apps, and changes nothing you would notice day to day. Recommended adds the Copilot, Recall and taskbar extras most people never use. Advanced also turns off services and features some people rely on, so read its list. Custom starts from how your PC is now. A preset never unticks something that is already in place.",
  ],
  [
    "Can I undo it?",
    "Every switch that is not an app writes down the old value before it changes anything. Untick it and press Apply, or press Undo everything, and the old value comes back. Removed apps are different: Akmē cannot reinstall them, you get them back for free from the Microsoft Store.",
  ],
  [
    "Why do some switches need administrator?",
    "They change settings shared by every account of the PC, or Windows services. Restart Akmē as administrator from the banner and they unlock. The other switches only change your own account.",
  ],
  [
    "Nothing changed on screen.",
    "Taskbar and File Explorer switches show after File Explorer restarts: the button appears once they are applied. A few others wait for the next sign-in or restart, and say so next to their name.",
  ],
  [
    "A Windows update put something back.",
    "Big updates sometimes reinstall apps or reset a setting. Open this page again: what came back is unticked, so pick your preset and apply once more.",
  ],
  [
    "Where do these switches come from?",
    "They are the settings that well known open source debloat tools document: Win11Debloat by Raphire, WinUtil by Chris Titus Tech and Sophia Script. Akmē sets them with its own code, runs none of their scripts and downloads nothing.",
  ],
];

export const CURSOR_HELP: HelpItem[] = [
  [
    "Which pointers change?",
    "The ten you see most: the arrow, the link hand, the text bar, the precision cross, the four resize arrows, the move arrows and the not allowed sign. The busy and working circles stay the Windows ones.",
  ],
  [
    "How do I go back?",
    "Press Back to the Windows pointer. Akmē saved the pointer scheme and size you had before the first change and puts exactly that back.",
  ],
  [
    "The pointer did not change in my game.",
    "Many games draw their own pointer and ignore the Windows one. Akmē changes the Windows pointer only and never touches a game.",
  ],
  [
    "Does it stay after a restart?",
    "Yes. The pointer files are saved in Akmē's data folder and Windows loads them at sign-in, even when Akmē is not running. Keep that folder if you want to keep the pointer.",
  ],
];

export const HARDWARE_HELP: HelpItem[] = [
  [
    "Where do the photos come from?",
    "From a Bing image search, or from the maker's own page when Bing finds nothing that fits. Akmē looks each part up once, by its model name only, then keeps the photo in the settings folder: later visits make no network call. When no photo clearly matches the model, Akmē shows a plain outline instead of a guess.",
  ],
  [
    "What does Akmē send to look up a photo?",
    "Only the model name of the part, for example \"Gigabyte B550 GAMING X V2\". Never your name, the name of this PC, a serial number or anything else about you.",
  ],
  [
    "A photo shows the wrong part. How do I remove it?",
    "Click \"Wrong photo? Hide it\" under the photo: Akmē remembers it and shows the outline instead. Settings can show hidden photos again, delete the saved ones, or turn product photos off completely.",
  ],
  [
    "Why are processor temperatures and voltages missing?",
    "Windows gives programs no way to read them. Akmē reads them through PawnIO, a small signed driver that comes with Akmē (Install PawnIO, or automatically when Akmē starts as administrator), and it needs administrator. Without PawnIO everything else on the page still works. Graphics card temperatures need neither.",
  ],
  [
    "Does Akmē install a driver?",
    "No. Akmē only uses PawnIO when you installed it yourself, and it never uses the old WinRing0 driver that antivirus programs flag. This page only reads sensors and never changes a clock or a voltage. Fan speeds are only changed on the Fans page, when you apply them there.",
  ],
  [
    "Does this page slow my PC down?",
    "No. The live values are read once a second, only while this page is open. They stop as soon as you open another page or hide Akmē.",
  ],
  [
    "Why are some values missing?",
    "Each value comes from Windows, the BIOS or the graphics driver, and some of them leave fields empty. Intel and other graphics cards give load and video memory but no clocks or temperatures. A row without a value is hidden.",
  ],
  [
    "Why does the clock differ from CPU-Z?",
    "Akmē shows the clock Windows measures for each thread over the last second, and the processor clock is the fastest thread. Tools that sample the cores directly can show a slightly different number, and clocks change many times a second.",
  ],
];

export const FANS_HELP: HelpItem[] = [
  [
    "Why are my motherboard fans missing?",
    "Akmē talks to the fan chip on the motherboard through PawnIO, a small signed driver that comes with Akmē, and it needs administrator. It knows ITE IT86xx and IT87xx chips and Nuvoton NCT6775 to NCT6799 chips. Other chips are not shown, and a chip Akmē does not know well is only read, never written.",
  ],
  [
    "What happens to the fans when Akmē closes?",
    "Every fan goes back to the motherboard or the graphics driver, with the mode and speed it had before. That also happens when you press Restore all to auto, when you sign out or shut down, and if Akmē crashes.",
  ],
  [
    "Can a fan stop?",
    "Only if you allow it, and never the processor fan unless you turn off This header cools the processor. The processor fan stays at 20% or more, other fans at 10% or more.",
  ],
  [
    "What if a temperature stops answering?",
    "A fan that follows a curve then runs at full speed, or goes back to the firmware if you chose that. Fixed speeds do not need a temperature.",
  ],
  [
    "What do hysteresis and the largest change do?",
    "Hysteresis makes the fan wait until a temperature has fallen a few degrees before it slows down, so it does not hunt up and down. The largest change limits how far the speed moves each second, so the fan speeds up and slows down smoothly.",
  ],
  [
    "Why can I not set my graphics card fan?",
    "Akmē sets NVIDIA fans through the NVIDIA driver and older AMD cards through the AMD driver. Radeon RX 7000 cards and newer use a fan curve inside AMD Software that Akmē does not change, so their fans are only shown.",
  ],
  [
    "What does Calibrate do?",
    "It runs the fan at a few fixed speeds for a few seconds each and notes the RPM at each one, so you can see the slowest speed that still turns it. The fan then goes back to its setting.",
  ],
  [
    "Do the settings apply when Windows starts?",
    "Only if you turn on Apply these settings when Akmē starts. It is off by default, so the firmware keeps the fans until you press Apply.",
  ],
];

export const PROCESSES_HELP: HelpItem[] = [
  [
    "What do Trusted, Check and Suspicious mean?",
    "Akmē reads the file's digital signature and where it sits. Trusted: signed by a known publisher and the signature holds. Check: nothing wrong, but nothing proves who made it, such as an unsigned tool. Suspicious: facts that malware often shows together, such as no signature, a temp or AppData folder, or a name copied from Windows. Pending means the signature is still being checked. It is a hint, not a virus scan.",
  ],
  [
    "Why are some programs missing a path, a user or disk use?",
    "Windows hides those details for programs that run as administrator, as a service or as another user. Restart Akmē as administrator to read them.",
  ],
  [
    "Why do the figures differ a little from Task Manager?",
    "Akmē adds up every copy of the same file into one line, and shows the private working set: memory only that program uses. Task Manager splits copies by app and window. The figures are read every 2 seconds, only while this page is open.",
  ],
  [
    "What does End process do?",
    "It stops every copy of that program at once, like End task. Unsaved work in it is lost. Parts Windows cannot live without are refused, and Akmē checks that each process still runs the same file before it ends it.",
  ],
  [
    "Can I turn off a program in Starts with Windows here?",
    "Not yet: the list is read only. Turn an entry on or off in Task Manager, Startup apps, or in Settings > Apps > Startup.",
  ],
];

export const UNINSTALL_HELP: HelpItem[] = [
  [
    "What happens when I uninstall a program here?",
    "Akmē runs the program's own uninstaller and waits until it has closed. Then it looks for what the program left behind: folders, settings in the registry and Start menu shortcuts. You see the list and tick what goes. Nothing is deleted without your tick.",
  ],
  [
    "How does Akmē decide what is a leftover?",
    "Only folders and registry keys named after the program, or after its publisher when they hold nothing else, inside Program Files, ProgramData, AppData and the Start menu. Folders of Windows, Microsoft, Common Files and other shared places are never offered, and neither is a folder another installed program still uses.",
  ],
  [
    "What is Force remove?",
    "It skips the program's uninstaller and goes straight to the leftover search. Use it when the uninstaller is missing or broken. The program's files may still be in use, so close it first.",
  ],
  [
    "Why does it say administrator is needed?",
    "Programs installed for every account live in Program Files and in the machine part of the registry, which only an administrator can change. Restart Akmē as administrator: Windows asks for permission, then Akmē opens again on this page. Programs installed for your account alone do not need it.",
  ],
  [
    "Should I make a restore point?",
    "It is a good idea before you remove drivers, antivirus or other programs that change Windows. It needs administrator, and Windows makes at most one a day.",
  ],
  [
    "What about Microsoft Store apps?",
    "They are removed for your account through Windows itself, then Akmē offers the app's data folder. Apps that are part of Windows are not listed. You can reinstall any of them from the Microsoft Store.",
  ],
];

export const PERF_HELP: HelpItem[] = [
  [
    "Which test should I run?",
    "Quick reads the settings and wiring that cost frames, in about 10 seconds. Standard adds load tests of the processor, memory and graphics card, about 3 minutes. Full adds a memory error test and a 20 minute stress that checks every result, about 30 minutes. Close games and heavy programs first.",
  ],
  [
    "How do I compare two PCs?",
    "Run the same test on both with the same Akmē version, click Export on one, send the file, and click Compare with a report on the other. Differences that matter are marked. Scores only compare between the same Akmē version.",
  ],
  [
    "What do the scores mean?",
    "Fixed work done per second, checked result by result. They are not game frame rates: two identical PCs should score within a few percent. A larger gap points at the part to look at, and the findings say why.",
  ],
  [
    "Why are temperatures or watts missing?",
    "Some sensors need Akmē to run as administrator. Restart it as administrator and run the test again.",
  ],
  [
    "Is the stress test safe?",
    "It loads the PC like a demanding game, no more. A PC that crashes, shows errors or overheats during it has a real problem that games will hit too. Stop it at any time.",
  ],
];

export const CHECKUP_HELP: HelpItem[] = [
  [
    "What does the checkup change?",
    "Nothing. It only reads: Windows settings, the event logs of the last 30 days, Windows Security and the list of devices. Each finding says what to do, and you decide.",
  ],
  [
    "How does it read the PC?",
    "Through WMI, the same source Windows tools use, called directly inside Akmē. It does not start PowerShell for each question, which would take a minute and flash windows, so a checkup takes a few seconds.",
  ],
  [
    "Why are disk wear and power-on hours missing?",
    "Windows only gives the disk health counters to an administrator. Restart Akmē as administrator and run the checkup again. Some disks, often USB ones, never report them.",
  ],
  [
    "Is a Fine result a promise that all is well?",
    "No. The checkup looks at common causes of trouble: a full drive, missing updates, protection turned off, crashes, devices with errors, memory below its speed. It cannot see failing hardware that has not left traces yet.",
  ],
  [
    "What goes into Copy report?",
    "The findings and the inventory as plain text, to paste in a forum or a support chat. It holds your PC model, Windows version and local network addresses, but no documents, accounts or passwords. Read it before you post it.",
  ],
];

export const DISK_HELP: HelpItem[] = [
  [
    "Why do the sizes differ a little from Explorer?",
    "Akmē adds up the size of each file, as Properties does in Explorer. The space a file takes on the drive can be a bit more (the last cluster) or much less (compressed or cloud files not downloaded yet). A file with several hard links, common in the Windows folder, is counted once per link.",
  ],
  [
    "Why are some folders without access?",
    "Windows keeps a few folders for itself or for other accounts, like System Volume Information. Without administrator rights Akmē cannot open them and their size is missing from the totals. Restart as administrator to read most of them.",
  ],
  [
    "Does Delete erase files for good?",
    "No. Delete moves the file or folder to the Recycle Bin after you confirm, and you can put it back from there. The space comes back once you empty the bin. When an item is too big for the bin, Windows asks you before it deletes it for good.",
  ],
  [
    "What should I not delete?",
    "Leave the Windows, Program Files and ProgramData folders alone, and files like pagefile.sys or hiberfil.sys at the root of the drive: Windows needs them. Uninstall programs and games from Settings or their launcher instead of deleting their folders. Your own downloads, videos and old backups are the safe places to look.",
  ],
  [
    "Does Akmē follow shortcuts and linked folders?",
    "No. Folder links and mount points are shown with a link tag but not opened, so a folder is never counted twice. OneDrive and other cloud folders are opened, with the size each file would have once downloaded.",
  ],
  [
    "How fast is a scan?",
    "Akmē reads folders on several threads at once, so a drive with a million files usually takes from a few seconds on an SSD to a minute or two on a hard drive. Stop ends it at any time. The scan stays in memory until you scan again or close Akmē, and nothing is written to disk.",
  ],
];

export const SCAN_HELP: HelpItem[] = [
  [
    "What does Akmē send to VirusTotal, and when?",
    "Nothing until you press a VirusTotal button. Check the hash sends only the file's SHA-256 hash, a fingerprint that does not reveal what is inside. The file itself leaves your PC only when VirusTotal has never seen it, you press Upload the file and then confirm. Each request also carries your key, and nothing else about you.",
  ],
  [
    "Who can see a file I upload?",
    "VirusTotal keeps uploaded files and makes them available to its paying customers, mostly security companies. Never upload documents, saves or anything with your name or passwords in it. A program you downloaded is usually fine.",
  ],
  [
    "Where is my VirusTotal key kept?",
    "In Windows Credential Manager, under Akme/VirusTotal, never in Akmē's settings file. Once saved, the page only knows that a key exists. Remove key deletes it from this PC. A free key allows 4 requests a minute and 500 a day, and Akmē waits on its own when you go faster.",
  ],
  [
    "What does the scan on this PC check?",
    "Akmē reads the file without running it: its size, type and hashes, and for programs the processor it targets, when it was built, the libraries it loads, how random each section looks and who signed it. Then Microsoft Defender scans it without deleting or moving anything.",
  ],
  [
    "Why does Defender say it is not the active antivirus?",
    "When another antivirus is installed, Windows turns Defender's scanner off and it cannot scan files on request. Your other antivirus still protects you, and VirusTotal still works.",
  ],
  [
    "Does a clean result mean the file is safe?",
    "No result can promise that. A new or targeted threat can pass every engine for a few days. Trust a file more when it is signed by the publisher you expect, VirusTotal has known it for a while and no engine flags it.",
  ],
];

export const DISCORD_HELP: HelpItem[] = [
  [
    "Can this get my account banned?",
    "Yes. Discord does not allow apps to act as your account with your token. Akmē goes slowly and acts like the Discord website, but Discord can still limit or ban an account that does this. You take that risk.",
  ],
  [
    "How do I sign in without pasting a token?",
    "Show a QR code and scan it with the Discord app on your phone (Settings, then Scan QR Code), or press Sign in on discord.com: Discord's own page opens in a private window, with your password, two-factor and captcha as usual. Either way Akmē only keeps the token Discord gives back.",
  ],
  [
    "Where is my token kept?",
    "In Windows Credential Manager, under Akme/Discord, protected by your Windows sign-in. It is never in Akmē's settings files, never written to a log, never shown again, and only sent to discord.com.",
  ],
  [
    "Is it safe to give Akmē my token?",
    "Akmē is open source, so you can read what it does with it. Anyone who has your token can use your account: never paste it anywhere you do not trust, and never share it.",
  ],
  [
    "Discord asks for my password or a captcha.",
    "Some changes, like the picture or the name, can ask for one. Akmē cannot answer them and never tries again on its own. Make that change in the Discord app.",
  ],
  [
    "How do I stop using it?",
    "Press Sign out: Akmē forgets the token. Changing your Discord password also makes the old token stop working everywhere.",
  ],
];

export const FRIENDS_HELP: HelpItem[] = [
  [
    "Why is it so slow?",
    "Akmē waits a few seconds between people, a bit more or less each time, and waits longer whenever Discord asks it to slow down. Removing many friends in a burst is what gets accounts flagged. Careful is the safest pace.",
  ],
  [
    "Are people told?",
    "No. Removed friends, declined requests and cancelled requests are not told. They can see you are no longer in their list.",
  ],
  [
    "Can I undo a removal?",
    "No. To be friends again, one of you has to send a new request and the other has to accept it.",
  ],
  [
    "Can I leave servers too?",
    "Yes, under Discord > Servers. Discord does not announce it, but to come back you need a new invite. A server you own cannot be left: give it to someone else or delete it in Discord first.",
  ],
  [
    "Can I mix friends and servers?",
    "Yes. Start removing friends, then pick servers and press Leave: they are added to the same job and go at the same slow pace.",
  ],
  [
    "Can I leave the page?",
    "Yes. The job keeps going in Akmē while you use other pages. Come back to see where it is, pause or stop it.",
  ],
];

export const MESSAGES_HELP: HelpItem[] = [
  [
    "Can deleted messages come back?",
    "No. A deleted message is gone for everyone, for good. Akmē always counts first and asks before it deletes anything.",
  ],
  [
    "Which messages are deleted?",
    "Only the ones you sent, in the conversation or channel you picked, between the dates you set. Other people's messages and system messages like calls and pins stay.",
  ],
  [
    "Can this get my account banned?",
    "Yes. Deleting many messages with your token breaks Discord's rules even when it is slow. Akmē deletes about one message a second or slower, and waits as long as Discord asks when it says to slow down.",
  ],
  [
    "How do I delete in a server?",
    "In Discord, turn on Developer Mode in Settings, Advanced, then right-click the channel, pick Copy Channel ID and paste it under Channel id.",
  ],
  [
    "Some messages failed.",
    "Discord may refuse a few, for example in a channel you can no longer see. Count again later and delete what is left.",
  ],
];

// The Clean page on a Mac.
export const MAC_CLEAN_HELP: HelpItem[] = [
  [
    "What does Akmē delete?",
    "Only files that apps make again by themselves: caches, temporary files, old logs and crash reports in your Library. Your documents, downloads, photos, passwords, browsing history and cookies are never on the list, so you stay signed in everywhere. Apple's own caches are left alone.",
  ],
  [
    "Why does Akmē ask for Full Disk Access?",
    "macOS hides a few folders from every app unless you allow it, among them the Trash and Safari's cache. Without it those lines are missing, the rest works. Open System Settings from the page, turn Akmē on under Full Disk Access, then scan again.",
  ],
  [
    "Why does some space stay after cleaning?",
    "Files used in the last day stay, so an app that is open keeps what it is working with. Close the browser or app marked as open, then clean again to clear more of it.",
  ],
  [
    "Why is my disk still showing System Data or Other?",
    "macOS counts Time Machine snapshots, purgeable space and its own caches there and frees them by itself when space runs low. The Disk space page shows what takes space in your folders, which is what you can act on.",
  ],
  [
    "Why does the space fill up again?",
    "Caches grow back as you use your apps, and that is normal: it is what keeps pages and apps loading fast. Cleaning once a month, or when the disk is nearly full, is plenty.",
  ],
];

// The Disk space page on a Mac.
export const MAC_DISK_HELP: HelpItem[] = [
  [
    "Why do the sizes differ a little from Finder?",
    "Akmē counts the space each file takes on the disk, so a disk image that is mostly empty shows what it really uses. Finder sometimes shows the size the file says it has. A file with several hard links is counted once per link.",
  ],
  [
    "Why are some folders without access?",
    "macOS keeps some folders private: Mail, Messages, Safari and other apps' data. Without Full Disk Access Akmē cannot open them and their size is missing from the totals. Open System Settings from the page, turn Akmē on under Full Disk Access, then scan again.",
  ],
  [
    "Does Delete erase files for good?",
    "No. Delete moves the file or folder to the Trash after you confirm, and you can put it back from there. The space comes back once you empty the Trash.",
  ],
  [
    "What should I not delete?",
    "Leave the System, Library and Applications folders at the top of the disk alone, and the Library folder in your home: apps keep their settings there. Remove apps by moving them from Applications to the Trash. Your own downloads, videos, old backups and iPhone backups are the safe places to look.",
  ],
  [
    "Why is the start disk scanned from /System/Volumes/Data?",
    "Since Catalina a Mac's start disk has two parts: a sealed system part that is the same on every Mac, and a data part that holds your files, apps and settings. Akmē scans the data part, where all the space you can win back is.",
  ],
  [
    "Does Akmē follow links and other disks?",
    "No. Links and folders that belong to another disk are shown with a link tag but not opened, so nothing is counted twice.",
  ],
];

/** The questions for a page: its own, or the general ones. */
export function helpFor(page: string, platform?: string): HelpItem[] {
  if (platform === "macos" && page === "clean") return MAC_CLEAN_HELP;
  if (platform === "macos" && page === "disk") return MAC_DISK_HELP;
  switch (page) {
    case "zoom":
      return ZOOM_HELP;
    case "autoclicker":
      return AUTOCLICKER_HELP;
    case "shredder":
      return SHREDDER_HELP;
    case "borderless":
      return BORDERLESS_HELP;
    case "clean":
      return CLEAN_HELP;
    case "games":
      return GAMES_HELP;
    case "debloat":
      return DEBLOAT_HELP;
    case "cursor":
      return CURSOR_HELP;
    case "hardware":
      return HARDWARE_HELP;
    case "fans":
      return FANS_HELP;
    case "processes":
      return PROCESSES_HELP;
    case "checkup":
      return CHECKUP_HELP;
    case "perf":
      return PERF_HELP;
    case "scan":
      return SCAN_HELP;
    case "uninstall":
      return UNINSTALL_HELP;
    case "disk":
      return DISK_HELP;
    case "discord":
      return DISCORD_HELP;
    case "servers":
    case "friends":
      return FRIENDS_HELP;
    case "messages":
      return MESSAGES_HELP;
    default:
      return HELP;
  }
}

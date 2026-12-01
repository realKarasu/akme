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

export const DISCORD_HELP: HelpItem[] = [
  [
    "Can this get my account banned?",
    "Yes. Discord does not allow apps to act as your account with your token. Akmē goes slowly and acts like the Discord website, but Discord can still limit or ban an account that does this. You take that risk.",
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

/** The questions for a page: its own, or the general ones. */
export function helpFor(page: string): HelpItem[] {
  switch (page) {
    case "zoom":
      return ZOOM_HELP;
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
    case "discord":
      return DISCORD_HELP;
    case "friends":
      return FRIENDS_HELP;
    case "messages":
      return MESSAGES_HELP;
    default:
      return HELP;
  }
}

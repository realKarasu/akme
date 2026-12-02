# PawnIO modules

The hardware page reads processor temperatures and voltages, and the fans page reads and
sets motherboard fans, through the PawnIO driver
(https://pawnio.eu). Akmē ships the official installer (`PawnIO_setup.exe` 2.2.0, unmodified, as
its license allows) and runs it silently when the driver is missing: at an elevated start when
the "Install PawnIO when missing" setting is on, or from the Install PawnIO button.

Akmē ships three of its signed modules and the installer, copied here by `npm run fetch:pawnio`
(`scripts/fetch-pawnio.mjs`). The script downloads PawnIO.Modules 0.2.12 from GitHub and
checks every file against the SHA-256 written in it. The files are not kept in git.

| File | What it reads |
| --- | --- |
| `AMDFamily17.bin` | AMD Ryzen (Zen 1 to Zen 5): temperatures, core voltages, package power |
| `IntelMSR.bin` | Intel Core: temperatures, core voltages, package power |
| `LpcIO.bin` | The motherboard's Super I/O chip (ITE, Nuvoton): temperatures, fan speeds and fan duty, for the fans page |
| `COPYING` | The modules' licence (LGPL 2.1) |
| `PawnIO_setup.exe` | The driver's installer, from PawnIO.Setup 2.2.0, checked again by SHA-256 before Akmē runs it |

Without these files Akmē still builds and the page works. Only the processor sensors and the
motherboard fans are missing, and the pages say so.

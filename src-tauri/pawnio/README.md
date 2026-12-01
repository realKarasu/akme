# PawnIO modules

The hardware page reads processor temperatures and voltages through the PawnIO driver
(https://pawnio.eu). Akmē never installs the driver: the user does, from its site.

Akmē ships two of its signed modules, copied here by `npm run fetch:pawnio`
(`scripts/fetch-pawnio.mjs`). The script downloads PawnIO.Modules 0.2.12 from GitHub and
checks every file against the SHA-256 written in it. The files are not kept in git.

| File | What it reads |
| --- | --- |
| `AMDFamily17.bin` | AMD Ryzen (Zen 1 to Zen 5): temperatures, core voltages, package power |
| `IntelMSR.bin` | Intel Core: temperatures, core voltages, package power |
| `COPYING` | The modules' licence (LGPL 2.1) |

Without these files Akmē still builds and the page works. Only the processor sensors are
missing, and the page says so.

// Downloads the PawnIO modules the hardware and fans pages use, and the PawnIO installer Akmē
// runs when the driver is missing, checks every file against the SHA-256 below, and copies
// them to src-tauri/pawnio/. Run before building a release:
//   npm run fetch:pawnio
// The files are not kept in git. Without them Akmē builds, only processor sensors, motherboard fans and the PawnIO install are missing.

import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { inflateRawSync } from "node:zlib";

const RELEASE = "0.2.12";
const URL = `https://github.com/namazso/PawnIO.Modules/releases/download/${RELEASE}/release_0_2_12.zip`;
const ZIP_SHA256 = "09698897ce19b92f1043a2e322cfcf0b1fe823e0b576971b178a65244fb0af9d";
const FILES = {
  "AMDFamily17.bin": "dae74615761b78bdf064dfb3e136252ddcc6fc727d88f14738d0e5800d427a91",
  "IntelMSR.bin": "30a5a302283de1e080dfee99e686eca91d7e53e911095cb91a320fb961f1ce12",
  "LpcIO.bin": "b3896a1cab0d808fca31fe2ebcae045d59dac690da87b17c858bb8da357eb45e",
  COPYING: "1e7e6bae5a5bde32f1ae5a7c37a082d1ab03cf89354f7f936ac40be9e39a6531",
};

// The official installer, unmodified (its license allows redistributing it as is).
const SETUP_URL = "https://github.com/namazso/PawnIO.Setup/releases/download/2.2.0/PawnIO_setup.exe";
const SETUP_SHA256 = "1f519a22e47187f70a1379a48ca604981c4fcf694f4e65b734aaa74a9fba3032";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const out = join(root, "src-tauri", "pawnio");
const sha256 = (buf) => createHash("sha256").update(buf).digest("hex");

/** The files of a zip, read from its central directory. Only stored and deflated entries. */
function unzip(zip) {
  let end = zip.length - 22;
  while (end >= 0 && zip.readUInt32LE(end) !== 0x06054b50) end--;
  if (end < 0) throw new Error("Not a zip file.");
  const count = zip.readUInt16LE(end + 10);
  let at = zip.readUInt32LE(end + 16);
  const files = new Map();
  for (let i = 0; i < count; i++) {
    if (zip.readUInt32LE(at) !== 0x02014b50) throw new Error("Broken zip directory.");
    const method = zip.readUInt16LE(at + 10);
    const packed = zip.readUInt32LE(at + 20);
    const size = zip.readUInt32LE(at + 24);
    const nameLen = zip.readUInt16LE(at + 28);
    const extraLen = zip.readUInt16LE(at + 30);
    const commentLen = zip.readUInt16LE(at + 32);
    const local = zip.readUInt32LE(at + 42);
    const name = zip.toString("utf8", at + 46, at + 46 + nameLen);
    const dataAt = local + 30 + zip.readUInt16LE(local + 26) + zip.readUInt16LE(local + 28);
    const data = zip.subarray(dataAt, dataAt + packed);
    if (method === 0) files.set(name, data);
    else if (method === 8) files.set(name, inflateRawSync(data).subarray(0, size));
    at += 46 + nameLen + extraLen + commentLen;
  }
  return files;
}

async function download(url) {
  const res = await fetch(url, { headers: { "User-Agent": "Akme" } });
  if (!res.ok) throw new Error(`Download failed: ${res.status} ${res.statusText}`);
  return Buffer.from(await res.arrayBuffer());
}

const zip = await download(URL);
if (sha256(zip) !== ZIP_SHA256) throw new Error("The downloaded zip does not match the expected SHA-256. Nothing was written.");

const files = unzip(zip);
const picked = {};
for (const [file, hash] of Object.entries(FILES)) {
  const entry = [...files.keys()].find((n) => n === file || n.endsWith(`/${file}`));
  if (!entry) throw new Error(`${file} is missing from the zip.`);
  const data = files.get(entry);
  if (sha256(data) !== hash) throw new Error(`${file} does not match the expected SHA-256. Nothing was written.`);
  picked[file] = data;
}

const setup = await download(SETUP_URL);
if (sha256(setup) !== SETUP_SHA256) throw new Error("PawnIO_setup.exe does not match the expected SHA-256. Nothing was written.");
picked["PawnIO_setup.exe"] = setup;

mkdirSync(out, { recursive: true });
for (const [file, data] of Object.entries(picked)) {
  writeFileSync(join(out, file), data);
  console.log(`${file}  ${data.length} bytes  ok`);
}
console.log(`PawnIO modules ${RELEASE} are in src-tauri/pawnio.`);

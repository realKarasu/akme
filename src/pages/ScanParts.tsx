// The pieces of the Virus scan page that only show results.
import { useState } from "react";
import type { DefenderResult, FileReport, ScanHistoryEntry, VtReport, VtStats } from "../types";
import { fileSize } from "../lib/format";
import { Chip } from "../components/ui";

type Tone = "plain" | "good" | "bad" | "warn" | "accent";

export function day(unix: number | null): string {
  if (!unix) return "Unknown";
  return new Date(unix * 1000).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" });
}

/** A PE link time, unless it is clearly a build hash rather than a date. */
function linkTime(unix: number): string {
  const year = new Date(unix * 1000).getUTCFullYear();
  if (!unix || year < 1992 || unix * 1000 > Date.now() + 86400000) return "Not a date (often a reproducible build)";
  return day(unix);
}

function entropyText(e: number | null): string {
  if (e === null) return "Not read";
  return `${e.toFixed(2)} of 8`;
}

function Fact({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="scan-fact">
      <span className="muted small">{label}</span>
      <span>{children}</span>
    </div>
  );
}

function Hash({ label, value }: { label: string; value: string }) {
  const [copied, setCopied] = useState(false);
  const copy = () => {
    navigator.clipboard
      ?.writeText(value)
      .then(() => {
        setCopied(true);
        window.setTimeout(() => setCopied(false), 1500);
      })
      .catch(() => {});
  };
  return (
    <div className="scan-hash">
      <span className="muted small">{label}</span>
      <code>{value}</code>
      <button type="button" className="btn small ghost" onClick={copy}>
        {copied ? "Copied" : "Copy"}
      </button>
    </div>
  );
}

export function signatureText(r: FileReport): { text: string; tone: Tone } {
  const s = r.signature;
  if (!s) return { text: "Not checked", tone: "plain" };
  if (s.status === "valid") return { text: `Signed by ${s.signer ?? "an unnamed publisher"}${s.catalog ? " (Windows catalog)" : ""}`, tone: "good" };
  if (s.status === "invalid") return { text: s.note ?? "The signature is not valid.", tone: "bad" };
  return { text: "Not signed", tone: "warn" };
}

export function FileFacts({ report }: { report: FileReport }) {
  const sig = signatureText(report);
  const pe = report.pe;
  const [imports, setImports] = useState(false);
  return (
    <>
      <div className="scan-facts">
        <Fact label="Size">{fileSize(report.size)}</Fact>
        <Fact label="Type">{report.kind}</Fact>
        <Fact label="Entropy">{entropyText(report.entropy)}</Fact>
        <Fact label="Signature">
          <Chip tone={sig.tone}>{sig.text}</Chip>
        </Fact>
      </div>
      <div className="scan-hashes">
        <Hash label="SHA-256" value={report.sha256} />
        <Hash label="SHA-1" value={report.sha1} />
        <Hash label="MD5" value={report.md5} />
      </div>
      {pe && (
        <div className="scan-pe">
          <div className="scan-facts">
            <Fact label="Kind">
              {pe.driver ? "Driver" : pe.dll ? "Library (DLL)" : "Program"}, {pe.machine}, {pe.bits}-bit{pe.dotnet ? ", .NET" : ""}
            </Fact>
            <Fact label="Runs as">{pe.subsystem}</Fact>
            <Fact label="Built">{linkTime(pe.timestamp)}</Fact>
            <Fact label="Imports">
              {pe.importFunctions} functions from {pe.importDlls.length} libraries
            </Fact>
          </div>
          {pe.packed && <p className="note warn">{pe.packed} Packing hides the code. Some real programs do it, and so does most malware.</p>}
          <table className="scan-table">
            <thead>
              <tr>
                <th>Section</th>
                <th>Size in file</th>
                <th>Entropy</th>
                <th>Can</th>
              </tr>
            </thead>
            <tbody>
              {pe.sections.map((s, i) => (
                <tr key={`${s.name}-${i}`}>
                  <td>
                    <code>{s.name || "(no name)"}</code>
                  </td>
                  <td>{fileSize(s.rawSize)}</td>
                  <td className={s.entropy !== null && s.entropy > 7.2 ? "scan-high" : ""}>{entropyText(s.entropy)}</td>
                  <td className="muted">{[s.executable && "run", s.writable && "write"].filter(Boolean).join(", ") || "read"}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {pe.importDlls.length > 0 && (
            <div className="scan-imports">
              <button type="button" className="btn small ghost" onClick={() => setImports(!imports)}>
                {imports ? "Hide the libraries" : `Show the ${pe.importDlls.length} libraries it loads`}
              </button>
              {imports && (
                <div className="scan-chips">
                  {pe.importDlls.map((d) => (
                    <code key={d}>{d}</code>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </>
  );
}

const DEFENDER: Record<DefenderResult["state"], { text: string; tone: Tone }> = {
  clean: { text: "No threat found", tone: "good" },
  threat: { text: "Threat found", tone: "bad" },
  notActive: { text: "Not the active antivirus", tone: "plain" },
  missing: { text: "Not installed", tone: "plain" },
  failed: { text: "No answer", tone: "warn" },
};

export function DefenderLine({ result, busy }: { result: DefenderResult | null; busy: boolean }) {
  if (busy) return <p className="muted small">Microsoft Defender is scanning the file. This takes a few seconds, more for big archives.</p>;
  if (!result) return null;
  const d = DEFENDER[result.state];
  return (
    <div className="scan-defender">
      <Chip tone={d.tone}>{d.text}</Chip>
      {result.threats.length > 0 && <span>{result.threats.join(", ")}</span>}
      {result.detail && <span className="muted small">{result.detail}</span>}
      {result.state === "threat" && <span className="muted small">Akmē only looked: Defender did not delete or move the file.</span>}
    </div>
  );
}

export function vtTone(s: VtStats): Tone {
  if (s.malicious >= 3) return "bad";
  if (s.malicious > 0 || s.suspicious > 0) return "warn";
  return "good";
}

const ORDER = ["malicious", "suspicious", "undetected", "harmless"];
const rank = (category: string) => {
  const i = ORDER.indexOf(category);
  return i < 0 ? ORDER.length : i;
};

export function VtResult({ report, onOpen }: { report: VtReport; onOpen: () => void }) {
  const [all, setAll] = useState(false);
  const s = report.stats;
  const total = s.malicious + s.suspicious + s.harmless + s.undetected;
  const flagged = report.engines.filter((e) => e.category === "malicious" || e.category === "suspicious");
  const shown = all ? [...report.engines].sort((a, b) => rank(a.category) - rank(b.category)) : flagged;
  return (
    <div className="scan-vt">
      <div className="scan-vt-head">
        <div className={`scan-score ${vtTone(s)}`}>
          <strong>{s.malicious}</strong>
          <span className="muted small">of {total} engines flag it</span>
        </div>
        <div className="scan-facts">
          <Fact label="Suspicious">{s.suspicious}</Fact>
          <Fact label="Threat name">{report.threatLabel ?? "None"}</Fact>
          <Fact label="First seen">{day(report.firstSeen)}</Fact>
          <Fact label="Last analysis">{day(report.lastAnalysis)}</Fact>
        </div>
      </div>
      <div className="scan-row">
        <button type="button" className="btn small" onClick={onOpen}>
          Open the full report on VirusTotal
        </button>
        <button type="button" className="btn small ghost" onClick={() => setAll(!all)}>
          {all ? "Only engines that flag it" : `Show all ${report.engines.length} engines`}
        </button>
      </div>
      {shown.length > 0 ? (
        <ul className="scan-engines">
          {shown.map((e) => (
            <li key={e.name} className={e.category}>
              <span>{e.name}</span>
              <span className="muted small">{e.result ?? e.category.replace("-", " ")}</span>
            </li>
          ))}
        </ul>
      ) : (
        <p className="muted small">No engine flags this file.</p>
      )}
    </div>
  );
}

const VERDICT: Record<ScanHistoryEntry["verdict"], { text: string; tone: Tone }> = {
  clean: { text: "Clean", tone: "good" },
  threat: { text: "Threat", tone: "bad" },
  malicious: { text: "Malicious", tone: "bad" },
  suspicious: { text: "Suspicious", tone: "warn" },
  unknown: { text: "No verdict", tone: "plain" },
};

export function HistoryList({ entries, onOpen }: { entries: ScanHistoryEntry[]; onOpen: (sha256: string) => void }) {
  if (!entries.length) return <p className="muted small">Files you scan show up here, up to the last 20.</p>;
  return (
    <ul className="scan-history">
      {entries.map((h) => {
        const v = VERDICT[h.verdict] ?? VERDICT.unknown;
        return (
          <li key={h.sha256}>
            <Chip tone={v.tone}>{v.text}</Chip>
            <span className="scan-history-name" title={h.sha256}>
              {h.name || h.sha256.slice(0, 16)}
            </span>
            <span className="muted small">
              {h.vt ? `${h.vt.malicious} engines` : "Defender only"}, {day(h.date)}
            </span>
            {h.vt && (
              <button type="button" className="btn small ghost" onClick={() => onOpen(h.sha256)}>
                Report
              </button>
            )}
          </li>
        );
      })}
    </ul>
  );
}

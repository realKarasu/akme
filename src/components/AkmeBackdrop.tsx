/** Black with a few curves of light in the colour picked, drawn in SVG so it stays sharp at any size. */
export function AkmeBackdrop() {
  return (
    <div className="akme-backdrop" aria-hidden="true">
      <svg viewBox="0 0 1600 900" preserveAspectRatio="xMidYMid slice">
        <defs>
          <linearGradient id="akme-line" x1="0" y1="0" x2="1" y2="0">
            <stop offset="0" style={{ stopColor: "var(--ak-deep)", stopOpacity: 0 }} />
            <stop offset="0.45" style={{ stopColor: "var(--ak-mid)" }} />
            <stop offset="0.7" style={{ stopColor: "var(--ak-hi)" }} />
            <stop offset="1" style={{ stopColor: "var(--ak-deep)", stopOpacity: 0 }} />
          </linearGradient>
          <filter id="akme-glow" x="-20%" y="-20%" width="140%" height="140%">
            <feGaussianBlur stdDeviation="14" />
          </filter>
          <filter id="akme-soft" x="-20%" y="-20%" width="140%" height="140%">
            <feGaussianBlur stdDeviation="2" />
          </filter>
        </defs>
        <g fill="none" stroke="url(#akme-line)" strokeLinecap="round">
          <g filter="url(#akme-glow)" opacity="0.55">
            <path d="M-100 760 C 380 700, 760 420, 1700 120" strokeWidth="26" />
            <path d="M-100 860 C 520 820, 980 560, 1700 360" strokeWidth="16" />
          </g>
          <g filter="url(#akme-soft)" opacity="0.9">
            <path d="M-100 760 C 380 700, 760 420, 1700 120" strokeWidth="2.5" />
            <path d="M-100 860 C 520 820, 980 560, 1700 360" strokeWidth="1.5" opacity="0.7" />
            <path d="M200 960 C 700 760, 1100 520, 1700 470" strokeWidth="1" opacity="0.45" />
          </g>
        </g>
      </svg>
    </div>
  );
}

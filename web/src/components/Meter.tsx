import "./meter.css";

export interface MeterProps {
  /** What is measured, for a reader who cannot see the bar. */
  label: string;
  value: number;
  max: number;
}

// spec: REQ-WEB-0015
/** How much of a whole there is, as a bar and as words. A bar that is full is marked. */
export function Meter({ label, value, max }: MeterProps) {
  const share = max === 0 ? 100 : Math.min(100, Math.floor((value * 100) / max));
  return (
    <div data-ui="meter" data-state={value >= max ? "full" : "partial"}>
      <span data-part="label">{label}</span>
      <div data-part="track" role="meter" aria-label={label} aria-valuemin={0} aria-valuemax={max} aria-valuenow={value}>
        <div data-part="fill" style={{ width: `${share}%` }} />
      </div>
      <span data-part="value">
        {value} / {max}
      </span>
    </div>
  );
}

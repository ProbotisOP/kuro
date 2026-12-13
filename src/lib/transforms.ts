export interface SmartAction {
  label: string;
  result: string;
}

export function getSmartAction(content: string, kind: string): SmartAction | null {
  const t = content.trim();
  if (kind === 'jwt') {
    try {
      const part = t.split('.')[1];
      const pad = part.replace(/-/g, '+').replace(/_/g, '/');
      const json = JSON.parse(atob(pad + '='.repeat((4 - (pad.length % 4)) % 4)));
      return { label: 'Decode JWT', result: JSON.stringify(json, null, 2) };
    } catch {
      return null;
    }
  }
  if (kind === 'timestamp') {
    const n = Number(t);
    if (!Number.isNaN(n)) {
      const ms = t.length === 10 ? n * 1000 : n;
      const d = new Date(ms);
      if (!Number.isNaN(d.getTime())) {
        return { label: 'Local Time', result: d.toLocaleString() };
      }
    }
  }
  if (kind === 'json') {
    try {
      const parsed = JSON.parse(t);
      return { label: 'Format JSON', result: JSON.stringify(parsed, null, 2) };
    } catch {
      return null;
    }
  }
  if (kind === 'url') {
    try {
      const u = new URL(t);
      let stripped = false;
      for (const k of [...u.searchParams.keys()]) {
        if (/^(utm_|fbclid|gclid|si|igsh|ref|mc_cid|mc_eid)/i.test(k)) {
          u.searchParams.delete(k);
          stripped = true;
        }
      }
      if (stripped) {
        return { label: 'Clean URL', result: u.toString() };
      }
    } catch {
      return null;
    }
  }
  return null;
}

export function evalQuickCalc(expr: string): string | null {
  const s = expr.trim();
  if (!s || !/^[0-9+\-*/().%\s^]+$/.test(s)) return null;
  try {
    const js = s.replace(/\^/g, '**');
    const val = Function(`"use strict"; return (${js});`)();
    if (typeof val === 'number' && Number.isFinite(val)) {
      return Number.isInteger(val) ? val.toLocaleString() : Number(val.toFixed(4)).toString();
    }
  } catch {
    return null;
  }
  return null;
}

export function fmtTime(secs: number): string {
  const s = Math.max(0, Math.floor(secs));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${m}:${r.toString().padStart(2, '0')}`;
}

export function fmtAgo(unixSecs: number): string {
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - unixSecs);
  if (diff < 60) return 'just now';
  if (diff < 3600) return `${Math.floor(diff / 60)} min ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
  return `${Math.floor(diff / 86400)}d ago`;
}

export function extractOtpCode(text: string): string | null {
  const m = text.match(/(?:code|otp|pin|verification|passcode|token)[^0-9]{0,16}(\d{4,8})\b/i)
    || text.match(/\b(\d{6})\b/);
  return m ? m[1] : null;
}

export function extractFirstUrl(text: string): string | null {
  const m = text.match(/https?:\/\/[^\s<>")]+/i);
  return m ? m[0] : null;
}

export function fmtBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

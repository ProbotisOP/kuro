"""Procedural Dark Tech Keynote soundtrack & frame-locked foley for Kuro Launch Trailer."""
import json
import os
import sys
from pathlib import Path
import numpy as np
import soundfile as sf

LIB = Path(os.environ.get("LIB", r"C:\Users\satna\lemo-opuscar"))
sys.path.insert(0, str(LIB / "core" / "audio"))
import sfx  # noqa: E402

HERE = Path(__file__).resolve().parent
OUT = HERE / "out"
OUT.mkdir(parents=True, exist_ok=True)

SR = sfx.SR
DUR = 38.0
BEAT = 0.5  # 120 BPM
N = int(round(DUR * SR))

CUES = [
    {"t0": 0.4, "t1": 3.4, "text": "Most desktop utilities embed an entire browser."},
    {"t0": 4.0, "t1": 8.6, "text": "Eight background processes. Over 600 MB of RAM."},
    {"t0": 11.6, "t1": 13.8, "text": "Meet Kuro. Compiled straight to Direct2D."},
    {"t0": 21.2, "t1": 24.1, "text": "Wakes on hover. Pulses with your audio."},
    {"t0": 24.6, "t1": 27.7, "text": "Real-time Wi-Fi, privacy, and download pulses."},
    {"t0": 28.1, "t1": 31.6, "text": "Storage Radar, privacy audit, and 1-click layouts."},
]
(OUT / "cues.json").write_text(json.dumps(CUES, indent=2), encoding="utf-8")


def midi_hz(m):
    return 440.0 * (2.0 ** ((m - 69.0) / 12.0))


def marimba(freq, dur=0.45, vel=0.8, bright=1.0):
    tt = sfx.t_(dur)
    # Classic wooden/glassy bar partials (1x, 4x, 9.2x)
    x = (
        np.sin(2 * np.pi * freq * tt) * np.exp(-tt / (0.14 * dur + 0.09))
        + 0.28 * bright * np.sin(2 * np.pi * freq * 4.0 * tt) * np.exp(-tt / 0.032)
        + 0.09 * bright * np.sin(2 * np.pi * freq * 9.2 * tt) * np.exp(-tt / 0.014)
    )
    mallet = sfx.bp(sfx.noise(min(0.025, dur)), 1200, 4200) * np.exp(-sfx.t_(min(0.025, dur)) / 0.004)
    x[: len(mallet)] += mallet * 0.22 * bright
    att = np.minimum(1.0, tt / 0.003)
    return sfx.norm(x * att) * vel


def glass_vibe(freq, dur=1.2, vel=0.7):
    tt = sfx.t_(dur)
    vib = 1.0 + 0.003 * np.sin(2 * np.pi * 5.2 * tt)
    ph = 2 * np.pi * np.cumsum(freq * vib) / SR
    x = (
        np.sin(ph) * np.exp(-tt / (dur * 0.45))
        + 0.32 * np.sin(ph * 2.0) * np.exp(-tt / (dur * 0.22))
        + 0.14 * np.sin(ph * 3.98) * np.exp(-tt / (dur * 0.10))
    )
    att = np.minimum(1.0, tt / 0.006)
    return sfx.norm(x * att) * vel


def sub_pulse(freq, dur=0.42, vel=0.75):
    tt = sfx.t_(dur)
    # Fundamental + gentle 2nd & 3rd harmonics so laptop speakers hear it cleanly
    x = (
        np.sin(2 * np.pi * freq * tt)
        + 0.24 * np.sin(2 * np.pi * freq * 2.0 * tt)
        + 0.08 * np.sin(2 * np.pi * freq * 3.0 * tt)
    )
    env = np.minimum(1.0, tt / 0.008) * np.exp(-tt / (dur * 0.48))
    return sfx.norm(x * env) * vel


def soft_kick(vel=0.7):
    d = 0.22
    tt = sfx.t_(d)
    f = 48.0 + 95.0 * np.exp(-tt / 0.028)
    body = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-tt / 0.065)
    click = sfx.hp(sfx.noise(0.015), 2400) * np.exp(-sfx.t_(0.015) / 0.003) * 0.25
    body[: len(click)] += click
    return sfx.norm(body) * vel


def shaker_tick(vel=0.22):
    d = 0.055
    tt = sfx.t_(d)
    x = sfx.bp(sfx.noise(d), 5500, 11000) * np.minimum(1.0, tt / 0.004) * np.exp(-tt / 0.014)
    return sfx.norm(x) * vel


def warm_pad(midis, dur, vel=0.26, fade_in=0.5, fade_out=0.9):
    tt = sfx.t_(dur)
    out = np.zeros_like(tt)
    for idx, m in enumerate(midis):
        f = midi_hz(m)
        det = 1.0 + (idx - len(midis) / 2) * 0.0014
        out += np.sin(2 * np.pi * f * det * tt) * 0.6
        out += np.sin(2 * np.pi * f * 2.0 * tt + idx) * 0.16
    env = np.minimum(1.0, tt / max(0.01, fade_in)) * np.minimum(1.0, (dur - tt) / max(0.01, fade_out))
    return sfx.norm(sfx.lp(out, 2400)) * env * vel


def glass_shimmer(dur=0.6, vel=0.5, ascend=True):
    tt = sfx.t_(dur)
    freqs = [1174.66, 1318.51, 1760.0, 2349.32, 2637.02]  # D6 E6 A6 D7 E7
    x = np.zeros_like(tt)
    for i, f in enumerate(freqs):
        glide = np.linspace(0.92, 1.04, len(tt)) if ascend else np.linspace(1.02, 0.96, len(tt))
        x += np.sin(2 * np.pi * np.cumsum(f * glide) / SR + i) * (0.45 / (i + 1))
    air = sfx.bp(sfx.noise(dur), 3200, 8800) * 0.18
    env = (np.sin(np.pi * tt / dur) ** 1.6) if ascend else np.exp(-tt / (dur * 0.45))
    return sfx.norm((x + air) * env) * vel


def blade_impact():
    d = 1.15
    tt = sfx.t_(d)
    # Surgical felt mallet + 68->38 Hz sub drop + crystalline D6 harmonic
    f_sub = 38.0 + 34.0 * np.exp(-tt / 0.11)
    sub = np.sin(2 * np.pi * np.cumsum(f_sub) / SR) * np.exp(-tt / 0.28)
    mallet = sfx.lp(sfx.noise(0.06), 1400) * np.exp(-sfx.t_(0.06) / 0.012)
    chime = (
        0.55 * np.sin(2 * np.pi * midi_hz(74) * tt) * np.exp(-tt / 0.55)
        + 0.35 * np.sin(2 * np.pi * midi_hz(81) * tt) * np.exp(-tt / 0.42)
        + 0.25 * np.sin(2 * np.pi * midi_hz(88) * tt) * np.exp(-tt / 0.30)
    )
    out = sub * 0.95 + chime * 0.55
    out[: len(mallet)] += mallet * 0.6
    return sfx.norm(out)


def glass_tap(midi=74, vel=0.55):
    d = 0.24
    tt = sfx.t_(d)
    f = midi_hz(midi)
    x = (
        np.sin(2 * np.pi * f * tt) * np.exp(-tt / 0.065)
        + 0.4 * np.sin(2 * np.pi * f * 2.76 * tt) * np.exp(-tt / 0.024)
    )
    tr = sfx.hp(sfx.noise(0.01), 3000) * np.exp(-sfx.t_(0.01) / 0.002) * 0.25
    x[: len(tr)] += tr
    return sfx.norm(x) * vel


def main():
    events_path = HERE / "events.json"
    ev = json.loads(events_path.read_text(encoding="utf-8")).get("ev", []) if events_path.exists() else []

    music = np.zeros((N, 2), dtype=np.float64)
    foley = np.zeros((N, 2), dtype=np.float64)
    amb = np.zeros((N, 2), dtype=np.float64)

    # ─── 1. Ambience: rising fan + faint coil whine ONLY during Bloat Storm (0..10s) ───
    storm_d = 9.98
    tt_s = sfx.t_(storm_d)
    pressure = np.clip((tt_s - 1.8) / 8.0, 0.0, 1.0) ** 1.4
    fan = sfx.bp(sfx.brown(storm_d), 140, 520) * (0.04 + 0.14 * pressure)
    whine = np.sin(2 * np.pi * (4600 + 950 * pressure) * tt_s) * (0.018 * (pressure ** 2))
    sfx.add(amb, fan + whine, 0.0, gain=0.45, pan=0.0)

    # ─── 2. Score (120 BPM, D Dorian: D4=62, E4=64, F4=65, G4=67, A4=69, C5=72, D5=74, E5=76, A5=81) ───
    # Act 1 (0.0–10.0s): Detuned phasing bloat pulse accelerating from 8ths to 16ths
    pat1 = [62, 65, 69, 64, 67, 62, 72, 69]
    t = 0.0
    step_i = 0
    while t < 9.92:
        # Voice A (on grid)
        m = pat1[step_i % len(pat1)]
        det = 1.0 + (0.012 if t > 4.0 else 0.0) * np.sin(step_i * 1.7)
        sfx.add(music, marimba(midi_hz(m) * det, 0.28, vel=0.35 + 0.25 * (t / 10.0), bright=0.9), t, gain=0.55, pan=-0.22)
        # Voice B phasing slightly faster after 3.0s
        if t >= 3.0:
            t_b = t - 0.03 * ((t - 3.0) / 7.0)
            m2 = pat1[(step_i + 2) % len(pat1)] + (1 if t > 7.0 and step_i % 3 == 0 else 0)
            sfx.add(music, marimba(midi_hz(m2) * 1.018, 0.22, vel=0.38, bright=1.25), t_b, gain=0.46, pan=0.28)
        # Accelerating sub tension pulse
        if step_i % 2 == 0:
            sfx.add(music, sub_pulse(midi_hz(38), 0.32, vel=0.55), t, gain=0.48, pan=0.0)
        dt_step = 0.25 if t < 6.0 else 0.125
        t += dt_step
        step_i += 1

    # 10.00–10.75s: ABSOLUTE DIGITAL ZERO SILENCE (enforced explicitly at mixdown!)

    # Act 2->3 Turn (11.0s): Warm crystalline Dmin9 chord blossoms + carries across into Numbers (L-cut!)
    sfx.add(music, warm_pad([50, 57, 62, 65, 69, 76], dur=7.8, vel=0.32, fade_in=0.22, fade_out=1.2), 11.15, gain=0.72, pan=0.0)
    for k, m in enumerate([62, 65, 69, 72, 76, 81]):
        sfx.add(music, glass_vibe(midi_hz(m), dur=2.2, vel=0.42), 11.2 + k * 0.055, gain=0.45, pan=(k - 2.5) * 0.22)

    # Act 3 (14.0–20.9s): Clean crystalline keynote ostinato under the 3 Giant Numbers
    ost = [62, 69, 74, 76, 72, 69, 65, 69]
    for i in range(28):
        tn = 14.0 + i * 0.25
        if tn >= 20.9:
            break
        m = ost[i % len(ost)]
        sfx.add(music, marimba(midi_hz(m), 0.36, vel=0.58, bright=1.0), tn, gain=0.55, pan=(-0.25 if i % 2 == 0 else 0.25))
        if i % 2 == 0:
            bass_m = 38 if (i // 8) % 2 == 0 else 36  # D2 / C2
            sfx.add(music, sub_pulse(midi_hz(bass_m), 0.42, vel=0.72), tn, gain=0.55, pan=0.0)

    # Act 4–6 (20.9–31.9s): Full additive modern tech groove (120 BPM)
    chords = [
        (20.9, 3.8, [50, 57, 65, 69, 76], 38),  # Dm9
        (24.7, 3.2, [48, 55, 64, 67, 74], 36),  # Cmaj9
        (27.9, 4.0, [53, 57, 64, 69, 74], 41),  # Fmaj13
    ]
    for c_t0, c_d, notes, _ in chords:
        sfx.add(music, warm_pad(notes, dur=c_d + 0.4, vel=0.28, fade_in=0.25, fade_out=0.6), c_t0, gain=0.62, pan=0.0)

    for i in range(44):
        tn = 20.9 + i * 0.25
        if tn >= 31.9:
            break
        m = ost[i % len(ost)] + (2 if tn >= 27.9 and i % 4 == 3 else 0)
        sfx.add(music, marimba(midi_hz(m), 0.34, vel=0.62, bright=1.05), tn, gain=0.56, pan=-0.32 if i % 2 == 0 else 0.32)
        if i % 4 == 0:
            sfx.add(music, soft_kick(vel=0.68), tn, gain=0.62, pan=0.0)
            bm = 38 if tn < 24.7 else (36 if tn < 27.9 else 41)
            sfx.add(music, sub_pulse(midi_hz(bm), 0.45, vel=0.78), tn, gain=0.58, pan=0.0)
        if i % 2 == 1:
            sfx.add(music, shaker_tick(vel=0.28), tn, gain=0.45, pan=0.18 if i % 4 == 1 else -0.18)
        if i % 8 == 4:
            sfx.add(music, glass_vibe(midi_hz(81 if tn < 27.9 else 86), dur=0.95, vel=0.45), tn, gain=0.45, pan=0.35)

    # Act 7 (31.9–38.0s): Subtractive wind-down -> one pure warm D9 resolution holding to 37.8s
    wind_notes = [(31.9, 74), (32.4, 69), (32.9, 65), (33.4, 62)]
    for wt, wm in wind_notes:
        sfx.add(music, glass_vibe(midi_hz(wm), dur=1.4, vel=0.55), wt, gain=0.52, pan=0.0)
    sfx.add(music, warm_pad([50, 57, 62, 69, 76], dur=4.4, vel=0.34, fade_in=0.2, fade_out=1.6), 33.5, gain=0.72, pan=0.0)
    sfx.add(music, glass_vibe(midi_hz(74), dur=3.8, vel=0.52), 33.75, gain=0.55, pan=-0.15)
    sfx.add(music, glass_vibe(midi_hz(81), dur=3.5, vel=0.38), 33.82, gain=0.45, pan=0.15)

    # ─── 3. Frame-Locked Procedural Foley (driven strictly by events.json) ───
    penta = [62, 65, 67, 69, 72, 74, 76, 79, 81, 84]
    for e in ev:
        et = float(e["t"])
        kind = e["type"]
        pan = float(e.get("pan", 0.0))
        idx = int(e.get("idx", 0))

        if kind == "macro_pop":
            sfx.add(foley, sfx.click(pitch=0.95, v=0.75), et, gain=0.55, pan=0.0)
        elif kind == "bloat_spawn":
            # Scattered detuned clicks/bloops during storm
            p_shift = 0.72 + ((idx * 37) % 100) / 140.0
            sfx.add(foley, sfx.click(pitch=p_shift, v=0.42), et, gain=0.36, pan=pan)
            if idx % 4 == 0:
                sfx.add(foley, sfx.pop(v=0.28), et, gain=0.22, pan=pan)
        elif kind == "jcut_shimmer":
            sfx.add(foley, glass_shimmer(dur=0.38, vel=0.55, ascend=True), et, gain=0.55, pan=0.0)
        elif kind == "blade_hit":
            sfx.add(foley, blade_impact(), et, gain=0.92, pan=0.0)
        elif kind == "collapse_whoosh":
            sfx.add(foley, sfx.whoosh(d=0.68, v=0.75), et, gain=0.58, pan=0.0)
        elif kind == "snap_chime":
            m = penta[idx % len(penta)]
            sfx.add(foley, glass_tap(m, vel=0.48), et, gain=0.42, pan=((idx % 5) - 2) * 0.22)
        elif kind == "num_scramble":
            for k in range(5):
                sfx.add(foley, sfx.click(pitch=1.3 + k * 0.12, v=0.32), et + k * 0.055, gain=0.32, pan=0.0)
        elif kind == "num_lock":
            sfx.add(foley, glass_tap(74 + idx * 5, vel=0.75), et, gain=0.68, pan=0.0)
            sfx.add(foley, sfx.thump(v=0.45, f=62), et, gain=0.42, pan=0.0)
        elif kind == "panel_expand":
            sfx.add(foley, sfx.whoosh(d=0.32, v=0.52), et, gain=0.42, pan=0.0)
            sfx.add(foley, glass_tap(76, vel=0.52), et + 0.08, gain=0.48, pan=0.0)
        elif kind == "pulse_pop":
            sfx.add(foley, glass_tap(72 + idx * 4, vel=0.62), et, gain=0.55, pan=pan)
        elif kind == "layout_snap":
            for k in range(3):
                sfx.add(foley, sfx.click(pitch=1.15 + k * 0.15, v=0.75), et + k * 0.04, gain=0.58, pan=(k - 1) * 0.35)
            sfx.add(foley, glass_tap(81, vel=0.65), et + 0.08, gain=0.55, pan=0.0)
        elif kind == "retract_tick":
            sfx.add(foley, glass_tap(74 - idx * 2, vel=0.52), et, gain=0.48, pan=(idx - 1) * 0.3)
        elif kind == "tuck_shimmer":
            sfx.add(foley, glass_shimmer(dur=0.65, vel=0.65, ascend=True), et, gain=0.62, pan=0.0)
        elif kind == "hero_sweep":
            sfx.add(foley, glass_shimmer(dur=1.15, vel=0.52, ascend=False), et, gain=0.52, pan=0.0)

    # ─── 4. Mixdown + Hard Digital-Zero Silence Window (10.00s – 10.74s) ───
    mix = music * 0.78 + foley * 0.88 + amb * 0.55
    s0, s1 = int(10.00 * SR), int(10.74 * SR)
    fade = int(0.015 * SR)
    mix[s0 - fade : s0] *= np.linspace(1.0, 0.0, fade)[:, None]
    mix[s0:s1] = 0.0

    # Gentle tail fade out at end
    tail = int(0.45 * SR)
    mix[-tail:] *= np.linspace(1.0, 0.0, tail)[:, None]

    # Soft look-ahead limiter per channel (leave headroom for mux.sh two-pass loudnorm -14 LUFS)
    mix[:, 0] = sfx.limit(mix[:, 0], ceil=0.88)
    mix[:, 1] = sfx.limit(mix[:, 1], ceil=0.88)

    out_wav = OUT / "mix.wav"
    sf.write(str(out_wav), mix.astype(np.float32), SR, subtype="PCM_24")
    print(f"Wrote {out_wav} ({DUR:.1f}s, peak={np.abs(mix).max():.3f})")


if __name__ == "__main__":
    main()

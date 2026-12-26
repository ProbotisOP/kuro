"""Cool 124 BPM Melodic Electronic Soundtrack & Frame-Locked UI Foley for Kuro New UI Demo."""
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
DUR = 42.0
BPM = 124.0
BEAT = 60.0 / BPM
STEP = BEAT / 4.0  # 16th note
N = int(round(DUR * SR))

CUES = [
    {"t0": 2.1,  "t1": 5.5,  "text": "Lives quietly at the top of Windows 11. Wakes on hover."},
    {"t0": 6.0,  "t1": 8.9,  "text": "Media with live spectrum, focus timer, stash & inbox."},
    {"t0": 9.3,  "t1": 11.4, "text": "Verification codes surface automatically — 1-click copy."},
    {"t0": 11.8, "t1": 16.5, "text": "Instant kernel brightness, volume, Wi-Fi & quick actions."},
    {"t0": 17.4, "t1": 20.1, "text": "Screenshots fly straight into the island. Hover to inspect."},
    {"t0": 20.5, "t1": 24.0, "text": "Master-detail history for images, colours, links & files."},
    {"t0": 24.3, "t1": 26.4, "text": "PC to Phone QR transfer over local Wi-Fi. Zero cloud."},
    {"t0": 26.7, "t1": 28.6, "text": "Live local quota rings & spend for Claude, Codex & more."},
    {"t0": 28.9, "t1": 30.8, "text": "CPU, RAM & storage gauges, heavy app killer & privacy audit."},
    {"t0": 31.1, "t1": 33.1, "text": "1-click window snaps, saved layouts & local dev servers."},
    {"t0": 33.3, "t1": 34.7, "text": "Instant app & file search with inline calculator."},
    {"t0": 34.9, "t1": 38.4, "text": "Harmonic glass palette adapts automatically to your wallpaper."},
]
(OUT / "cues.json").write_text(json.dumps(CUES, indent=2), encoding="utf-8")


def mhz(m):
    return 440.0 * (2.0 ** ((m - 69.0) / 12.0))


def punch_kick(vel=0.88):
    d = 0.28
    tt = sfx.t_(d)
    f = 44.0 + 112.0 * np.exp(-tt / 0.024)
    body = np.sin(2 * np.pi * np.cumsum(f) / SR) * np.exp(-tt / 0.088)
    punch = np.sin(2 * np.pi * 165.0 * tt) * np.exp(-tt / 0.015) * 0.45
    click = sfx.bp(sfx.noise(0.012), 1800, 6200) * np.exp(-sfx.t_(0.012) / 0.0025) * 0.35
    body[: len(click)] += click
    return sfx.norm(np.tanh((body + punch) * 1.45)) * vel


def crisp_clap(vel=0.55):
    d = 0.16
    tt = sfx.t_(d)
    out = np.zeros_like(tt)
    for delay in (0.0, 0.009, 0.018):
        i0 = int(delay * SR)
        seg = sfx.bp(sfx.noise(d - delay), 1100, 4800) * np.exp(-sfx.t_(d - delay) / 0.032)
        out[i0 : i0 + len(seg)] += seg * 0.65
    snap = np.sin(2 * np.pi * 240.0 * tt) * np.exp(-tt / 0.018) * 0.32
    return sfx.norm(out + snap) * vel


def closed_hat(vel=0.25, open_amt=0.0):
    d = 0.055 + open_amt * 0.14
    tt = sfx.t_(d)
    x = sfx.hp(sfx.noise(d), 7200) * np.minimum(1.0, tt / 0.002) * np.exp(-tt / (0.014 + open_amt * 0.045))
    return sfx.norm(x) * vel


def synth_bass(midi, dur=0.42, vel=0.72):
    tt = sfx.t_(dur)
    f = mhz(midi)
    # Warm saturated sub + Reese-ish detuned 2nd harmonic
    s1 = np.sin(2 * np.pi * f * tt)
    s2 = np.sin(2 * np.pi * (f * 2.003) * tt) * 0.34
    s3 = np.sin(2 * np.pi * (f * 1.997) * tt) * 0.34
    s4 = np.sin(2 * np.pi * (f * 3.0) * tt) * 0.11
    raw = np.tanh((s1 + s2 + s3 + s4) * 1.25)
    env = np.minimum(1.0, tt / 0.008) * np.exp(-tt / (dur * 0.68)) * np.minimum(1.0, (dur - tt) / 0.03)
    return sfx.norm(sfx.lp(raw, 520)) * env * vel


def lush_chord_pad(midis, dur, vel=0.42, cutoff=1950):
    tt = sfx.t_(dur)
    L = np.zeros_like(tt)
    R = np.zeros_like(tt)
    for i, m in enumerate(midis):
        f = mhz(m)
        det = 0.0022 + (i % 3) * 0.0008
        # Warm analog-ish supersaw approximated via filtered harmonic stack
        v_l = (
            np.sin(2 * np.pi * f * (1 - det) * tt) * 0.65
            + np.sin(2 * np.pi * f * 2.0 * (1 + det) * tt) * 0.25
            + np.sin(2 * np.pi * f * 3.0 * tt) * 0.10
        )
        v_r = (
            np.sin(2 * np.pi * f * (1 + det) * tt) * 0.65
            + np.sin(2 * np.pi * f * 2.0 * (1 - det) * tt) * 0.25
            + np.sin(2 * np.pi * f * 3.0 * tt + 0.7) * 0.10
        )
        L += v_l
        R += v_r
    env = np.minimum(1.0, tt / 0.06) * np.minimum(1.0, (dur - tt) / 0.18)
    L = sfx.norm(sfx.lp(L, cutoff)) * env * vel
    R = sfx.norm(sfx.lp(R, cutoff)) * env * vel
    return np.stack([L, R], axis=1)


def glass_pluck(midi, dur=0.34, vel=0.52):
    tt = sfx.t_(dur)
    f = mhz(midi)
    # Modern electronic FM-bell pluck (bright attack, silky tail)
    mod = np.sin(2 * np.pi * f * 2.0 * tt) * np.exp(-tt / 0.035) * 1.4
    x = (
        np.sin(2 * np.pi * f * tt + mod) * np.exp(-tt / (dur * 0.42))
        + 0.25 * np.sin(2 * np.pi * f * 3.0 * tt) * np.exp(-tt / 0.04)
    )
    att = np.minimum(1.0, tt / 0.0025)
    return sfx.norm(x * att) * vel


def ui_pop(midi=77, vel=0.52):
    d = 0.16
    tt = sfx.t_(d)
    f = mhz(midi)
    glide = f * (0.94 + 0.08 * np.minimum(1.0, tt / 0.025))
    x = np.sin(2 * np.pi * np.cumsum(glide) / SR) * np.exp(-tt / 0.048)
    x += 0.35 * np.sin(2 * np.pi * f * 2.5 * tt) * np.exp(-tt / 0.018)
    return sfx.norm(x) * vel


def slider_velvet(dur=1.0, vel=0.32):
    tt = sfx.t_(dur)
    # Soft tactile ascending/descending filtered breath + subtle harmonic ticks
    n = sfx.bp(sfx.noise(dur), 900, 3200) * (np.sin(np.pi * tt / dur) ** 1.4)
    hum = np.sin(2 * np.pi * np.cumsum(np.linspace(380, 560, len(tt))) / SR) * 0.22 * np.sin(np.pi * tt / dur)
    return sfx.norm(n + hum) * vel


def shimmer_bloom(dur=0.85, vel=0.45):
    tt = sfx.t_(dur)
    # F minor 9 crystalline bloom (F5, G5, Ab5, C6, Eb6)
    notes = [77, 79, 80, 84, 87]
    x = np.zeros_like(tt)
    for i, m in enumerate(notes):
        x += np.sin(2 * np.pi * mhz(m) * tt + i * 0.9) * (0.4 / (i * 0.35 + 1))
    air = sfx.bp(sfx.noise(dur), 3600, 9200) * 0.15
    env = (np.sin(np.pi * tt / dur) ** 1.5)
    return sfx.norm((x + air) * env) * vel


def add_stereo(buf, sig, t0, gain=1.0):
    i0 = int(round(t0 * SR))
    if i0 >= len(buf):
        return
    i1 = min(len(buf), i0 + len(sig))
    if i1 > i0:
        buf[i0:i1] += sig[: i1 - i0] * gain


def main():
    events_path = HERE / "events.json"
    ev = json.loads(events_path.read_text(encoding="utf-8")).get("ev", []) if events_path.exists() else []

    drums = np.zeros((N, 2), dtype=np.float64)
    synths = np.zeros((N, 2), dtype=np.float64)
    bass = np.zeros((N, 2), dtype=np.float64)
    foley = np.zeros((N, 2), dtype=np.float64)

    # ─── Harmonic Progression: 124 BPM F minor / Ab major (modern euphoric tech electronic) ───
    # Bar = 1.9355s. 4-bar chord cycle: Fm9 -> DbMaj9 -> AbMaj9 -> Eb6/9
    PROG = [
        ([53, 56, 60, 63, 67], 41),  # Fm9  (F2)
        ([49, 53, 56, 60, 63], 37),  # DbM9 (Db2)
        ([56, 60, 63, 67, 70], 44),  # AbM9 (Ab2)
        ([51, 55, 58, 60, 65], 39),  # Eb69 (Eb2)
    ]
    ARP_NOTES = [
        [65, 68, 72, 75, 79, 75, 72, 68],
        [61, 65, 68, 72, 75, 72, 68, 65],
        [68, 72, 75, 79, 82, 79, 75, 72],
        [63, 67, 70, 72, 77, 72, 70, 67],
    ]

    total_bars = int(DUR / (BEAT * 4)) + 1
    kick_times = []

    for bar in range(total_bars):
        bt0 = bar * 4 * BEAT
        if bt0 >= DUR - 0.5:
            break
        chord, bass_m = PROG[bar % 4]
        arp = ARP_NOTES[bar % 4]
        bar_dur = 4 * BEAT

        # Energy curve across the 42s showcase:
        # Bar 0 (0-1.9s): airy intro pad + sparkle
        # Bar 1-2 (1.9-5.8s): pulse kick + arp enters
        # Bar 3-18 (5.8-36.8s): full head-nodding groove!
        # Bar 19-21 (36.8-42.0s): lush airy finale resolution!
        is_intro = bar == 0
        is_build = bar in (1, 2)
        is_full = 3 <= bar <= 18
        is_outro = bar >= 19

        # 1. Warm stereo synth chord pad
        cut = 1400 if is_intro else (2250 if is_full else 1650)
        pad_vel = 0.44 if is_full else 0.36
        add_stereo(synths, lush_chord_pad(chord, min(bar_dur + 0.15, DUR - bt0), vel=pad_vel, cutoff=cut), bt0, gain=0.72)

        # 2. Melodic glass pluck arpeggio (16th/8th syncopated modern groove)
        if not is_outro:
            arp_steps = [0, 3, 6, 8, 10, 12, 14] if is_full else [0, 4, 8, 12]
            for s_idx, st in enumerate(arp_steps):
                tn = bt0 + st * STEP
                if tn >= DUR - 0.8:
                    break
                note = arp[(s_idx + bar) % len(arp)] + (12 if is_full and s_idx % 4 == 2 else 0)
                pan = -0.34 if s_idx % 2 == 0 else 0.34
                sfx.add(synths, glass_pluck(note, dur=0.30, vel=0.52 if is_full else 0.38), tn, gain=0.46, pan=pan)

        # 3. Punchy modern 4-on-the-floor kick + syncopated bass + crisp clap + 16th hats
        if is_build or is_full:
            for b in range(4):
                tk = bt0 + b * BEAT
                if tk >= DUR - 1.2:
                    break
                sfx.add(drums, punch_kick(vel=0.86 if is_full else 0.62), tk, gain=0.78, pan=0.0)
                kick_times.append(tk)

                if is_full and b in (1, 3):
                    sfx.add(drums, crisp_clap(vel=0.52), tk, gain=0.56, pan=0.04)

                # Bass hits on downbeat + upbeat bounce (8th offbeat)
                if is_full:
                    sfx.add(bass, synth_bass(bass_m, dur=0.32, vel=0.78), tk, gain=0.62, pan=0.0)
                    sfx.add(bass, synth_bass(bass_m + 12, dur=0.22, vel=0.54), tk + BEAT * 0.5, gain=0.44, pan=0.0)
                else:
                    sfx.add(bass, synth_bass(bass_m, dur=0.45, vel=0.58), tk, gain=0.48, pan=0.0)

            # Crisp 16th-note modern hat groove
            if is_full:
                for st in range(16):
                    th = bt0 + st * STEP
                    if th >= DUR - 1.2:
                        break
                    if st % 4 == 2:
                        sfx.add(drums, closed_hat(vel=0.34, open_amt=0.45), th, gain=0.42, pan=0.22)
                    elif st % 2 == 1:
                        sfx.add(drums, closed_hat(vel=0.18, open_amt=0.0), th, gain=0.34, pan=-0.18)

        # Final crystalline chord chime on bar 20
        if bar == 20:
            for k, m in enumerate([65, 72, 75, 79, 84]):
                sfx.add(synths, glass_pluck(m, dur=1.8, vel=0.48), bt0 + k * 0.06, gain=0.46, pan=(k - 2) * 0.22)

    # ─── Sidechain Pump Envelope on Synths & Bass (makes the beat FEEL insanely pro & bouncy!) ───
    sc = np.ones(N, dtype=np.float64)
    duck_len = int(0.19 * SR)
    duck_curve = 1.0 - 0.52 * np.exp(-np.linspace(0, 4.5, duck_len))
    for tk in kick_times:
        i0 = int(round(tk * SR))
        i1 = min(N, i0 + duck_len)
        if i1 > i0:
            sc[i0:i1] = np.minimum(sc[i0:i1], duck_curve[: i1 - i0])
    synths *= sc[:, None]
    bass *= (0.45 + 0.55 * sc)[:, None]

    # ─── Frame-Locked Tactile UI Foley (driven strictly by events.json) ───
    scale = [72, 75, 77, 79, 80, 84]
    for e in ev:
        et = float(e["t"])
        kind = e["type"]
        idx = int(e.get("idx", 0))
        if kind == "intro_bloom":
            sfx.add(foley, shimmer_bloom(1.1, vel=0.52), et, gain=0.55, pan=0.0)
        elif kind == "pill_pop":
            sfx.add(foley, ui_pop(77, vel=0.58), et, gain=0.55, pan=0.0)
        elif kind == "pill_morph":
            sfx.add(foley, sfx.whoosh(d=0.26, v=0.45), et, gain=0.38, pan=0.0)
            sfx.add(foley, ui_pop(80, vel=0.48), et + 0.05, gain=0.46, pan=0.0)
        elif kind == "hover_wake":
            sfx.add(foley, ui_pop(79, vel=0.46), et, gain=0.45, pan=0.0)
        elif kind == "click_open":
            sfx.add(foley, sfx.click(pitch=1.18, v=0.72), et, gain=0.52, pan=0.0)
            sfx.add(foley, ui_pop(84, vel=0.48), et + 0.03, gain=0.45, pan=0.0)
        elif kind == "otp_ping":
            sfx.add(foley, glass_pluck(84, dur=0.32, vel=0.65), et, gain=0.58, pan=0.0)
            sfx.add(foley, glass_pluck(87, dur=0.36, vel=0.55), et + 0.08, gain=0.52, pan=0.12)
        elif kind == "click_confirm":
            sfx.add(foley, sfx.click(pitch=1.32, v=0.72), et, gain=0.52, pan=0.0)
            sfx.add(foley, glass_pluck(89, dur=0.42, vel=0.60), et + 0.03, gain=0.50, pan=0.0)
        elif kind == "slider_sweep":
            d_sw = float(e.get("dur", 1.0))
            sfx.add(foley, slider_velvet(d_sw, vel=0.38), et, gain=0.42, pan=0.0)
        elif kind == "shutter_click":
            sfx.add(foley, sfx.click(pitch=1.55, v=0.85), et, gain=0.62, pan=0.0)
            sfx.add(foley, sfx.click(pitch=1.05, v=0.65), et + 0.045, gain=0.52, pan=0.0)
        elif kind == "key_tick":
            sfx.add(foley, sfx.click(pitch=1.28, v=0.68), et, gain=0.48, pan=0.0)
        elif kind == "tab_switch":
            sfx.add(foley, sfx.click(pitch=1.12 + idx * 0.06, v=0.62), et, gain=0.46, pan=(idx - 1.5) * 0.16)
            sfx.add(foley, ui_pop(scale[idx % len(scale)], vel=0.42), et + 0.02, gain=0.40, pan=(idx - 1.5) * 0.16)
        elif kind == "layout_snap":
            sfx.add(foley, sfx.click(pitch=1.22, v=0.82), et, gain=0.60, pan=-0.3)
            sfx.add(foley, sfx.click(pitch=1.40, v=0.82), et + 0.045, gain=0.60, pan=0.3)
            sfx.add(foley, glass_pluck(84, dur=0.45, vel=0.62), et + 0.06, gain=0.52, pan=0.0)
        elif kind == "theme_shift":
            sfx.add(foley, shimmer_bloom(0.62, vel=0.52), et, gain=0.54, pan=0.0)
        elif kind == "tuck_shimmer":
            sfx.add(foley, sfx.whoosh(d=0.32, v=0.48), et, gain=0.42, pan=0.0)
            sfx.add(foley, shimmer_bloom(0.75, vel=0.52), et + 0.06, gain=0.52, pan=0.0)
        elif kind == "finale_chime":
            sfx.add(foley, shimmer_bloom(1.35, vel=0.58), et, gain=0.56, pan=0.0)

    # ─── Mixdown + Smooth Tail Fade + Soft Limiter ───
    mix = drums * 0.68 + bass * 0.64 + synths * 0.78 + foley * 0.72
    fade_in = int(0.08 * SR)
    mix[:fade_in] *= np.linspace(0.0, 1.0, fade_in)[:, None]
    fade_out = int(1.25 * SR)
    mix[-fade_out:] *= np.linspace(1.0, 0.0, fade_out)[:, None]

    mix[:, 0] = sfx.limit(mix[:, 0], ceil=0.88)
    mix[:, 1] = sfx.limit(mix[:, 1], ceil=0.88)

    out_wav = OUT / "mix.wav"
    sf.write(str(out_wav), mix.astype(np.float32), SR, subtype="PCM_24")
    print(f"Wrote {out_wav} ({DUR:.1f}s, peak={np.abs(mix).max():.3f})")


if __name__ == "__main__":
    main()

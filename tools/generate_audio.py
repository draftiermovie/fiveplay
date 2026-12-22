"""Generate original, deterministic audio assets without external downloads."""

import math
import random
import struct
import wave
from pathlib import Path

RATE = 22050
ROOT = Path(__file__).resolve().parents[1] / "assets" / "audio"
ROOT.mkdir(parents=True, exist_ok=True)


def save(name, samples):
    with wave.open(str(ROOT / name), "wb") as clip:
        clip.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
        clip.writeframes(b"".join(
            struct.pack("<h", round(max(-1, min(1, sample)) * 24000))
            for sample in samples
        ))


# Duration, body frequency, noise decay, body decay and noise blend.
SHOTS = [
    (0.20, 118, 32, 23, 0.62),  # assault rifle
    (0.10, 230, 62, 50, 0.72),  # SMG
    (0.40, 82, 28, 10, 0.47),   # sniper
    (0.32, 55, 18, 15, 0.76),   # shotgun
    (0.15, 172, 44, 35, 0.48),  # sidearm
    (0.24, 92, 26, 19, 0.66),   # machine gun
    (0.14, 140, 40, 30, 0.58),  # burst rifle
]


def report(index, profile):
    duration, frequency, noise_decay, body_decay, noise_mix = profile
    rng = random.Random(index)
    previous = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        white = rng.uniform(-1, 1)
        previous = 0.62 * previous + 0.38 * white
        # A bright attack falls away into a different low-frequency body.
        noise = previous + (white - previous) * math.exp(-t * 100)
        body = math.sin(math.tau * frequency * (t - t * t * 0.6))
        fade = min(1, t / 0.002, (duration - t) / 0.015)
        yield fade * (
            noise_mix * noise * math.exp(-t * noise_decay)
            + (1 - noise_mix) * body * math.exp(-t * body_decay)
        )


def reload_cue(duration, taps):
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        sample = 0.0
        for start, frequency, gain in taps:
            age = t - start
            if age >= 0:
                envelope = min(1, age / 0.002) * math.exp(-age * 65)
                sample += gain * envelope * (
                    math.sin(math.tau * frequency * age)
                    + 0.35 * math.sin(math.tau * frequency * 2.37 * age)
                )
        yield sample


def chime(duration, notes):
    """Short sine pips (start, frequency, gain) with a quick decay."""
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        sample = 0.0
        for start, frequency, gain in notes:
            age = t - start
            if age >= 0:
                envelope = min(1, age / 0.003) * math.exp(-age * 22)
                sample += gain * envelope * math.sin(math.tau * frequency * age)
        yield sample * min(1, (duration - t) / 0.01)


def hit_marker(duration=0.09):
    """Hit marker: a crisp click with a short low thump under it."""
    rng = random.Random(77)
    previous = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        white = rng.uniform(-1, 1)
        # High-passed noise for the click's edge.
        edge = white - previous
        previous = white
        click = 0.35 * edge * math.exp(-t * 260)
        tick = 0.42 * math.sin(math.tau * 2600 * t) * math.exp(-t * 120)
        thump = 0.55 * math.sin(math.tau * 170 * (t - 2.5 * t * t)) * math.exp(-t * 55)
        attack = min(1, t / 0.0008)
        yield 0.75 * attack * (click + tick + thump) * min(1, (duration - t) / 0.006)


def bell(duration, base, partials, decay):
    """A struck metal bell: inharmonic partials (ratio, gain) that ring out,
    the higher ones fading faster."""
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        attack = min(1, t / 0.0015)
        sample = sum(
            gain * math.sin(math.tau * base * ratio * t) * math.exp(-t * decay * (0.6 + ratio * 0.4))
            for ratio, gain in partials
        )
        yield attack * sample * min(1, (duration - t) / 0.02)


def explosion(duration=1.3):
    """Frag grenade: a sharp crack over a deep, rolling boom."""
    rng = random.Random(99)
    low = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        white = rng.uniform(-1, 1)
        low += (white - low) * 0.06
        crack = white * math.exp(-t * 45) * 0.5
        rumble = low * 3.2 * math.exp(-t * 3.2)
        thump = math.sin(math.tau * 48 * t * (1 - t * 0.4)) * math.exp(-t * 6) * 0.6
        attack = min(1, t / 0.002)
        yield 0.6 * attack * (crack + rumble + thump) * min(1, (duration - t) / 0.05)


def silenced(duration=0.12):
    """A silenced shot: a soft puff of low-passed noise and a small click."""
    rng = random.Random(41)
    low = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        low += (rng.uniform(-1, 1) - low) * 0.22
        click = math.sin(math.tau * 1900 * t) * math.exp(-t * 300) * 0.25
        yield min(1, t / 0.002) * (low * 1.1 * math.exp(-t * 38) + click) * min(1, (duration - t) / 0.01)


def knife(duration=0.22):
    """A blade through the air: band-limited noise that swells and falls."""
    rng = random.Random(55)
    low = high = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        k = t / duration
        low += (rng.uniform(-1, 1) - low) * (0.15 + 0.35 * math.sin(math.pi * k))
        high += (low - high) * 0.08
        yield 1.3 * (low - high) * math.sin(math.pi * k) ** 2


def flashbang(duration=1.6):
    """A hard crack, then the high ringing left in the ears."""
    rng = random.Random(63)
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        crack = rng.uniform(-1, 1) * math.exp(-t * 30) * 0.8
        ring = math.sin(math.tau * 3100 * t) * 0.1 * math.exp(-t * 2.2) * min(1, t / 0.05)
        yield 0.8 * min(1, t / 0.001) * (crack + ring) * min(1, (duration - t) / 0.1)


for index, profile in enumerate(SHOTS):
    save(f"shot{index}.wav", report(index, profile))
save("reload_start.wav", reload_cue(0.16, [(0, 610, 0.45), (0.055, 380, 0.4)]))
save("reload_ready.wav", reload_cue(0.14, [(0, 720, 0.45), (0.028, 1320, 0.38)]))
# Hit marker: click and thump. Kill: a rising two-note chime.
save("hit.wav", hit_marker())
# Headshot: a bright "ding" (Settings > Headshot ding).
save("silenced.wav", silenced())
save("knife.wav", knife())
save("flash.wav", flashbang())
save("streak.wav", chime(0.6, [(0, 659.3, 0.4), (0.09, 880, 0.4), (0.18, 1318.5, 0.5)]))
save("explosion.wav", explosion())
save("headshot.wav", bell(0.5, 1567.98, [(1, 0.5), (2.0, 0.18), (2.76, 0.16), (5.4, 0.06)], 7.5))
save("kill.wav", chime(0.42, [(0, 880, 0.42), (0.09, 1318.5, 0.5)]))
save("menu.wav", [
    sum(math.sin(math.tau * f * i / RATE) * 0.045 for f in [55, 82.5, 110, 164.999])
    * min(1, i / RATE) * min(1, (RATE * 8 - i) / RATE)
    for i in range(RATE * 8)
])

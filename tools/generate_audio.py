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


for index, profile in enumerate(SHOTS):
    save(f"shot{index}.wav", report(index, profile))
save("reload_start.wav", reload_cue(0.16, [(0, 610, 0.45), (0.055, 380, 0.4)]))
save("reload_ready.wav", reload_cue(0.14, [(0, 720, 0.45), (0.028, 1320, 0.38)]))
# Hit marker: a dry, bright tick. Kill: a rising two-note chime.
save("hit.wav", reload_cue(0.07, [(0, 2100, 0.5), (0.004, 3150, 0.25)]))
save("kill.wav", chime(0.42, [(0, 880, 0.42), (0.09, 1318.5, 0.5)]))
save("menu.wav", [
    sum(math.sin(math.tau * f * i / RATE) * 0.045 for f in [55, 82.5, 110, 164.999])
    * min(1, i / RATE) * min(1, (RATE * 8 - i) / RATE)
    for i in range(RATE * 8)
])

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


def level(samples, peak):
    """Scales a sound so its loudest point is `peak` (of `save`'s full scale)."""
    samples = list(samples)
    top = max(abs(s) for s in samples)
    return [s * peak / top for s in samples]


def enemy_shot(duration=0.42):
    """Someone else's gun: a dull crack with the arena answering."""
    rng = random.Random(17)
    low = 0.0
    dry = []
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        low += (rng.uniform(-1, 1) - low) * (0.2 + 0.5 * math.exp(-t * 90))
        body = math.sin(math.tau * 135 * (t - t * t * 0.9))
        dry.append(min(1, t / 0.0015) * (low * math.exp(-t * 34) + 0.45 * body * math.exp(-t * 26)))
    for frame, sample in enumerate(dry):
        for delay, gain in ((0.061, 0.16), (0.104, 0.1), (0.163, 0.06)):
            back = frame - round(delay * RATE)
            if back >= 0:
                sample += gain * dry[back]
        yield sample * min(1, (len(dry) - frame) / RATE / 0.05)


def twang(duration=0.32):
    """A crossbow: the string snapping forward over a soft thump."""
    rng = random.Random(91)
    low = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        low += (rng.uniform(-1, 1) - low) * 0.3
        string = sum(math.sin(math.tau * 196 * n * t * (1 + 0.04 * math.exp(-t * 40))) / n for n in (1, 2, 3, 5)) * math.exp(-t * 20)
        thump = math.sin(math.tau * 92 * t * (1 - t)) * math.exp(-t * 24)
        yield min(1, t / 0.002) * (0.5 * string + 0.8 * thump + 0.9 * low * math.exp(-t * 55)) * min(1, (duration - t) / 0.03)


def thunk(duration=0.42):
    """The grenade launcher: a hollow, low pop."""
    rng = random.Random(92)
    low = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        low += (rng.uniform(-1, 1) - low) * 0.18
        tube = math.sin(math.tau * (68 * t + 9 * (1 - math.exp(-t * 26)))) * math.exp(-t * 13)
        yield min(1, t / 0.003) * (tube + 1.5 * low * math.exp(-t * 17)) * min(1, (duration - t) / 0.04)


def clang(duration=0.5, base=410, decay=9.0, thud=0.6):
    """Something hard against the riot shield."""
    rng = random.Random(93)
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        ring = sum(a * math.sin(math.tau * base * r * t) * math.exp(-t * decay * (0.6 + 0.4 * r))
                   for r, a in ((1, 0.6), (1.51, 0.4), (2.33, 0.35), (3.62, 0.25), (5.1, 0.12)))
        hit = rng.uniform(-1, 1) * math.exp(-t * 130)
        low = math.sin(math.tau * 96 * t) * math.exp(-t * 26)
        yield min(1, t / 0.001) * (0.6 * ring + 0.5 * hit + thud * low) * min(1, (duration - t) / 0.05)


def zip_line(duration=0.45):
    """The grappling hook: a click, then the line whizzing out."""
    rng = random.Random(94)
    low = high = phase = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        phase += (420 + 1500 * t) / RATE
        low += (rng.uniform(-1, 1) - low) * 0.55
        high += (low - high) * 0.2
        whizz = (0.35 * math.sin(math.tau * phase) + (low - high)) * min(1, t / 0.05) * math.exp(-t * 6)
        click = math.sin(math.tau * 900 * t) * math.exp(-t * 90)
        yield (0.8 * whizz + click) * min(1, (duration - t) / 0.06)


def jump(seed, duration, pitch):
    """Pushing off: a scuff, then clothing and gear moving through the air."""
    rng = random.Random(seed)
    low = high = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        k = t / duration
        low += (rng.uniform(-1, 1) - low) * (0.1 + 0.22 * k) * pitch
        high += (low - high) * 0.05
        scuff = 1.5 * math.exp(-t * 55)
        swish = 0.8 * math.sin(math.pi * min(1, k * 1.15)) ** 2
        rustle = 0.75 + 0.25 * math.sin(math.tau * (19 * pitch) * t + seed)
        yield min(1, t / 0.004) * (low - high) * (scuff + swish * rustle) * min(1, (duration - t) / 0.03)


def footstep(rng, duration, weight):
    """A boot on a hard floor: the heel, then the sole rolling down."""
    low = 0.0
    tone = 78 * rng.uniform(0.9, 1.1)
    roll = rng.uniform(0.045, 0.06)
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        low += (rng.uniform(-1, 1) - low) * 0.17
        heel = math.exp(-t * 70)
        sole = 0.55 * math.exp(-max(0, t - roll) * 60) * min(1, t / roll) ** 3
        thud = 0.5 * math.sin(math.tau * tone * t) * math.exp(-t * 48)
        yield min(1, t / 0.0025) * (weight * thud + low * (heel + sole)) * min(1, (duration - t) / 0.02)


def walking(steps=8, gap=0.405):
    """A loop of steps, no two alike."""
    rng = random.Random(23)
    loop = [0.0] * round(RATE * gap * steps)
    for step in range(steps):
        start = round(RATE * (gap * step + 0.05 + rng.uniform(-0.008, 0.008)))
        gain = rng.uniform(0.8, 1) * (0.9 if step % 2 else 1)
        for i, sample in enumerate(level(footstep(rng, 0.2, 1), gain)):
            loop[start + i] += sample
    return loop


def growl(seed, duration, pitch, fall=0.25, rasp=0.5):
    """A zombie's throat: a rough, wavering low tone through a mouth that
    opens and closes, with breath over it."""
    rng = random.Random(seed)
    phase, wobble = 0.0, 0.0
    breath = previous = 0.0
    # Two resonances of the mouth (band-pass filters).
    state = [[0.0, 0.0], [0.0, 0.0]]
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        k = t / duration
        wobble += (rng.uniform(-1, 1) - wobble) * 0.01
        phase += pitch * (1 - fall * k + 1.6 * wobble) / RATE
        # Every other pulse is weaker: that is what makes it rattle.
        pulse = 2 * (phase % 1) - 1
        pulse *= 1 if int(phase) % 2 else 1 - rasp
        white = rng.uniform(-1, 1)
        breath += (white - breath) * 0.3
        source = 0.8 * pulse + 0.45 * breath
        mouth = math.sin(math.pi * min(1, k * 1.2)) ** 0.7
        out = 0.0
        for s, (centre, q, gain) in zip(state, ((330 + 360 * mouth, 5, 1.0), (1050 + 500 * mouth, 7, 0.5))):
            f = 2 * math.sin(math.pi * centre / RATE)
            s[0] += f * s[1]
            s[1] += f * (source - s[0] - s[1] / q)
            out += gain * s[1]
        previous += (out - previous) * 0.6
        yield previous * min(1, t / 0.06) * min(1, (duration - t) / 0.18) * (0.8 + 0.2 * math.sin(math.tau * 27 * t))


def claw(duration=0.3):
    """Claws tearing past: three quick scratches over a thud."""
    rng = random.Random(83)
    low = high = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        low += (rng.uniform(-1, 1) - low) * 0.5
        high += (low - high) * 0.12
        scratch = sum(math.exp(-((t - at) / 0.014) ** 2) for at in (0.035, 0.07, 0.105))
        thud = math.sin(math.tau * 85 * t * (1 - t)) * math.exp(-t * 26)
        yield min(1, t / 0.003) * ((low - high) * (scratch + 0.25 * math.exp(-t * 18)) + 0.8 * thud) * min(1, (duration - t) / 0.03)


def horn(duration=2.2):
    """A new wave: two low horns, one a fifth under the other, swelling."""
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        swell = min(1, t / 0.35) * min(1, (duration - t) / 0.9)
        sample = 0.0
        for f in (73.4, 110.0, 110.9):
            sample += sum(math.sin(math.tau * f * n * t) / n ** (2.1 - 0.8 * swell) for n in range(1, 9))
        yield sample * swell


def looped(make, duration, fade=0.5):
    """`make(duration)` as a loop: its end fades into its beginning."""
    samples = list(make(duration + fade))
    n, f = round(RATE * duration), round(RATE * fade)
    for i in range(f):
        k = i / f
        samples[i] = samples[i] * math.sqrt(k) + samples[n + i] * math.sqrt(1 - k)
    return samples[:n]


def rain(duration):
    """Steady rain: a soft hiss, a low rush and many single drops."""
    rng = random.Random(41)
    low = rush = drop = 0.0
    tone, phase = 900.0, 0.0
    for _ in range(round(RATE * duration)):
        white = rng.uniform(-1, 1)
        low += (white - low) * 0.42
        rush += (white - rush) * 0.05
        if rng.random() < 70 / RATE:
            drop, tone = rng.uniform(0.3, 1), rng.uniform(700, 2600)
        drop *= 0.992
        phase += tone / RATE
        yield 0.5 * (low - rush) + 0.9 * rush + 0.16 * drop * math.sin(math.tau * phase)


def storm(duration):
    """Wind over snow: noise through a slowly wandering whistle."""
    rng = random.Random(43)
    s0 = s1 = low = 0.0
    for frame in range(round(RATE * duration)):
        t = frame / RATE
        gust = 0.6 + 0.25 * math.sin(math.tau * t / 6) + 0.15 * math.sin(math.tau * t / 1.5 + 1)
        f = 2 * math.sin(math.pi * (230 + 380 * gust) / RATE)
        white = rng.uniform(-1, 1)
        low += (white - low) * 0.06
        s0 += f * s1
        s1 += f * (white - s0 - s1 / 5)
        yield gust * (0.3 * s1 + 1.4 * low)


for index, profile in enumerate(SHOTS):
    save(f"shot{index}.wav", report(index, profile))
save("shot7.wav", level(twang(), 0.75))
save("shot8.wav", level(thunk(), 0.95))
save("shot9.wav", level(clang(0.3, 180, 22, 1.4), 0.8))
save("shield.wav", level(clang(), 0.8))
save("hook.wav", level(zip_line(), 0.6))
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
save("enemy_attack.wav", level(enemy_shot(), 1))
save("jump_a.wav", level(jump(1, 0.40, 1.0), 0.40))
save("jump_b.wav", level(jump(2, 0.36, 1.15), 0.36))
save("jump_c.wav", level(jump(3, 0.31, 0.88), 0.40))
save("land.wav", level(footstep(random.Random(31), 0.16, 1.8), 0.16))
# Other people's steps, one at a time (heard from where they are).
for index in range(4):
    save(f"step{index}.wav", level(footstep(random.Random(60 + index), 0.2, 1), 0.5))
# Zombies.
for index, (length, pitch) in enumerate(((1.15, 74), (0.9, 92), (1.4, 61))):
    save(f"growl{index}.wav", level(growl(70 + index, length, pitch), 0.8))
save("groan.wav", level(growl(79, 0.75, 118, fall=0.65, rasp=0.7), 0.85))
save("claw.wav", level(claw(), 0.8))
save("wave.wav", level(horn(), 0.6))
save("rain.wav", level(looped(rain, 5), 0.7))
save("storm.wav", level(looped(storm, 6), 0.7))
save("walking.wav", level(walking(), 0.125))
save("menu.wav", [
    sum(math.sin(math.tau * f * i / RATE) * 0.045 for f in [55, 82.5, 110, 164.999])
    * min(1, i / RATE) * min(1, (RATE * 8 - i) / RATE)
    for i in range(RATE * 8)
])

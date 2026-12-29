#!/usr/bin/env python3
"""Writes every sound in game/sounds. Needs numpy: game/tools/make_sounds.py [FOLDER]

Guns, steps and hits start from the recordings in game/tools/recordings, which are
in the public domain. The rest is calculated: noise shaped by frequency, struck
metal, falling tones, and echoes from the walls of a street. Sounds you hear
often come in several versions, name_1 and up; sound.gd mixes them.
"""

import sys
import wave
from pathlib import Path

import numpy as np

RATE = 44100
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent / "sounds"


# Building blocks

def clock(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def noise(rng, seconds, low, high, slope=0.0):
    """Noise between two frequencies. A slope of -1 is darker, like pink noise."""
    n = int(seconds * RATE)
    spectrum = np.fft.rfft(rng.standard_normal(n))
    f = np.fft.rfftfreq(n, 1 / RATE)
    shape = 1 / (1 + (low / np.maximum(f, 1)) ** 4) / (1 + (f / high) ** 4)
    shape *= (np.maximum(f, 20) / 1000) ** slope
    out = np.fft.irfft(spectrum * shape, n)
    return out / (np.std(out) + 1e-9)


def fall(t, speed, attack=0.0005):
    return np.minimum(t / attack, 1.0) * np.exp(-t * speed)


def drop(t, start, end, speed):
    """A tone whose pitch falls from start to end, like a drum."""
    return np.sin(2 * np.pi * (end * t + (start - end) * (1 - np.exp(-t * speed)) / speed))


def struck(rng, t, base, count, damping, spread=0.02):
    """Struck metal: overtones that don't fit together."""
    ratios = np.array([1.0, 1.51, 2.27, 2.92, 3.76, 4.85, 6.12, 7.4])[:count]
    out = np.zeros_like(t)
    for i, ratio in enumerate(ratios):
        f = base * ratio * (1 + rng.uniform(-spread, spread))
        out += np.sin(2 * np.pi * f * t + rng.uniform(0, 6)) * np.exp(-t * damping * (1 + 0.5 * i)) / (1 + 0.45 * i)
    return out


def at(total, start, sound):
    out = np.zeros(int(total * RATE))
    first = int(start * RATE)
    part = sound[: max(len(out) - first, 0)]
    out[first : first + len(part)] = part
    return out


def street(rng, dry, amount, seconds, dark=2600):
    """Echoes from the walls of a street, then a tail that gets darker."""
    n = len(dry)
    t = clock(seconds)
    room = noise(rng, seconds, 120, dark, -0.4) * np.exp(-t * 6.0 / seconds) * np.minimum(t / 0.02, 1)
    room += 0.6 * noise(rng, seconds, 80, 600) * np.exp(-t * 4.0 / seconds) * np.minimum(t / 0.05, 1)
    for delay, loud in [(0.047, 9), (0.083, 7), (0.131, 5), (0.212, 3.5)]:
        first = int(delay * rng.uniform(0.93, 1.07) * RATE)
        if first + 60 < len(room):
            room[first : first + 60] += loud * np.hanning(60) * rng.choice([-1, 1])
    size = n + len(room)
    wet = np.fft.irfft(np.fft.rfft(dry, size) * np.fft.rfft(room, size), size)[:n]
    return dry + amount * wet / (np.max(np.abs(wet)) + 1e-9) * np.max(np.abs(dry))


def recorded(name, seconds, speed=1.0, dark=20000, thin=20):
    """A recording, cut or filled up to some length. A speed below 1 is slower and
    deeper. Only what is between `thin` and `dark` is left, in Hz."""
    with wave.open(str(Path(__file__).resolve().parent / "recordings" / f"{name}.wav")) as f:
        sound = np.frombuffer(f.readframes(f.getnframes()), "<i2") / 32767
    if speed != 1.0:
        sound = np.interp(np.arange(0, len(sound) - 1, speed), np.arange(len(sound)), sound)
    n = int(seconds * RATE)
    # Silence behind it, or the end would leak into the start.
    size = max(n, len(sound)) + 4000
    f = np.fft.rfftfreq(size, 1 / RATE)
    shape = 1 / (1 + (thin / np.maximum(f, 1)) ** 4) / (1 + (f / dark) ** 4)
    return np.fft.irfft(np.fft.rfft(sound, size) * shape, size)[:n]


def squash(sound, amount, seconds=0.004):
    """Brings the quiet parts closer to the loud ones. A real shot is one short
    crack, and most of what makes it sound big is far below that."""
    n = int(seconds * RATE)
    loud = np.sqrt(np.convolve(sound**2, np.hanning(n) / np.hanning(n).sum(), "same"))
    return sound / (loud / loud.max() + 0.004) ** amount


def brighten(sound, slope):
    size = len(sound) + 4000
    f = np.fft.rfftfreq(size, 1 / RATE)
    return np.fft.irfft(np.fft.rfft(sound, size) * (np.clip(f, 150, 6000) / 1000) ** slope, size)[: len(sound)]


def write(name, sound, peak, rate=RATE, fade=0.01):
    sound = sound - np.mean(sound)
    sound = sound * peak / np.max(np.abs(sound))
    if fade:
        n = int(fade * rate)
        sound[-n:] *= np.linspace(1, 0, n)
    with wave.open(str(OUT / f"{name}.wav"), "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(rate)
        f.writeframes((sound * 32767).astype("<i2").tobytes())


def versions(name, count, make, peak, seed):
    for i in range(count):
        write(f"{name}_{i + 1}", make(np.random.default_rng(seed + i)), peak)


# Guns

def gunshot(name, takes, seconds, punch, weight, tail, body, bright, speed=1.0, dark=12000):
    """A recorded shot. punch is the pitch of the low thump below it and weight how
    strong that is, body how fast the bang fades, tail how much of the street
    answers."""
    def make(rng):
        t = clock(seconds)
        bang = recorded(f"{name}_{takes.pop(0)}", seconds, speed * rng.uniform(0.985, 1.015), dark)
        bang = squash(brighten(bang, bright), 0.72)
        # The open field it was recorded in makes way for the street.
        bang *= np.exp(-np.maximum(t - 0.012, 0) * body)
        bang = np.tanh(4.0 * bang / np.max(np.abs(bang)))
        low = drop(t, punch * 3.6, punch, 40) * fall(t, 17 / weight, 0.001)
        return street(rng, np.tanh(1.2 * (bang + 0.42 * weight * low)), tail, seconds)
    return make


versions("shot", 4, gunshot("rifle", [1, 2, 3, 4], 0.95, 54, 1.0, 0.20, 17, 0.45), 0.86, 100)
versions("shot_smg", 4, gunshot("smg", [1, 2, 3, 4], 0.6, 76, 0.7, 0.14, 25, 0.15, 1.04), 0.74, 120)
versions("shot_marksman", 3, gunshot("marksman", [1, 2, 3], 1.6, 42, 1.4, 0.28, 9, 0.60, 0.94), 0.95, 140)
versions("shot_pistol", 4, gunshot("pistol", [1, 2, 3, 4], 0.7, 90, 0.7, 0.15, 22, 0.25, 1.02), 0.78, 160)
versions("shot_heavy", 3, gunshot("pistol", [2, 3, 4], 1.0, 58, 1.25, 0.22, 12, 0.35, 0.80), 0.90, 180)


def pumped(rng):
    """The shotgun: a broad boom, and the pump behind it."""
    shot = gunshot("shotgun", [1], 1.5, 46, 1.6, 0.26, 10, 0.20, rng.uniform(0.94, 1.0), 9000)(rng)
    shot /= np.max(np.abs(shot))
    back, forth = (recorded(name, 0.3, rng.uniform(0.80, 0.88), 9000, 200) for name in ["cock", "bolt"])
    for start, part, loud in [(0.21, back, 0.20), (0.40, forth, 0.24)]:
        shot += at(1.5, start, part / np.max(np.abs(part)) * loud)
    return shot


versions("shot_shotgun", 3, pumped, 0.95, 190)


def bolted(takes):
    """The heavy sniper: the deepest and longest bang, then the bolt by hand."""
    def make(rng):
        shot = gunshot("marksman", takes, 2.4, 33, 1.9, 0.36, 6, 0.40, 0.76, 10000)(rng)
        shot /= np.max(np.abs(shot))
        back, forth = (recorded(name, 0.35, rng.uniform(0.70, 0.76), 8000, 160) for name in ["cock", "bolt"])
        for start, part, loud in [(0.42, back, 0.16), (0.82, forth, 0.20)]:
            shot += at(2.4, start, part / np.max(np.abs(part)) * loud)
        return shot
    return make


versions("shot_sniper", 3, bolted([1, 2, 3]), 0.97, 195)


def click(rng, seconds, pitch, damping, grit):
    t = clock(seconds)
    return struck(rng, t, pitch, 6, damping) * 0.6 + grit * noise(rng, seconds, 1500, 8000) * fall(t, 160)


def scrape(rng, seconds, low, high):
    t = clock(seconds)
    ridges = 0.65 + 0.35 * np.sign(np.sin(2 * np.pi * 85 * t))
    return noise(rng, seconds, low, high) * np.sin(np.pi * t / seconds) ** 1.5 * ridges


def one(name, seed, make, peak):
    write(name, make(np.random.default_rng(seed)), peak)


one("mag_out", 201, lambda r: recorded("mag_out", 0.36, 0.95, 9000, 120), 0.5)
one("mag_in", 202, lambda r: recorded("mag_in", 0.4, 0.92, 9000, 90) + 0.35 * at(0.4, 0.06, drop(clock(0.2), 240, 100, 60) * fall(clock(0.2), 36)), 0.45)
one("bolt", 203, lambda r: recorded("bolt", 0.5, 0.95, 5500, 120), 0.32)
one("draw", 204, lambda r: 0.45 * at(0.3, 0.0, scrape(r, 0.13, 500, 3200)) / 3 + 0.6 * at(0.3, 0.06, recorded("cock", 0.2, 1.15, 8000, 200)), 0.2)
one("scope", 205, lambda r: at(0.13, 0.0, click(r, 0.12, 3100, 110, 0.3)) + 0.4 * at(0.13, 0.03, scrape(r, 0.07, 2500, 9000)), 0.2)
one("pin", 206, lambda r: at(0.3, 0.0, click(r, 0.12, 3900, 60, 0.4)) + 0.8 * at(0.3, 0.07, struck(r, clock(0.22), 4700, 5, 24)), 0.35)
one("throw", 207, lambda r: noise(r, 0.24, 300, 2400) * np.sin(np.pi * clock(0.24) / 0.24) ** 2, 0.34)


# What bullets do

def flyby(rng):
    t = clock(0.26)
    out = np.zeros_like(t)
    # The pitch falls as it passes.
    for start, end, loud in [(5200, 1500, 1.0), (7600, 2300, 0.5)]:
        phase = 2 * np.pi * np.cumsum(end + (start - end) / (1 + np.exp((t - 0.045) * 90))) / RATE
        out += loud * np.sin(phase + 1.8 * np.cumsum(noise(rng, 0.26, 30, 900)) / RATE * 700)
    out = 0.35 * out + 0.7 * noise(rng, 0.26, 1500, 9000)
    return out * (fall(t, 26, 0.004) + 1.4 * fall(t, 260))


def stone(rng):
    t = clock(0.4)
    dust = np.zeros_like(t)
    for _ in range(9):
        dust += at(0.4, rng.uniform(0.03, 0.28), noise(rng, 0.02, 2500, 9000) * fall(clock(0.02), 320)) * rng.uniform(0.02, 0.10)
    crack = noise(rng, 0.4, 900, 7500) * fall(t, 120, 0.0003)
    return recorded("stone", 0.4, rng.uniform(1.0, 1.35), 9000, 110) + 0.22 * crack + dust


def sheet_metal(takes):
    def make(rng):
        t = clock(0.45)
        ring = struck(rng, t, rng.uniform(900, 1250), 8, 17)
        return recorded(f"metal_{takes.pop(0)}", 0.45, rng.uniform(0.85, 1.05), 9500, 200) + 0.14 * ring
    return make


versions("impact", 4, stone, 0.5, 300)
versions("impact_metal", 5, sheet_metal([1, 2, 3, 4, 5]), 0.5, 310)
versions("flyby", 3, flyby, 0.6, 320)


def shell(rng):
    """An empty shell that hits the ground, and once more after a hop."""
    pitch = rng.uniform(3300, 4100)
    first = struck(rng, clock(0.3), pitch, 6, 34) + 0.3 * noise(rng, 0.3, 2000, 9000) * fall(clock(0.3), 300)
    again = struck(rng, clock(0.2), pitch * 1.03, 6, 46)
    return first + 0.35 * at(0.3, rng.uniform(0.08, 0.1), again)


versions("shell", 3, shell, 0.4, 330)


# Feet

def step(takes, weight=1.0):
    def make(rng):
        long = 0.32
        t = clock(long)
        heel = drop(t, 150 * rng.uniform(0.9, 1.1), 60, 55) * fall(t, 32 / weight, 0.002)
        # A sole of rubber, so without the sharpest part.
        return recorded(f"step_{takes.pop(0)}", long, rng.uniform(0.90, 0.98) / weight ** 0.25, 4200, 70) + 0.35 * weight * heel
    return make


versions("step", 6, step([1, 2, 3, 4, 5, 6]), 0.31, 400)
versions("land", 3, step([1, 4, 2], 1.9), 0.42, 430)
versions("jump", 2, lambda r: recorded(f"scuff_{r.integers(1, 3)}", 0.2, r.uniform(0.95, 1.1), 4500, 150), 0.3, 440)


def slide(rng):
    t = clock(1.3)
    grit = noise(rng, 1.3, 500, 4200, -0.3) * (0.7 + 0.3 * noise(rng, 1.3, 5, 40))
    low = noise(rng, 1.3, 60, 320)
    return (0.6 * grit + 0.8 * low) * np.minimum(t / 0.03, 1) * np.exp(-t * 2.1)


one("slide", 450, slide, 0.5)


# Knife and wounds

def swing(rng):
    t = clock(0.24)
    shape = np.sin(np.pi * np.minimum(t / 0.2, 1)) ** 3
    return (noise(rng, 0.24, 900, 5000) + 0.6 * noise(rng, 0.24, 3000, 9000) * np.roll(shape, 900)) * shape


versions("slash", 3, swing, 0.42, 500)
one("knife_body", 510, lambda r: 1.2 * recorded("meat_1", 0.22, 1.0, 7000, 90) + 0.5 * drop(clock(0.22), 240, 80, 50) * fall(clock(0.22), 28), 0.7)
one("knife_wall", 511, lambda r: recorded("metal_4", 0.4, 1.1, 11000, 300) + 0.25 * struck(r, clock(0.4), 2300, 7, 20), 0.42)
one("hit", 512, lambda r: drop(clock(0.09), 1900, 950, 60) * fall(clock(0.09), 55) + 0.4 * noise(r, 0.09, 1500, 6000) * fall(clock(0.09), 130), 0.5)
one("headshot", 513, lambda r: struck(r, clock(0.45), 1870, 7, 13) + 0.7 * noise(r, 0.45, 1500, 9000) * fall(clock(0.45), 110) + 0.5 * drop(clock(0.45), 500, 160, 70) * fall(clock(0.45), 40), 0.62)
one("hurt", 514, lambda r: 0.7 * drop(clock(0.25), 210, 70, 40) * fall(clock(0.25), 22) + recorded("meat_2", 0.25, 0.95, 3500, 60), 0.7)


# Grenades

def explosion(rng):
    long = 2.4
    t = clock(long)
    dry = np.tanh(1.8 * (1.1 * noise(rng, long, 40, 1300, -0.5) * fall(t, 7, 0.001) + 1.3 * drop(t, 130, 31, 14) * fall(t, 4.2, 0.001) + noise(rng, long, 1200, 9000) * fall(t, 60, 0.0003)))
    # A shotgun, much slower.
    dry = np.tanh(1.2 * (0.8 * dry + 0.9 * recorded("shotgun_1", long, 0.55, 7000)))
    rubble = np.zeros_like(t)
    for _ in range(40):
        rubble += at(long, 0.15 + rng.exponential(0.4), noise(rng, 0.03, 900, 5000) * fall(clock(0.03), 190)) * rng.uniform(0.01, 0.05)
    return street(rng, dry, 0.5, long, 1500) + rubble


def flashbang(rng):
    t = clock(1.4)
    dry = np.tanh(2 * (noise(rng, 1.4, 700, 12000) * fall(t, 34, 0.0002) + 0.8 * drop(t, 300, 70, 40) * fall(t, 16)))
    dry = 0.6 * dry + 0.8 * recorded("shotgun_1", 1.4, 1.25)
    return street(rng, dry, 0.45, 1.4, 4500)


def smoke(rng):
    t = clock(2.6)
    pop = drop(t, 320, 90, 45) * fall(t, 28)
    return pop + noise(rng, 2.6, 900, 6500) * np.minimum(t / 0.06, 1) * np.exp(-t * 1.7) * 0.45


one("explosion", 600, explosion, 0.95)
one("flashbang", 601, flashbang, 0.95)
one("smoke", 602, smoke, 0.55)
versions("bounce", 3, lambda r: recorded("metal_5", 0.22, r.uniform(1.0, 1.25), 9000, 200) + 0.35 * struck(r, clock(0.22), r.uniform(1050, 1300), 6, 34) + 0.4 * drop(clock(0.22), 500, 190, 80) * fall(clock(0.22), 55), 0.29, 610)
one("ring", 620, lambda r: (np.sin(2 * np.pi * 5200 * clock(2.6)) + 0.5 * np.sin(2 * np.pi * 5217 * clock(2.6))) * np.exp(-clock(2.6) * 1.4), 0.4)


# Portals

def portal(rng, rising=True):
    long = 0.75
    t = clock(long)
    x = t / long if rising else 1 - t / long
    out = np.zeros_like(t)
    for k, detune in enumerate([1.0, 1.007, 1.5, 2.01, 3.02]):
        phase = 2 * np.pi * np.cumsum(110 * detune * 2 ** (1.9 * x ** 0.6)) / RATE
        out += np.sin(phase + 0.9 * np.sin(phase * 0.5)) / (1 + 0.7 * k)
    air = noise(rng, long, 1800, 9000) * x ** 1.5
    pop = drop(t, 260, 60, 30) * fall(t, 16)
    return (0.5 * out + 0.22 * air) * np.minimum(t / 0.012, 1) * np.exp(-t * 4.2) + 0.8 * pop


def portal_pass(rng):
    t = clock(0.5)
    shape = np.sin(np.pi * np.minimum(t / 0.42, 1)) ** 2
    phase = 2 * np.pi * np.cumsum(90 + 240 * shape) / RATE
    return shape * (0.7 * noise(rng, 0.5, 250, 2600) + 0.9 * np.sin(phase + 1.2 * np.sin(2 * phase)))


def fizzle(rng):
    t = clock(0.4)
    crackle = noise(rng, 0.4, 1500, 8000) * (noise(rng, 0.4, 20, 160) > 0.9)
    return drop(t, 380, 75, 14) * fall(t, 9) * np.sign(np.sin(2 * np.pi * 47 * t)) * 0.5 + crackle * fall(t, 7)


one("portal", 700, portal, 0.55)
one("portal_close", 701, lambda r: portal(r, False), 0.45)
one("portal_pass", 702, portal_pass, 0.5)
one("portal_fail", 703, fizzle, 0.45)


# Loops. Whole waves and noise made in one circle start where they end.

def hum(rng):
    t = clock(4.0)
    out = np.zeros_like(t)
    for f, loud in [(55, 1.0), (55.25, 0.8), (110, 0.6), (165.25, 0.35), (220.5, 0.25), (330.25, 0.12)]:
        out += loud * np.sin(2 * np.pi * f * t + 0.5 * np.sin(2 * np.pi * 0.5 * t))
    return out * (0.85 + 0.15 * np.sin(2 * np.pi * 0.75 * t)) + 0.16 * noise(rng, 4.0, 900, 4000)


def city(rng):
    global RATE
    RATE = 22050
    long = 16.0
    t = clock(long)
    out = 1.0 * noise(rng, long, 40, 260, -0.8) + 0.28 * noise(rng, long, 300, 1800, -0.8) * (1 + 0.4 * np.sin(2 * np.pi * t / 8))
    for f, loud in [(60, 0.30), (120, 0.22), (180, 0.08)]:
        out += loud * np.sin(2 * np.pi * f * t)
    # Traffic far away swells and fades.
    out += 0.5 * noise(rng, long, 90, 700, -0.5) * np.maximum(np.sin(2 * np.pi * (t / 16 + 0.1)), 0) ** 4
    RATE = 44100
    return out


write("hum", hum(np.random.default_rng(710)), 0.5, fade=0)
write("city", city(np.random.default_rng(720)), 0.5, 22050, fade=0)


# Signals and buttons

def bell(pitch, seconds, speed=9.0):
    t = clock(seconds)
    return (np.sin(2 * np.pi * pitch * t) + 0.35 * np.sin(2 * np.pi * pitch * 2.0 * t) * np.exp(-t * 6)
            + 0.18 * np.sin(2 * np.pi * pitch * 3.01 * t) * np.exp(-t * 14)) * fall(t, speed, 0.003)


def tune(pitches, each, seconds):
    return sum(at(seconds, i * each, bell(p, seconds)) for i, p in enumerate(pitches))


one("beep", 800, lambda r: np.sin(2 * np.pi * 2350 * clock(0.09)) * fall(clock(0.09), 22, 0.002), 0.35)
one("planted", 801, lambda r: tune([392, 370, 294], 0.15, 1.1) + 0.5 * at(1.1, 0, drop(clock(0.6), 120, 48, 12) * fall(clock(0.6), 7)), 0.42)
one("defused", 802, lambda r: tune([440, 554, 659, 880], 0.10, 1.1), 0.4)
one("round_start", 803, lambda r: tune([294, 440], 0.13, 0.9) + 0.25 * noise(r, 0.9, 1500, 7000) * fall(clock(0.9), 9, 0.03), 0.36)
one("won", 809, lambda r: tune([440, 587], 0.13, 1.8) + sum(0.6 * at(1.8, 0.26, bell(p, 1.5, 3.2)) for p in (587, 740, 880)) + 0.7 * at(1.8, 0.26, drop(clock(0.7), 170, 62, 14) * fall(clock(0.7), 6)), 0.44)
one("lost", 810, lambda r: tune([330, 311], 0.20, 1.8) + sum(0.6 * at(1.8, 0.40, bell(p, 1.3, 3.6)) for p in (233, 277)) + 0.8 * at(1.8, 0.40, drop(clock(0.8), 110, 41, 9) * fall(clock(0.8), 5)), 0.44)
one("kill", 804, lambda r: tune([880, 1319], 0.05, 0.4), 0.42)
one("sensor", 811, lambda r: at(0.42, 0.0, 0.7 * np.sin(2 * np.pi * 1650 * clock(0.07)) * fall(clock(0.07), 26, 0.002)) + at(0.42, 0.11, np.sin(2 * np.pi * 2200 * clock(0.3)) * fall(clock(0.3), 15, 0.002)), 0.4)
one("mark", 805, lambda r: tune([1175, 1760], 0.055, 0.35), 0.35)
one("hover", 807, lambda r: bell(1400, 0.05, 110), 0.12)
one("press", 808, lambda r: bell(760, 0.12, 48) + 0.35 * click(r, 0.12, 2400, 110, 0.4), 0.26)

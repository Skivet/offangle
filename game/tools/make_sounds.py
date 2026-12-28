#!/usr/bin/env python3
"""Writes every sound in game/sounds. Needs numpy: game/tools/make_sounds.py [FOLDER]

Nothing is recorded. Each sound is built from layers: noise shaped by frequency,
struck metal, falling tones, and echoes from the walls of a street. Sounds you
hear often come in several versions, name_1 and up; sound.gd mixes them.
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

def gunshot(seconds, punch, body, tail, bright, clack, weight):
    """punch is the pitch of the low thump, body how fast the bang fades, tail how
    much of the street answers, clack the pitch of the moving parts."""
    def make(rng):
        t = clock(seconds)
        wobble = rng.uniform(0.96, 1.04)
        crack = noise(rng, seconds, 1800, bright, 0.2) * fall(t, 190, 0.0002)
        bang = noise(rng, seconds, 220, 3800, -0.3) * fall(t, body * wobble, 0.0004)
        low = drop(t, punch * 4.2 * wobble, punch, 45) * fall(t, 17 / weight, 0.001)
        parts = struck(rng, t, clack * wobble, 5, 75) * fall(np.maximum(t - 0.018, 0), 40) * (t > 0.018)
        dry = np.tanh(1.5 * (1.0 * crack + 1.25 * bang + 0.75 * weight * low)) + 0.13 * parts
        return street(rng, dry, tail, seconds)
    return make


versions("shot", 4, gunshot(0.95, 52, 34, 0.30, 11000, 1450, 1.0), 0.86, 100)
versions("shot_smg", 4, gunshot(0.6, 74, 52, 0.20, 9500, 1900, 0.7), 0.74, 120)
versions("shot_marksman", 3, gunshot(1.6, 40, 20, 0.46, 12500, 1100, 1.5), 0.95, 140)
versions("shot_pistol", 4, gunshot(0.7, 88, 44, 0.24, 11500, 2300, 0.75), 0.78, 160)


def click(rng, seconds, pitch, damping, grit):
    t = clock(seconds)
    return struck(rng, t, pitch, 6, damping) * 0.6 + grit * noise(rng, seconds, 1500, 8000) * fall(t, 160)


def scrape(rng, seconds, low, high):
    t = clock(seconds)
    ridges = 0.65 + 0.35 * np.sign(np.sin(2 * np.pi * 85 * t))
    return noise(rng, seconds, low, high) * np.sin(np.pi * t / seconds) ** 1.5 * ridges


def one(name, seed, make, peak):
    write(name, make(np.random.default_rng(seed)), peak)


one("mag_out", 201, lambda r: at(0.3, 0.0, click(r, 0.15, 1250, 60, 0.8)) + 0.35 * at(0.3, 0.03, scrape(r, 0.18, 900, 5200)), 0.5)
one("mag_in", 202, lambda r: 0.3 * at(0.32, 0.0, scrape(r, 0.10, 700, 4200)) + at(0.32, 0.10, click(r, 0.2, 820, 48, 1.0) + 0.8 * drop(clock(0.2), 260, 110, 60) * fall(clock(0.2), 38)), 0.6)
one("bolt", 203, lambda r: at(0.36, 0.0, click(r, 0.16, 1500, 55, 1.0)) + 0.3 * at(0.36, 0.02, scrape(r, 0.10, 1200, 7000)) + 1.2 * at(0.36, 0.14, click(r, 0.2, 1080, 42, 1.2)), 0.6)
one("draw", 204, lambda r: 0.6 * at(0.24, 0.0, scrape(r, 0.13, 500, 3200)) + 0.5 * at(0.24, 0.11, click(r, 0.12, 1700, 80, 0.5)), 0.32)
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


def concrete(rng):
    t = clock(0.3)
    dust = np.zeros_like(t)
    for _ in range(9):
        dust += at(0.3, rng.uniform(0.02, 0.2), noise(rng, 0.02, 2500, 9000) * fall(clock(0.02), 320)) * rng.uniform(0.05, 0.3)
    return noise(rng, 0.3, 500, 6500) * fall(t, 95, 0.0003) + 0.7 * drop(t, 420, 170, 90) * fall(t, 60) + dust


def metal_hit(rng):
    t = clock(0.5)
    return struck(rng, t, rng.uniform(900, 1250), 8, 17) + 0.8 * noise(rng, 0.5, 900, 9000) * fall(t, 130, 0.0003)


versions("impact", 4, concrete, 0.5, 300)
versions("impact_metal", 3, metal_hit, 0.5, 310)
versions("flyby", 3, flyby, 0.6, 320)


# Feet

def step(weight=1.0):
    def make(rng):
        long = 0.3
        t = clock(long)
        heel = drop(t, 170 * rng.uniform(0.9, 1.1), 62, 55) * fall(t, 34 / weight, 0.002)
        sole = noise(rng, long, 250, 2400, -0.4) * fall(t, 48, 0.002)
        roll = at(long, rng.uniform(0.045, 0.07), noise(rng, 0.12, 900, 5200) * np.sin(np.pi * clock(0.12) / 0.12) ** 2)
        out = 0.8 * weight * heel + 0.62 * sole + 0.10 * roll
        # A little water on the street.
        out += 0.10 * noise(rng, long, 900, 6500) * np.minimum(t / 0.012, 1) * np.exp(-t * 24)
        return out
    return make


versions("step", 5, step(), 0.5, 400)
versions("land", 3, step(1.8), 0.6, 430)
versions("jump", 2, lambda r: scrape(r, 0.14, 350, 2600) + 0.5 * at(0.14, 0.0, drop(clock(0.14), 150, 80, 50) * fall(clock(0.14), 45)), 0.3, 440)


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
one("knife_body", 510, lambda r: noise(r, 0.22, 200, 2200) * fall(clock(0.22), 38, 0.002) + drop(clock(0.22), 240, 80, 50) * fall(clock(0.22), 28), 0.7)
one("knife_wall", 511, lambda r: struck(r, clock(0.4), 2300, 7, 20) + 0.6 * noise(r, 0.4, 2000, 9000) * fall(clock(0.4), 120), 0.42)
one("hit", 512, lambda r: drop(clock(0.09), 1900, 950, 60) * fall(clock(0.09), 55) + 0.4 * noise(r, 0.09, 1500, 6000) * fall(clock(0.09), 130), 0.5)
one("headshot", 513, lambda r: struck(r, clock(0.45), 1870, 7, 13) + 0.7 * noise(r, 0.45, 1500, 9000) * fall(clock(0.45), 110) + 0.5 * drop(clock(0.45), 500, 160, 70) * fall(clock(0.45), 40), 0.62)
one("hurt", 514, lambda r: drop(clock(0.25), 210, 70, 40) * fall(clock(0.25), 22) + 0.5 * noise(r, 0.25, 150, 1200) * fall(clock(0.25), 32), 0.7)


# Grenades

def explosion(rng):
    long = 2.4
    t = clock(long)
    dry = np.tanh(1.8 * (1.1 * noise(rng, long, 40, 1300, -0.5) * fall(t, 7, 0.001) + 1.3 * drop(t, 130, 31, 14) * fall(t, 4.2, 0.001) + noise(rng, long, 1200, 9000) * fall(t, 60, 0.0003)))
    rubble = np.zeros_like(t)
    for _ in range(40):
        rubble += at(long, 0.15 + rng.exponential(0.4), noise(rng, 0.03, 900, 5000) * fall(clock(0.03), 190)) * rng.uniform(0.01, 0.05)
    return street(rng, dry, 0.5, long, 1500) + rubble


def flashbang(rng):
    t = clock(1.4)
    dry = np.tanh(2 * (noise(rng, 1.4, 700, 12000) * fall(t, 34, 0.0002) + 0.8 * drop(t, 300, 70, 40) * fall(t, 16)))
    return street(rng, dry, 0.45, 1.4, 4500)


def smoke(rng):
    t = clock(2.6)
    pop = drop(t, 320, 90, 45) * fall(t, 28)
    return pop + noise(rng, 2.6, 900, 6500) * np.minimum(t / 0.06, 1) * np.exp(-t * 1.7) * 0.45


one("explosion", 600, explosion, 0.95)
one("flashbang", 601, flashbang, 0.95)
one("smoke", 602, smoke, 0.55)
versions("bounce", 3, lambda r: struck(r, clock(0.22), r.uniform(1050, 1300), 6, 34) + 0.6 * drop(clock(0.22), 500, 190, 80) * fall(clock(0.22), 55), 0.5, 610)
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
one("kill", 804, lambda r: tune([880, 1319], 0.05, 0.4), 0.42)
one("mark", 805, lambda r: tune([1175, 1760], 0.055, 0.35), 0.35)
one("hover", 807, lambda r: bell(1400, 0.05, 110), 0.12)
one("press", 808, lambda r: bell(760, 0.12, 48) + 0.35 * click(r, 0.12, 2400, 110, 0.4), 0.26)

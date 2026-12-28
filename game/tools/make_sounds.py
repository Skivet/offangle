#!/usr/bin/env python3
"""Writes the placeholder sounds in game/sounds. Needs only the standard library."""

import math
import random
import struct
import wave
from pathlib import Path

RATE = 44100
OUT = Path(__file__).resolve().parent.parent / "sounds"


def render(name, seconds, sample, peak):
    data = [sample(i / RATE) for i in range(int(seconds * RATE))]
    scale = peak / max(abs(v) for v in data)
    fade = int(0.004 * RATE)
    frames = b"".join(
        struct.pack("<h", int(32767 * v * scale * min(1.0, (len(data) - i) / fade)))
        for i, v in enumerate(data)
    )
    with wave.open(str(OUT / f"{name}.wav"), "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(RATE)
        f.writeframes(frames)


def noise(seed, cutoff):
    """White noise through a one-pole low-pass filter."""
    rng, state = random.Random(seed), 0.0
    k = 1.0 - math.exp(-2.0 * math.pi * cutoff / RATE)

    def sample():
        nonlocal state
        state += k * (rng.uniform(-1, 1) - state)
        return state

    return sample


def gunshot(seed=1, pitch=55, body_decay=26, tail_decay=7, bass=0.9, bright=9000):
    crack, body, tail = noise(seed, bright), noise(seed + 1, 1400), noise(seed + 2, 500)

    def sample(t):
        thump = math.sin(2 * math.pi * (pitch * t + 2.6 * (1 - math.exp(-t * 38))))
        v = 1.1 * crack() * math.exp(-t * 85)
        v += 2.6 * body() * math.exp(-t * body_decay)
        v += bass * thump * math.exp(-t * 20)
        v += 1.6 * tail() * math.exp(-t * tail_decay) * min(1.0, t * 60)
        return math.tanh(1.8 * v)

    return sample


def ring(partials, decay):
    return lambda t: sum(
        a * math.sin(2 * math.pi * f * t) * math.exp(-t * decay * (1 + f / 9000))
        for f, a in partials
    )


def clicks(times):
    sources = [(at, noise(10 + i, 5000), 90 - 15 * (i % 2)) for i, at in enumerate(times)]

    def sample(t):
        v = 0.0
        for at, source, decay in sources:
            if t >= at:
                s = t - at
                metal = 0.25 * math.sin(2 * math.pi * 1900 * s) + 0.2 * math.sin(2 * math.pi * 730 * s)
                v += (source() + metal) * math.exp(-s * decay)
        return v

    return sample


OUT.mkdir(exist_ok=True)
render("shot", 0.55, gunshot(), 0.85)
render("shot_smg", 0.32, gunshot(50, 80, 42, 13, 0.6, 7000), 0.7)
render("shot_marksman", 1.1, gunshot(60, 42, 17, 3.6, 1.6, 11000), 0.95)
render("shot_pistol", 0.4, gunshot(70, 95, 34, 10, 0.7, 10000), 0.75)
render("hit", 0.06, ring([(1500, 1.0), (2400, 0.5)], 75), 0.5)
render("headshot", 0.28, ring([(2150, 1.0), (3370, 0.7), (5230, 0.45), (7100, 0.2)], 15), 0.6)
render("kill", 0.22, ring([(880, 1.0), (1320, 0.8)], 18), 0.45)
def thud(seed, pitch, decay):
    grit = noise(seed, 1100)
    return lambda t: (
        math.sin(2 * math.pi * pitch * t) + 1.8 * grit()
    ) * math.exp(-t * decay) * min(1.0, t * 400)


render("step", 0.12, thud(20, 95, 42), 0.5)
render("hurt", 0.18, thud(21, 130, 24), 0.7)
def sweep(low, high, seconds, wobble=0.0):
    def sample(t):
        x = t / seconds
        pitch = low * t + (high - low) * t * x / 2
        tone = math.sin(2 * math.pi * pitch + wobble * math.sin(2 * math.pi * 31 * t))
        return tone * math.sin(math.pi * min(1.0, x)) ** 0.6

    return sample


def boom(seed, decay, cutoff):
    low, crack = noise(seed, cutoff), noise(seed + 1, 7000)
    return lambda t: math.tanh(
        5 * low() * math.exp(-t * decay)
        + 1.5 * crack() * math.exp(-t * 40)
        + 0.8 * math.sin(2 * math.pi * (38 * t + 2 * (1 - math.exp(-t * 20)))) * math.exp(-t * decay)
    )


def hiss(seed):
    air = noise(seed, 3500)
    return lambda t: air() * min(1.0, t * 30) * math.exp(-t * 2.2)


render("portal", 0.3, sweep(240, 900, 0.3, 1.5), 0.5)
render("portal_fail", 0.22, sweep(420, 120, 0.22, 3.0), 0.45)
render("portal_pass", 0.35, sweep(180, 420, 0.35, 2.2), 0.4)
render("explosion", 1.3, boom(30, 4.0, 500), 0.95)
render("flashbang", 0.8, boom(32, 9.0, 2500), 0.95)
render("smoke", 1.8, hiss(34), 0.5)
render("bounce", 0.09, ring([(1250, 1.0), (2900, 0.5), (410, 0.8)], 48), 0.5)
render("beep", 0.09, lambda t: math.sin(2 * math.pi * 2350 * t) * min(1.0, t * 400, (0.09 - t) * 200), 0.35)


def notes(pitches, each):
    def sample(t):
        i = min(int(t / each), len(pitches) - 1)
        since = t - i * each
        return sum(math.sin(2 * math.pi * pitches[i] * k * t) / k for k in (1, 2, 3)) * math.exp(-since * 5)

    return sample


def swish(seed, seconds):
    air = noise(seed, 5200)

    def sample(t):
        return air() * math.sin(math.pi * min(t / seconds, 1.0)) ** 2

    return sample


def stab(seed):
    flesh, low = noise(seed, 1800), thud(seed + 1, 150, 30)
    return lambda t: 1.2 * flesh() * math.exp(-t * 45) + low(t)


render("slash", 0.2, swish(40, 0.2), 0.4)
render("knife_body", 0.16, stab(41), 0.7)
render("knife_wall", 0.14, ring([(3150, 1.0), (4700, 0.6), (1900, 0.5)], 40), 0.4)
render("planted", 0.7, notes([523, 523, 392], 0.14), 0.4)
render("defused", 0.8, notes([523, 659, 784], 0.12), 0.4)
render("round_start", 0.5, notes([392, 523], 0.12), 0.35)
render("mark", 0.16, ring([(1180, 1.0), (1770, 0.6)], 26), 0.35)
render("ring", 2.6, lambda t: math.sin(2 * math.pi * 5200 * t) * math.exp(-t * 1.4), 0.4)
# Magazine out, magazine in, bolt back, bolt forward.
render("reload", 2.3, clicks([0.35, 1.25, 1.85, 2.02]), 0.5)


def scrape(seed):
    grit, low = noise(seed, 2600), noise(seed + 1, 320)
    return lambda t: (0.5 * grit() * (0.7 + 0.3 * math.sin(t * 61)) + low()) * min(t / 0.03, 1.0) * math.exp(-t * 1.9)


render("slide", 1.4, scrape(80), 0.5)

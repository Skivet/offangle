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


def gunshot():
    crack, body, tail = noise(1, 9000), noise(2, 1400), noise(3, 500)

    def sample(t):
        thump = math.sin(2 * math.pi * (55 * t + 2.6 * (1 - math.exp(-t * 38))))
        v = 1.1 * crack() * math.exp(-t * 85)
        v += 2.6 * body() * math.exp(-t * 26)
        v += 0.9 * thump * math.exp(-t * 20)
        v += 1.6 * tail() * math.exp(-t * 7) * min(1.0, t * 60)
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
render("hit", 0.06, ring([(1500, 1.0), (2400, 0.5)], 75), 0.5)
render("headshot", 0.28, ring([(2150, 1.0), (3370, 0.7), (5230, 0.45), (7100, 0.2)], 15), 0.6)
render("kill", 0.22, ring([(880, 1.0), (1320, 0.8)], 18), 0.45)
# Magazine out, magazine in, bolt back, bolt forward.
render("reload", 2.3, clicks([0.35, 1.25, 1.85, 2.02]), 0.5)

// Pictures for posters, murals and billboards. All shapes, no textures.

float art_hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float below(float d) {
	float blur = fwidth(d) + 0.0001;
	return 1.0 - smoothstep(-blur, blur, d);
}

// Characters of our own script, as on the neon signs. p from 0 to 1.
float glyph(vec2 p, float seed) {
	if (min(p.x, p.y) < 0.0 || max(p.x, p.y) > 1.0) {
		return 0.0;
	}
	vec2 g = p * 2.0;
	float on = 0.0;
	for (float i = 0.0; i < 3.0; i += 1.0) {
		float row = step(0.3, art_hash(vec2(seed, i)));
		on = max(on, row * below(abs(g.y - i * 0.86 - 0.14) - 0.11));
		vec2 span = art_hash(vec2(seed, i + 4.0)) < 0.5 ? vec2(0.0, 1.1) : art_hash(vec2(seed, i + 8.0)) < 0.6 ? vec2(0.9, 2.0) : vec2(0.0, 2.0);
		on = max(on, below(abs(g.x - i * 0.86 - 0.14) - 0.11) * step(span.x, g.y) * step(g.y, span.y));
	}
	return on;
}

// p from 0 to 1, wide is its width over its height.
vec3 art(vec2 p, float wide, float luck, vec3 light) {
	float kind = floor(luck * 5.0);
	float tone = fract(luck * 37.0);
	vec3 ink = vec3(0.030, 0.035, 0.085);
	vec3 paper = tone < 0.5 ? vec3(0.80, 0.77, 0.74) : vec3(0.62, 0.70, 0.78);
	vec3 warm = tone < 0.5 ? vec3(0.95, 0.42, 0.16) : vec3(0.98, 0.68, 0.20);
	vec2 c = vec2((p.x - 0.5) * wide, p.y - 0.5);
	vec3 col;
	if (kind < 1.0) {
		// A sun over the sea.
		col = mix(light * 0.75 + 0.05, vec3(0.10, 0.06, 0.24), smoothstep(0.2, 1.0, p.y));
		float d = length(c - vec2(0.0, 0.05));
		float bars = step(0.32, fract(p.y * 13.0)) + step(0.55, p.y);
		col = mix(col, mix(vec3(1.0, 0.30, 0.42), vec3(1.0, 0.78, 0.30), smoothstep(0.3, 0.8, p.y)), below(d - 0.27) * min(bars, 1.0));
		float wave = 0.24 + 0.03 * sin(c.x * 14.0) + 0.02 * sin(c.x * 31.0 + 2.0);
		col = mix(col, ink, below(p.y - wave));
		col = mix(col, light * 0.7, below(abs(p.y - wave + 0.06) - 0.008) + below(abs(p.y - wave + 0.12) - 0.006));
	} else if (kind < 2.0) {
		// A helmet with a bright visor.
		col = mix(warm, warm * 0.55, step(0.5, fract((c.x + c.y) * 5.0)) * 0.35);
		float head = length(vec2(c.x * 1.12, max(abs(c.y - 0.02) - 0.08, 0.0))) - 0.24;
		col = mix(col, ink, below(head - 0.022));
		col = mix(col, paper, below(head));
		col = mix(col, ink, below(max(abs(c.x) - 0.215, abs(c.y - 0.04) - 0.07)));
		col = mix(col, light, below(max(abs(c.x + 0.03) - 0.15, abs(c.y - 0.05) - 0.026)));
		col = mix(col, ink, below(max(abs(c.x) - 0.10, abs(c.y + 0.14) - 0.012)));
		col = mix(col, ink, below(max(abs(c.x) - 0.17, c.y + 0.30)));
	} else if (kind < 3.0) {
		// Mountains under a moon.
		col = mix(vec3(0.10, 0.12, 0.30), light * 0.55 + 0.08, smoothstep(0.9, 0.2, p.y));
		col = mix(col, paper, below(length(c - vec2(0.12, 0.22)) - 0.11));
		float far = 0.42 + 0.16 * abs(fract(c.x * 1.9 + 0.3) - 0.5) * 2.0;
		float close = 0.16 + 0.26 * abs(fract(c.x * 1.3 + tone) - 0.5) * 2.0;
		col = mix(col, light * 0.30 + vec3(0.02, 0.03, 0.10), below(p.y - far));
		col = mix(col, ink, below(p.y - close));
	} else if (kind < 4.0) {
		// Rings, like a portal.
		col = ink;
		float d = length(c * vec2(1.25, 1.0));
		col = mix(col, light, below(abs(d - 0.34) - 0.028) + 0.35 * below(abs(d - 0.24) - 0.010));
		col = mix(col, warm, below(abs(d - 0.14) - 0.045));
		col = mix(col, paper, below(max(abs(c.x + c.y * 0.6) - 0.018, d - 0.44)));
	} else {
		// Blocks of color.
		col = paper;
		col = mix(col, light * 0.8, step(p.y, 0.62) * step(0.10, p.x) * step(p.x, 0.62));
		col = mix(col, ink, step(0.42, p.y) * step(p.y, 0.86) * step(0.46, p.x) * step(p.x, 0.90));
		col = mix(col, warm, below(length(c - vec2(-0.05, 0.02)) - 0.13));
	}
	// A title in our script.
	float at = (p.x - 0.12) / 0.76 * 4.0;
	if (at > 0.0 && at < 4.0) {
		float mark = glyph(vec2(fract(at) * 1.35, (p.y - 0.06) / 0.10), floor(at) + luck * 90.0);
		col = mix(col, kind > 3.5 ? ink : paper, mark);
	}
	return col;
}

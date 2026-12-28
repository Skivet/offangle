shader_type sky;

// Night over the city, with a large moon and clouds lit from below. Nothing moves, so it costs nothing.

float hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

float cloud(vec2 p) {
	float n = 0.0;
	float size = 0.5;
	for (int i = 0; i < 5; i++) {
		n += noise(p) * size;
		p = p * 2.03 + vec2(1.7, 4.1);
		size *= 0.5;
	}
	return n;
}

void sky() {
	float h = clamp(EYEDIR.y, 0.0, 1.0);
	vec3 color = mix(vec3(0.62, 0.24, 0.50), vec3(0.24, 0.17, 0.44), smoothstep(0.0, 0.22, h));
	color = mix(color, vec3(0.045, 0.06, 0.17), smoothstep(0.12, 0.75, h));
	// Stars.
	vec2 grid = EYEDIR.xz / (h + 0.35) * 90.0;
	float star = step(0.985, hash(floor(grid))) * smoothstep(0.22, 0.05, length(fract(grid) - 0.5));
	color += star * smoothstep(0.25, 0.6, h) * 0.6;
	float moon = dot(EYEDIR, LIGHT0_DIRECTION);
	float near = clamp(moon, 0.0, 1.0);
	float face = smoothstep(0.9958, 0.9961, moon);
	vec3 pale = vec3(0.86, 0.90, 1.0) * (0.86 + 0.14 * smoothstep(0.35, 0.65, noise(EYEDIR.xy * 26.0)));
	color = mix(color, pale, face);
	color += vec3(0.30, 0.34, 0.60) * (pow(near, 14.0) * 0.30 + pow(near, 180.0) * 0.45) * (1.0 - face);
	vec2 p = EYEDIR.xz / (h + 0.22) * vec2(1.3, 1.7);
	float body = cloud(p);
	float above = cloud(p + LIGHT0_DIRECTION.xz * 0.18);
	float cover = smoothstep(0.50, 0.64, body) * smoothstep(0.02, 0.16, h);
	float lit = smoothstep(-0.05, 0.07, body - above);
	vec3 below = mix(vec3(0.46, 0.20, 0.46), vec3(0.13, 0.13, 0.30), smoothstep(0.05, 0.5, h));
	color = mix(color, mix(below, below + vec3(0.10, 0.12, 0.20), lit), cover * 0.8);
	COLOR = color;
}

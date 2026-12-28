shader_type spatial;

// Guns: soft tones, the city's gleam and glowing traces. A skin sets the colors.

uniform vec3 color : source_color = vec3(0.3);
uniform vec3 trace : source_color = vec3(0.2, 0.8, 1.0);
uniform float traces = 0.0;
uniform float metal = 0.5;
uniform float light_out = 0.0;
// In your own hands, drawn as if closer, so walls don't cut into it.
uniform float clip_scale = 1.0;

varying vec3 at;
varying vec3 flat_normal;

void vertex() {
	at = VERTEX;
	flat_normal = NORMAL;
	Z_CLIP_SCALE = clip_scale;
}

float line(float d, float width) {
	float blur = fwidth(d);
	return 1.0 - smoothstep(width, width + blur * 1.5, abs(d));
}

float hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

// Conductors that run along the gun and change lanes at an angle.
float conductors(vec2 p) {
	float on = 0.0;
	float cell = floor(p.x / 4.0);
	float x = p.x - cell * 4.0;
	for (float lane = 0.0; lane < 3.0; lane += 1.0) {
		float from = lane * 1.8 - 1.6 + floor(hash(vec2(cell, lane)) * 2.0) * 0.8;
		float to = lane * 1.8 - 1.6 + floor(hash(vec2(cell + 1.0, lane)) * 2.0) * 0.8;
		float y = mix(from, to, clamp((x - 1.4) / 0.8, 0.0, 1.0));
		on = max(on, line(p.y - y, 0.06) * step(0.22, hash(vec2(cell, lane + 9.0))));
		on = max(on, line(length(vec2(x - 0.5, p.y - from)) - 0.20, 0.07) * step(0.5, hash(vec2(cell, lane + 5.0))));
	}
	return on;
}

void fragment() {
	vec3 c = color;
	float lit_up = 0.0;
	if (traces > 0.0) {
		vec2 p = vec2(at.z, at.y) * 62.0;
		float side = smoothstep(0.8, 0.95, abs(flat_normal.x));
		float near = clamp(1.4 - fwidth(p.x) * 1.6, 0.0, 1.0);
		lit_up = conductors(p) * side * near * traces;
		c = mix(c, trace, lit_up);
	}
	ALBEDO = c;
	ROUGHNESS = 0.5;
	SPECULAR = 0.3;
	// A painted reflection: moonlight above, neon below.
	vec3 mirrored = (INV_VIEW_MATRIX * vec4(reflect(-VIEW, NORMAL), 0.0)).xyz;
	float sky = smoothstep(0.05, 0.35, mirrored.y) * (1.0 - 0.5 * smoothstep(0.45, 0.7, mirrored.y));
	EMISSION = c * (light_out + 0.75 * lit_up) + metal * (c + 0.12) * (sky * vec3(0.40, 0.48, 0.72) + smoothstep(-0.1, -0.5, mirrored.y) * vec3(0.34, 0.08, 0.30));
}

void light() {
	float lit = smoothstep(-0.05, 0.25, dot(NORMAL, LIGHT)) * ATTENUATION;
	DIFFUSE_LIGHT += mix(vec3(0.18, 0.19, 0.28) * float(LIGHT_IS_DIRECTIONAL), vec3(1.0), lit) * LIGHT_COLOR / PI;
	float gleam = pow(clamp(dot(NORMAL, normalize(LIGHT + VIEW)), 0.0, 1.0), 60.0);
	SPECULAR_LIGHT += smoothstep(0.3, 0.6, gleam) * lit * metal * LIGHT_COLOR / PI;
}

shader_type spatial;
render_mode unshaded, shadows_disabled, fog_disabled;

// Towers far away: dark blocks with lit windows that sink into the haze.

uniform vec3 color : source_color = vec3(0.07, 0.08, 0.16);
uniform vec3 haze : source_color = vec3(0.42, 0.20, 0.44);
uniform float far = 0.4;
uniform float luck = 0.0;

varying vec3 at;
varying vec3 out_dir;
varying float height;

void vertex() {
	at = VERTEX;
	out_dir = NORMAL;
	height = (MODEL_MATRIX * vec4(VERTEX, 1.0)).y;
}

float hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

void fragment() {
	float side = abs(out_dir.x) > abs(out_dir.z) ? at.z : at.x;
	vec3 c = color * (abs(out_dir.x) > abs(out_dir.z) ? 0.8 : 1.15);
	if (abs(out_dir.y) < 0.5) {
		vec2 p = vec2(side / 1.5, at.y / 2.4) + luck * 40.0;
		vec2 cell = floor(p);
		vec2 in_cell = fract(p);
		float pane = step(0.18, in_cell.x) * step(in_cell.x, 0.82) * step(0.3, in_cell.y) * step(in_cell.y, 0.78);
		// Whole floors are often lit together.
		float on = step(0.70, hash(cell + 0.5) * 0.65 + hash(vec2(cell.y, luck * 90.0)) * 0.35);
		float tint = hash(cell * 1.7 + 3.0);
		vec3 lamp = tint < 0.55 ? vec3(1.0, 0.72, 0.38) : tint < 0.85 ? vec3(0.45, 0.80, 1.0) : vec3(1.0, 0.35, 0.65);
		c = mix(c, lamp * 0.75, pane * on);
	}
	float deep = clamp(far + 0.45 * exp(-max(height, 0.0) * 0.05), 0.0, 0.9);
	ALBEDO = mix(c, haze, deep);
}

shader_type spatial;
render_mode unshaded, blend_add, cull_back, depth_draw_never, shadows_disabled;

// The burst when a portal opens: a fractal star that grows out of the middle,
// past the rim, and dissolves. It folds the wall into eight mirrored slices and
// then folds each slice onto itself, again and again, at a smaller size.

uniform vec3 color : source_color = vec3(0.2, 0.6, 1.0);
/// From 0 to 1.
uniform float age = 0.0;
/// Turns the star, so that no two look the same.
uniform float turn = 0.0;
uniform sampler2D depth_texture : hint_depth_texture, repeat_disable, filter_nearest;

const float SIZE = 1.9;
const int FOLDS = 6;
const float SHRINK = 1.5;

void fragment() {
	vec2 p = (UV * 2.0 - 1.0) * SIZE;
	float r = length(p);

	// Only on the wall itself. Past a corner it would give the portal away.
	float on_wall = 1.0;
	if (r > 1.0) {
		vec4 behind = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, texture(depth_texture, SCREEN_UV).x, 1.0);
		if (dot(VERTEX - behind.xyz / behind.w, NORMAL) > 0.06) {
			on_wall = 0.0;
		}
	}

	float slice = TAU / 8.0;
	float angle = abs(mod(atan(p.y, p.x) + turn, slice) - slice / 2.0);
	vec2 z = r * 0.62 * vec2(cos(angle), sin(angle));
	// The folds turn a little over time, so the pattern unfolds as it grows.
	float bend = 0.62 + 0.35 * age;
	mat2 tilt = mat2(vec2(cos(bend), sin(bend)), vec2(-sin(bend), cos(bend)));
	// Lines never get thinner than a pixel, which would flicker.
	float pixel = fwidth(r) * 0.5;
	float scale = 1.0;
	float loud = 1.0;
	float lines = 0.0;
	float nearest = 9.0;
	for (int i = 0; i < FOLDS; i++) {
		z = tilt * (abs(z) - vec2(0.62, 0.27)) * SHRINK;
		scale *= SHRINK;
		float width = 0.026 * pow(0.78, float(i));
		float shown = max(width, pixel);
		float line = min(shown / (abs(z.y) / scale + shown * 0.4), 2.5) / 2.5;
		lines = max(lines, line * line * loud * width / shown);
		nearest = min(nearest, length(z));
		loud *= 0.86;
	}

	float grown = 1.0 - pow(1.0 - age, 3.0);
	float front = 0.25 + grown * (SIZE - 0.15);
	float wave = exp(-abs(r - front) * 9.0);
	float glow = lines * 2.4 * smoothstep(front + 0.02, front - 0.25, r) * (0.45 + 0.55 * smoothstep(front - 1.2, front, r));
	glow += wave * 0.22;
	glow *= pow(1.0 - age, 0.9) * smoothstep(SIZE, SIZE * 0.82, r);
	// The way through is clear again after a moment.
	glow *= r < 1.0 ? smoothstep(0.30, 0.10, age) : 1.0;
	// Neighboring colors, from fold to fold.
	vec3 tint = color * (0.75 + 0.6 * cos(nearest * 2.2 + vec3(0.0, 2.1, 4.2)));
	ALBEDO = (max(tint, color * 0.4) * glow * 4.0 + vec3(glow * glow * (0.12 + wave) * 0.9)) * on_wall;
}

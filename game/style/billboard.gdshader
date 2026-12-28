shader_type spatial;
render_mode unshaded, shadows_disabled, cull_back;

// Large screens over the streets. Their picture changes slowly.

#include "res://style/art.gdshaderinc"

uniform vec3 light : source_color = vec3(1.0, 0.2, 0.5);
uniform float luck = 0.0;
uniform float wide = 1.6;

void fragment() {
	vec2 p = vec2(UV.x, 1.0 - UV.y);
	float turn = TIME / 9.0 + luck * 7.0;
	float now = floor(turn);
	// The next picture slides in, line by line.
	float change = smoothstep(0.93, 1.0, fract(turn));
	float next = step(1.0 - change, fract(p.y * 6.0));
	vec3 c = art(p, wide, fract((now + next) * 0.2 + 0.03 + luck), light);
	// Rows of lamps, only visible from close by.
	vec2 dots = fract(p * vec2(wide, 1.0) * 110.0) - 0.5;
	float near = clamp(1.3 - fwidth(p.y) * 160.0, 0.0, 1.0);
	c *= 1.0 - near * 0.45 * smoothstep(0.25, 0.5, max(abs(dots.x), abs(dots.y)));
	c *= 0.96 + 0.04 * sin(p.y * 9.0 - TIME * 1.7);
	vec2 rim = min(p, 1.0 - p) * vec2(wide, 1.0);
	c = mix(vec3(0.02, 0.02, 0.04), c, step(0.025, min(rim.x, rim.y)));
	ALBEDO = c * 0.95;
}

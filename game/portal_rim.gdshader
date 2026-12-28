shader_type spatial;
render_mode unshaded, blend_add, cull_back, depth_draw_never, shadows_disabled;

// The glowing edge of a portal, on a quad larger than the opening.

uniform vec3 color : source_color = vec3(0.2, 0.6, 1.0);
uniform float opened = 1.0;
const float SIZE = 1.25;

void fragment() {
	vec2 p = (UV * 2.0 - 1.0) * SIZE;
	float r = length(p);
	float angle = atan(p.y, p.x);
	float flicker = 0.03 * sin(angle * 5.0 + TIME * 4.0) + 0.02 * sin(angle * 9.0 - TIME * 6.0);
	float edge = abs(r - 1.0 - flicker * 0.4);
	float glow = smoothstep(0.09, 0.0, edge) * 1.6 + smoothstep(0.24, 0.0, edge) * 0.45;
	// Keep the opening itself clear.
	glow *= smoothstep(0.90, 0.99, r) * opened;
	ALBEDO = color * glow;
}

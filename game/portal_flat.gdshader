shader_type spatial;
render_mode unshaded, shadows_disabled;

// A closed portal, and portals seen through other portals.

uniform vec3 color : source_color = vec3(0.2, 0.6, 1.0);

void fragment() {
	vec2 p = UV * 2.0 - 1.0;
	float r = length(p);
	if (r > 1.0) {
		discard;
	}
	float swirl = sin(atan(p.y, p.x) * 3.0 + r * 9.0 - TIME * 2.5) * 0.5 + 0.5;
	ALBEDO = color * mix(0.10, 0.55, swirl * r) + color * smoothstep(0.75, 1.0, r) * 0.8;
}

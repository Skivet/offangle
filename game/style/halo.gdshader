shader_type spatial;
render_mode unshaded, blend_add, depth_draw_never, shadows_disabled, cull_disabled;

// The damp air around a sign or a lamp.

const int MAX_HOLES = 40;
uniform int hole_count = 0;
uniform vec3 hole_center[MAX_HOLES];
uniform vec3 color : source_color = vec3(0.5);

varying vec3 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

void fragment() {
	for (int i = 0; i < hole_count; i++) {
		if (distance(world, hole_center[i]) < 1.5) {
			discard;
		}
	}
	float near = clamp(1.0 - length(UV * 2.0 - 1.0), 0.0, 1.0);
	// Flat quads vanish when seen from the side.
	ALBEDO = color * near * near * 0.30 * smoothstep(0.0, 0.4, abs(dot(NORMAL, VIEW)));
}

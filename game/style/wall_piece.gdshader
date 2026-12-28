shader_type spatial;
render_mode cull_disabled;

// Signs and lamps on the walls. They make room for portals.

const int MAX_HOLES = 40;
uniform int hole_count = 0;
uniform vec3 hole_center[MAX_HOLES];

varying vec3 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

uniform vec3 color : source_color = vec3(0.5);
uniform vec3 shade : source_color = vec3(0.62, 0.62, 0.86);
uniform vec3 edge : source_color = vec3(1.0, 0.4, 0.2);
uniform float edge_strength = 1.0;
uniform float metal = 0.0;
uniform float hit = 0.0;
uniform float light_out = 0.0;

void fragment() {
	for (int i = 0; i < hole_count; i++) {
		if (distance(world, hole_center[i]) < 1.5) {
			discard;
		}
	}
	ALBEDO = color;
	ROUGHNESS = mix(0.9, 0.35, metal);
	SPECULAR = 0.2;
	float rim = pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 2.6);
	EMISSION = edge * smoothstep(0.38, 0.85, rim) * edge_strength + vec3(1.0, 0.9, 0.8) * hit + color * light_out;
}

void light() {
	float facing = dot(NORMAL, LIGHT);
	float lit = smoothstep(-0.02, 0.18, facing) * smoothstep(0.1, 0.6, ATTENUATION);
	vec3 tone = mix(shade * 0.35, vec3(1.0), lit);
	if (!LIGHT_IS_DIRECTIONAL) {
		tone = vec3(lit);
	}
	DIFFUSE_LIGHT += tone * LIGHT_COLOR / PI;
	float gleam = pow(clamp(dot(NORMAL, normalize(LIGHT + VIEW)), 0.0, 1.0), 40.0);
	SPECULAR_LIGHT += smoothstep(0.35, 0.5, gleam) * lit * metal * 0.6 * LIGHT_COLOR / PI;
}

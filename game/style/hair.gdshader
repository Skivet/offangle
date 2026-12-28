shader_type spatial;

#include "people.gdshaderinc"

// Hair, made of single locks. Painted into the models: red runs from root to
// tip, green across a lock, and blue differs for every lock.
uniform vec3 tip : source_color = vec3(0.8);
uniform vec3 shine : source_color = vec3(1.0);

varying vec3 spot;
varying float ring;

void vertex() {
	spot = VERTEX;
	// A band of light around the head, which moves a little with the eye.
	vec3 eye = normalize((inverse(MODEL_MATRIX) * vec4(CAMERA_POSITION_WORLD, 1.0)).xyz - vec3(0.0, 0.05, 0.0));
	ring = 0.062 + 0.030 * eye.y;
	// Light falls onto the whole head rather than onto every lock.
	vec3 whole = normalize(vec3(VERTEX.x, max(VERTEX.y, -0.02) + 0.02, VERTEX.z));
	NORMAL = normalize(mix(NORMAL, whole, 0.45));
}

void fragment() {
	if (faded(FRAGCOORD.xy)) {
		discard;
	}
	float along = COLOR.r;
	float across = abs(COLOR.g * 2.0 - 1.0);
	float own = COLOR.b;
	vec3 base = color * (0.80 + 0.30 * own);
	base = mix(base * vec3(0.50, 0.48, 0.60), base, smoothstep(0.02, 0.38, along));
	base = mix(base, tip, 0.55 * smoothstep(0.55, 1.0, along));
	// Thin strands, and dark gaps between the locks.
	float strands = sin((COLOR.g + own) * 26.0) * 0.5 + 0.5;
	base *= 1.0 - 0.16 * smoothstep(0.55, 0.95, strands) * (1.0 - across);
	base *= 1.0 - 0.42 * smoothstep(0.70, 1.0, across);
	// Every lock catches the light at its own height.
	float height = spot.y - ring - (own - 0.5) * 0.016;
	float band = smoothstep(0.024, 0.0, abs(height + across * 0.006));
	base = mix(base, shine, 0.30 * band * (0.65 + 0.35 * strands) * (1.0 - smoothstep(0.45, 0.90, across)));
	ALBEDO = base;
	ROUGHNESS = 0.8;
	SPECULAR = 0.2;
	// The inside of the hair stays dark.
	float outside = smoothstep(-0.1, 0.3, dot(NORMAL, normalize((VIEW_MATRIX * MODEL_MATRIX * vec4(spot.x, 0.0, spot.z, 0.0)).xyz)));
	ALBEDO *= mix(0.45, 1.0, outside);
	EMISSION = glow(NORMAL, VIEW, ALBEDO) * outside;
}

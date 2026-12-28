shader_type spatial;
render_mode unshaded, depth_draw_never, shadows_disabled, cull_disabled;

// Small puffs of dust that thin out as they grow. They stay faint and low, so
// that nobody can hide in them.

uniform vec3 tint : source_color = vec3(0.62, 0.60, 0.68);

varying vec2 spot;
varying float above;
// Age from 0 to 1, a random number, how thick it is, and its height.
varying flat vec4 puff;

float random(vec2 cell) {
	return fract(sin(dot(cell, vec2(127.1, 311.7))) * 43758.5453);
}

float cloudy(vec2 p) {
	vec2 cell = floor(p);
	vec2 f = smoothstep(0.0, 1.0, p - cell);
	return mix(mix(random(cell), random(cell + vec2(1.0, 0.0)), f.x), mix(random(cell + vec2(0.0, 1.0)), random(cell + vec2(1.0, 1.0)), f.x), f.y);
}

void vertex() {
	float size = length(MODEL_MATRIX[0].xyz);
	spot = VERTEX.xy;
	puff = INSTANCE_CUSTOM;
	above = puff.w + VERTEX.y * size;
	mat4 turned = mat4(INV_VIEW_MATRIX[0] * size, INV_VIEW_MATRIX[1] * size, INV_VIEW_MATRIX[2] * size, MODEL_MATRIX[3]);
	MODELVIEW_MATRIX = VIEW_MATRIX * turned;
}

void fragment() {
	float r = length(spot);
	vec2 p = spot * 2.2 + vec2(puff.y * 60.0, puff.y * 23.0);
	float lumps = cloudy(p) * 0.65 + cloudy(p * 2.3) * 0.35;
	float body = smoothstep(0.0, 0.55, 1.0 - r + (lumps - 0.55) * 0.9 * r);
	body *= 1.0 - smoothstep(0.80, 1.0, r);
	// It has no hard line where it meets the ground, and none in front of your eyes.
	body *= smoothstep(0.0, 0.10, above) * smoothstep(0.35, 0.9, -VERTEX.z);
	ALBEDO = tint;
	ALPHA = body * puff.z * (1.0 - puff.x) * (1.0 - puff.x);
}

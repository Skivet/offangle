// People: two soft tones, a cool shadow, and an edge light in the color of the
// team, which no skin can change.

uniform vec3 color : source_color = vec3(0.5);
uniform vec3 shade : source_color = vec3(0.62, 0.62, 0.86);
uniform vec3 edge : source_color = vec3(1.0, 0.4, 0.2);
uniform float edge_strength = 1.0;
uniform float metal = 0.0;
uniform float hit = 0.0;
uniform float light_out = 0.0;
// How gently light turns into shadow.
uniform float soft = 0.0;
// Right after a respawn, people can't be hurt and are see-through.
uniform float fade = 0.0;

bool faded(vec2 pixel) {
	return fract(52.9829189 * fract(dot(floor(pixel), vec2(0.06711056, 0.00583715)))) < fade;
}

vec3 glow(vec3 normal, vec3 view, vec3 base) {
	float rim = pow(1.0 - clamp(dot(normal, view), 0.0, 1.0), 2.6);
	return edge * smoothstep(0.38, 0.85, rim) * edge_strength + vec3(1.0, 0.9, 0.8) * hit + base * light_out;
}

void light() {
	float facing = dot(NORMAL, LIGHT);
	float turned = smoothstep(-0.02 - soft, 0.18 + soft, facing);
	float lit = turned * smoothstep(0.1, 0.6, ATTENUATION);
	vec3 tone = mix(shade * 0.35, vec3(1.0), lit);
	// Where light turns into shadow, the color is richer, as if painted.
	tone *= mix(vec3(1.0), 0.72 + 0.56 * ALBEDO / max(max(ALBEDO.r, max(ALBEDO.g, ALBEDO.b)), 0.02), 4.0 * turned * (1.0 - turned));
	if (!LIGHT_IS_DIRECTIONAL) {
		tone = vec3(lit);
	}
	DIFFUSE_LIGHT += tone * LIGHT_COLOR / PI;
	float gleam = pow(clamp(dot(NORMAL, normalize(LIGHT + VIEW)), 0.0, 1.0), 40.0);
	SPECULAR_LIGHT += smoothstep(0.35, 0.5, gleam) * lit * metal * 0.6 * LIGHT_COLOR / PI;
}

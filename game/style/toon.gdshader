shader_type spatial;

#include "people.gdshaderinc"

// Painted into the models: red is how much light gets there, and green how
// little of a second color lies on top. White changes nothing.
uniform vec3 paint_dark : source_color = vec3(0.6, 0.5, 0.62);
uniform vec3 paint_over : source_color = vec3(1.0);
// Your own arms are drawn as if closer, so walls don't cut into them.
uniform float clip_scale = 1.0;

void vertex() {
	Z_CLIP_SCALE = clip_scale;
}

void fragment() {
	if (faded(FRAGCOORD.xy)) {
		discard;
	}
	ALBEDO = mix(paint_over, color * mix(paint_dark, vec3(1.0), COLOR.r), COLOR.g);
	ROUGHNESS = mix(0.9, 0.35, metal);
	SPECULAR = 0.2;
	EMISSION = glow(NORMAL, VIEW, ALBEDO);
}

shader_type canvas_item;

// The game behind an open menu page: out of focus and darker.

uniform sampler2D screen : hint_screen_texture, filter_linear_mipmap;
uniform float amount : hint_range(0.0, 1.0) = 0.0;
uniform vec3 ink : source_color = vec3(0.035, 0.045, 0.085);

void fragment() {
	// Several samples of a small version hide its blocks.
	float level = 4.5 * amount;
	vec2 far = SCREEN_PIXEL_SIZE * exp2(level) * 0.75;
	vec3 c = textureLod(screen, SCREEN_UV, level).rgb * 0.28;
	for (int i = 0; i < 8; i++) {
		float angle = float(i) * 0.7853982 + 0.3;
		c += textureLod(screen, SCREEN_UV + vec2(cos(angle), sin(angle)) * far, level).rgb * 0.09;
	}
	// Darkest behind the navigation on the left.
	float left = 1.0 - smoothstep(0.0, 0.42, UV.x);
	float dark = max(mix(0.12, 0.62, amount), left * 0.86);
	COLOR = vec4(mix(c, ink, dark), 1.0);
}

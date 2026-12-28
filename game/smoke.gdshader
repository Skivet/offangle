shader_type spatial;
render_mode unshaded, cull_front, depth_test_disabled, depth_draw_never, shadows_disabled;

// Marches through the volume that the game itself uses to decide who can see
// whom, so what looks hidden is hidden.

const int STEPS = 44;
const int MAX_GAPS = 4;
const int MAX_TUNNELS = 12;
const float GAP_RADIUS = 4.3;

uniform sampler3D volume : filter_linear, repeat_disable;
uniform sampler3D noise : filter_linear, repeat_enable;
uniform sampler2D depth_texture : hint_depth_texture, filter_nearest, repeat_disable;
uniform vec3 corner;
uniform vec3 size;
uniform float reach;
uniform float front;
uniform float left_over = 1.0;
uniform int gap_count = 0;
uniform vec4 gaps[MAX_GAPS];
// Holes that bullets leave for a moment: start with width, and end.
uniform int tunnel_count = 0;
uniform vec4 tunnel_from[MAX_TUNNELS];
uniform vec3 tunnel_to[MAX_TUNNELS];
uniform vec3 light : source_color = vec3(0.86, 0.87, 0.88);
uniform vec3 shade : source_color = vec3(0.40, 0.43, 0.48);

varying vec3 world;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
}

float density_at(vec3 p, bool detailed) {
	vec2 cell = texture(volume, (p - corner) / size).rg;
	float body = smoothstep(0.15, 0.75, cell.r);
	// The edge rolls outward while the smoke blooms.
	body *= smoothstep(0.0, 0.5, front - cell.g * reach);
	if (body <= 0.0) {
		return 0.0;
	}
	if (detailed && body < 0.97) {
		vec3 drift = vec3(TIME * 0.03, -TIME * 0.05, TIME * 0.02);
		float puffs = texture(noise, p * 0.28 + drift).r * 0.6
				+ texture(noise, p * 0.75 - drift).r * 0.28 + texture(noise, p * 2.1 + drift * 2.0).r * 0.12;
		puffs = smoothstep(0.28, 0.72, puffs);
		// Only the edge breaks up into billows; the middle stays solid.
		body = smoothstep(0.0, 0.4, body - (1.0 - puffs) * 0.9 * (1.0 - body * 0.3));
	}
	for (int i = 0; i < gap_count; i++) {
		body *= 1.0 - gaps[i].w * smoothstep(GAP_RADIUS, GAP_RADIUS * 0.7, distance(p, gaps[i].xyz));
	}
	for (int i = 0; i < tunnel_count; i++) {
		float width = tunnel_from[i].w;
		if (width > 0.0) {
			vec3 along = tunnel_to[i] - tunnel_from[i].xyz;
			float t = clamp(dot(p - tunnel_from[i].xyz, along) / max(dot(along, along), 0.001), 0.0, 1.0);
			body *= smoothstep(width * 0.5, width, distance(p, tunnel_from[i].xyz + along * t));
		}
	}
	return body;
}

void fragment() {
	vec3 eye = CAMERA_POSITION_WORLD;
	vec3 dir = normalize(world - eye);

	// Enter and leave the box.
	vec3 a = (corner - eye) / dir;
	vec3 b = (corner + size - eye) / dir;
	vec3 low = min(a, b);
	vec3 high = max(a, b);
	float start = max(max(low.x, low.y), max(low.z, 0.0));
	float far = min(high.x, min(high.y, high.z));

	// Stop at whatever is solid. The steps must not depend on it, or people deep
	// inside would leave a faint outline on the smoke in front of them.
	float depth = textureLod(depth_texture, SCREEN_UV, 0.0).r;
	vec4 solid = INV_PROJECTION_MATRIX * vec4(SCREEN_UV * 2.0 - 1.0, depth, 1.0);
	float end = min(far, length(solid.xyz / solid.w));
	if (end <= start) {
		discard;
	}

	float step_size = max((far - start) / float(STEPS), 0.03);
	// A fixed pattern hides the steps without shimmering.
	float jitter = fract(52.9829189 * fract(dot(FRAGCOORD.xy, vec2(0.06711056, 0.00583715))));
	float at = start + step_size * jitter;
	float seen = 1.0;
	vec3 color = vec3(0.0);
	for (int i = 0; i < STEPS && at < end; i++) {
		vec3 p = eye + dir * at;
		float density = density_at(p, true);
		if (density > 0.01) {
			// The last step may be cut short.
			float thick = clamp(end - at + step_size * jitter, 0.0, step_size);
			float taken = 1.0 - exp(-density * 6.0 * thick);
			// Darker where more smoke lies between here and the sun.
			vec3 sun = vec3(0.35, 0.85, 0.4);
			float above = density_at(p + sun * 0.35, true) * 0.55 + density_at(p + sun * 0.9, false) * 0.45;
			vec3 lit = mix(light, shade, clamp(above * 1.1, 0.0, 1.0));
			color += lit * taken * seen;
			seen *= 1.0 - taken;
			if (seen < 0.01) {
				seen = 0.0;
				break;
			}
		}
		at += step_size;
	}
	float alpha = (1.0 - seen);
	ALBEDO = color / max(alpha, 0.001);
	ALPHA = alpha * left_over;
}

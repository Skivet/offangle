shader_type spatial;
render_mode unshaded, blend_mul, depth_draw_never, shadows_disabled, fog_disabled;

// What bullets leave behind: chipped concrete, or a hole punched into metal. It
// darkens or brightens the surface below, so it is lit just like that. A mark
// ends where the surface does and leaves out open portals.

const int MAX_HOLES = 40;
const int PORTAL_CAMERAS = 6;
const uint FIRST_PORTAL_LAYER = 13u;

uniform int hole_count = 0;
uniform vec3 hole_center[MAX_HOLES];
uniform vec3 hole_right[MAX_HOLES];
uniform vec3 hole_up[MAX_HOLES];
uniform vec3 hole_normal[MAX_HOLES];
uniform vec4 exit_plane[PORTAL_CAMERAS];

varying vec3 world;
varying vec2 spot;
// How far the surface goes on to the right, left, up and down.
varying flat vec4 room;
// Metal (1), wood (0.5) or stone, a random number, and how hot it still is.
varying flat vec3 made;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	spot = VERTEX.xy;
	room = INSTANCE_CUSTOM;
	made = COLOR.rgb;
}

void fragment() {
	if (spot.x > room.x || -spot.x > room.y || spot.y > room.z || -spot.y > room.w) {
		discard;
	}
	for (int i = 0; i < hole_count; i++) {
		vec3 away = world - hole_center[i];
		vec2 inside = vec2(dot(away, hole_right[i]), dot(away, hole_up[i]));
		if (abs(dot(away, hole_normal[i])) < 0.03 && dot(inside, inside) < 1.0) {
			discard;
		}
	}
	for (int i = 0; i < PORTAL_CAMERAS; i++) {
		if ((CAMERA_VISIBLE_LAYERS & (1u << (FIRST_PORTAL_LAYER + uint(i)))) != 0u) {
			if (dot(world, exit_plane[i].xyz) < exit_plane[i].w - 0.01) {
				discard;
			}
		}
	}

	float luck = made.g * 6.28318;
	float r = length(spot);
	float a = atan(spot.y, spot.x) + luck;
	float blur = max(fwidth(r), 0.01);
	vec3 tone = vec3(1.0);
	if (made.r > 0.25 && made.r < 0.75) {
		// Pale splinters along the grain, and the hole.
		float edge = 0.56 + 0.26 * abs(cos(a - luck)) * (0.6 + 0.4 * sin(a * 17.0 + luck * 3.0)) + 0.06 * sin(a * 9.0);
		tone = mix(tone, vec3(1.75, 1.60, 1.35), 1.0 - smoothstep(edge - blur, edge + blur, r));
		tone = mix(tone, vec3(0.07), 1.0 - smoothstep(0.42 - blur, 0.42 + blur, r));
	} else if (made.r > 0.5) {
		// Soot, a rim of bare metal, and the hole.
		tone *= mix(0.45, 1.0, smoothstep(0.45, 0.95, r + 0.08 * sin(a * 5.0 + luck)));
		float rim = 0.62 + 0.05 * sin(a * 3.0 + luck * 5.0);
		tone = mix(tone, vec3(2.4, 2.4, 2.5), 1.0 - smoothstep(rim - blur, rim + blur, r));
		tone = mix(tone, vec3(0.05), 1.0 - smoothstep(0.46 - blur, 0.46 + blur, r));
		tone = mix(tone, vec3(14.0, 5.0, 1.2), made.b * (1.0 - smoothstep(0.25, 0.62, r)));
	} else {
		// A pale chip with a ragged edge, thin cracks, and the hole.
		float edge = 0.66 + 0.12 * sin(a * 3.0 + luck) + 0.08 * sin(a * 7.0 + luck * 3.0) + 0.05 * sin(a * 12.0 + luck * 7.0);
		float ray = abs(fract(a * 0.63662 + 0.10 * sin(r * 9.0 + luck)) - 0.5) * 1.5708 * r;
		float crack = (1.0 - smoothstep(0.012, 0.012 + blur, ray)) * step(r, 0.74 + 0.22 * sin(luck * 9.0 + floor(a * 0.63662) * 2.0));
		tone = mix(tone, vec3(0.45), crack);
		tone = mix(tone, vec3(1.7, 1.66, 1.6), 1.0 - smoothstep(edge - blur, edge + blur, r));
		float pit = 0.39 + 0.04 * sin(a * 3.0 + luck * 2.0) + 0.03 * sin(a * 5.0 - luck * 5.0);
		tone = mix(tone, vec3(0.10), 1.0 - smoothstep(pit - blur, pit + blur, r));
	}
	ALBEDO = tone;
}

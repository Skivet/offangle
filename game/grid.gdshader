shader_type spatial;

// A world-space grid with a line every 64 units and a stronger one every 256,
// so speed and distance are easy to judge. Portals cut holes in it.

const float METERS_PER_UNIT = 0.0254;
const int MAX_HOLES = 24;
// Render layers of the cameras that look out of portals, see portals.gd.
const uint FIRST_PORTAL_LAYER = 13u;
const int PORTAL_CAMERAS = 6;

uniform vec3 floor_color : source_color = vec3(0.30, 0.31, 0.33);
uniform vec3 wall_color : source_color = vec3(0.46, 0.47, 0.50);
uniform vec3 slope_color : source_color = vec3(0.30, 0.42, 0.52);

uniform int hole_count = 0;
uniform vec3 hole_center[MAX_HOLES];
// Divided by the squared half size, so a point is inside below length 1.
uniform vec3 hole_right[MAX_HOLES];
uniform vec3 hole_up[MAX_HOLES];
uniform vec3 hole_normal[MAX_HOLES];
// What lies behind a portal's exit must not block the view out of it.
uniform vec4 exit_plane[PORTAL_CAMERAS];

varying vec3 world;
varying vec3 world_normal;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	world_normal = normalize(MODEL_NORMAL_MATRIX * NORMAL);
}

float grid(vec2 p, float spacing, float width) {
	vec2 cell = p / spacing;
	vec2 blur = fwidth(cell);
	vec2 from_line = abs(fract(cell - 0.5) - 0.5);
	vec2 line = 1.0 - smoothstep(vec2(width / spacing), vec2(width / spacing) + blur * 1.5, from_line);
	// Fade out before distant lines turn into noise.
	return max(line.x, line.y) * clamp(1.0 - max(blur.x, blur.y) * 2.0, 0.0, 1.0);
}

void fragment() {
	vec3 n = abs(world_normal);
	vec3 units = world / METERS_PER_UNIT;
	vec2 p = n.y > max(n.x, n.z) ? units.xz : (n.x > n.z ? units.zy : units.xy);
	vec3 color = n.y > 0.99 ? floor_color : (n.y > 0.01 ? slope_color : wall_color);
	color *= 1.0 - 0.18 * grid(p, 64.0, 0.5);
	color *= 1.0 - 0.35 * grid(p, 256.0, 1.0);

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

	ALBEDO = color;
	ROUGHNESS = 0.95;
	SPECULAR = 0.2;
}

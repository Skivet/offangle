shader_type spatial;

// Concrete, wet asphalt, metal and containers. The mesh says how large each face is and
// what it belongs to, see arena_mesh.rs. Portals cut holes in it.

const float METERS_PER_UNIT = 0.0254;
const int MAX_HOLES = 40;
// Render layers of the cameras that look out of portals, see portals.gd.
const uint FIRST_PORTAL_LAYER = 13u;
const int PORTAL_CAMERAS = 6;

uniform vec3 concrete : source_color = vec3(0.56, 0.56, 0.58);
uniform vec3 concrete_cool : source_color = vec3(0.36, 0.38, 0.44);
uniform vec3 asphalt : source_color = vec3(0.33, 0.34, 0.37);
uniform vec3 asphalt_cool : source_color = vec3(0.25, 0.26, 0.31);
uniform vec3 metal : source_color = vec3(0.36, 0.38, 0.43);
uniform vec3 container_a : source_color = vec3(0.10, 0.40, 0.46);
uniform vec3 container_b : source_color = vec3(0.58, 0.20, 0.27);
uniform vec3 hazard : source_color = vec3(0.92, 0.70, 0.12);
// The light strips tell you where you are, see scenery.gd: east, west, middle,
// attackers and defenders. Without sites only the first two count.
uniform vec3 neon[5] : source_color;
uniform bool has_sites = false;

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
varying flat float kind;
varying flat float luck;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	world_normal = normalize(MODEL_NORMAL_MATRIX * NORMAL);
	kind = COLOR.r * 4.0;
	luck = COLOR.g;
}

float hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

float noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = fract(p);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

// Broad dabs of a brush, from -1 to 1.
float dabs(vec2 p) {
	vec2 bent = p + 0.35 * vec2(noise(p * 1.7), noise(p * 1.7 + 9.0));
	float n = noise(bent * vec2(1.1, 2.3)) * 0.65 + noise(bent * vec2(3.1, 6.0) + 4.0) * 0.35;
	return smoothstep(0.35, 0.65, n) * 2.0 - 1.0;
}

// Panels with seams between them: x is the seam, y the lit upper edge, z a
// number for the panel.
vec3 panels(vec2 p, vec2 size, float seam) {
	vec2 at = fract(p / size) * size;
	vec2 edge = min(at, size - at);
	float blur = max(fwidth(p.x), fwidth(p.y));
	float near = clamp(1.4 - blur * 12.0, 0.0, 1.0);
	float line = 1.0 - smoothstep(seam, seam + 0.004 + blur, min(edge.x, edge.y));
	float lit = smoothstep(0.05, 0.015, size.y - at.y) * (1.0 - line);
	return vec3(line * near, lit * near, hash(floor(p / size) + 0.5));
}

vec3 area_neon(vec3 at) {
	vec2 p = at.xz / METERS_PER_UNIT;
	if (!has_sites) {
		return p.x > 0.0 ? neon[0] : neon[1];
	}
	if (p.y > 960.0) {
		return neon[3];
	}
	if (p.y < -968.0) {
		return neon[4];
	}
	return p.x > 319.0 ? neon[0] : p.x < -319.0 ? neon[1] : neon[2];
}

float ring(float d, float radius, float width) {
	float blur = fwidth(d);
	return 1.0 - smoothstep(width, width + blur * 1.5, abs(d - radius));
}

void fragment() {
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


	vec2 p = UV;
	vec2 size = UV2;
	vec2 to_edge = min(p, size - p);
	float edge = min(to_edge.x, to_edge.y);
	bool up = world_normal.y > 0.5;
	float paint = dabs(up ? world.xz * 0.9 : vec2(world.x + world.z, world.y) * 0.9);
	vec3 color;
	float rough = 0.85;
	float shine = 0.2;
	vec3 glow = vec3(0.0);
	vec3 light = area_neon(world);

	if (kind > 2.5) {
		// Containers: ribbed steel in a dark frame, with a warning at the foot.
		vec3 base = luck > 0.5 ? container_a : container_b;
		float blur = fwidth(p.x) + fwidth(p.y);
		float ribs = sin(p.x * 6.28318 / 0.26);
		float near = clamp(1.3 - blur * 9.0, 0.0, 1.0);
		color = base * (1.0 + 0.08 * paint + (up ? 0.0 : 0.17 * smoothstep(-0.5, 0.5, ribs) - 0.09) * near);
		if (!up) {
			float foot = 1.0 - smoothstep(0.24, 0.243 + blur, p.y);
			float stripes = smoothstep(-0.05, 0.05, sin((p.x + p.y) * 6.28318 / 0.3));
			color = mix(color, mix(metal * 0.35, hazard, stripes * near), foot);
		}
		float frame = 1.0 - smoothstep(0.075, 0.08, edge);
		color = mix(color, metal * (0.62 + 0.4 * smoothstep(0.0, 0.05, edge)), frame);
		shine = 0.4;
		rough = 0.55;
	} else if (up && kind < 0.5) {
		vec3 tile = panels(world.xz, vec2(3.2512, 3.2512), 0.006);
		color = mix(asphalt, asphalt_cool, clamp(0.4 + 0.3 * (tile.z - 0.5) + 0.4 * noise(world.xz * 0.22), 0.0, 1.0));
		color *= 1.0 + 0.06 * (tile.z - 0.5) + 0.05 * paint;
		color = mix(color, color * 0.6, tile.x);
		// Puddles mirror the glow over the city.
		float wet = smoothstep(0.60, 0.66, noise(world.xz * 0.36) * 0.75 + noise(world.xz * 1.1 + 7.0) * 0.25);
		float low = pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 3.0);
		color *= 1.0 - 0.45 * wet;
		// They catch some of the strip light, too.
		glow = mix(vec3(0.08, 0.10, 0.20), mix(vec3(0.20, 0.17, 0.32), light, 0.09), low) * wet * (0.15 + 0.45 * low);
	} else if (up) {
		// Steel decks with a strip of light around them.
		vec3 plate = panels(p, vec2(1.2192, 1.2192), 0.005);
		color = mix(concrete, metal, 0.55) * (1.02 + 0.09 * (plate.z - 0.5) + 0.04 * paint);
		color = mix(color, color * 0.66, plate.x);
		float border = 1.0 - smoothstep(0.24, 0.25, edge);
		color = mix(color, metal * 0.7, border);
		float strip = ring(edge, 0.13, 0.016);
		color = mix(color, light, strip);
		glow = light * (strip * 0.9 + 0.10 * exp(-abs(edge - 0.13) * 9.0));
		// The mark in the middle of a site, like on a landing pad.
		if (min(size.x, size.y) > 6.0) {
			vec2 c = (p - size * 0.5) / 2.6;
			float d = length(c);
			float a = atan(c.y, c.x) / 6.28318;
			float lines = ring(d, 1.0, 0.020) * step(0.12, abs(fract(a * 4.0) - 0.5));
			lines = max(lines, ring(d, 0.90, 0.008));
			lines = max(lines, ring(d, 0.62, 0.012) * step(0.2, abs(fract(a * 3.0 + 0.25) - 0.5)));
			lines = max(lines, step(0.5, fract(a * 48.0)) * step(0.82, d) * step(d, 0.86));
			vec2 cross = abs(c);
			lines = max(lines, step(min(cross.x, cross.y), 0.012) * step(0.16, d) * step(d, 0.40));
			color = mix(color, light, lines * 0.8);
			glow += light * lines * 0.55;
		}
	} else {
		// Walls: tall panels, a dark foot, and a strip of light near the top.
		vec2 on_wall = vec2(p.x + luck * 7.0, world.y);
		vec3 panel = panels(on_wall, vec2(2.4384, 1.6256), 0.005);
		float high = clamp(0.25 + 0.13 * world.y + 0.4 * (noise(vec2(world.x + world.z, world.y) * 0.35) - 0.5), 0.0, 1.0);
		color = mix(concrete_cool, concrete, high);
		color *= 1.0 + 0.13 * (panel.z - 0.5) + 0.035 * paint;
		// Rain has run down here for years.
		color *= 1.0 - 0.10 * smoothstep(0.55, 0.8, noise(vec2((world.x + world.z) * 3.1, world.y * 0.25)));
		// Every few panels, a vent.
		vec2 cell = fract(on_wall / vec2(2.4384, 1.6256)) * vec2(2.4384, 1.6256) - vec2(1.2192, 0.8128);
		if (panel.z > 0.86 && size.y > 3.0) {
			float near = clamp(1.3 - fwidth(p.y) * 14.0, 0.0, 1.0);
			float hole = step(abs(cell.x), 0.62) * step(abs(cell.y), 0.36);
			float slat = smoothstep(0.25, 0.45, abs(fract(cell.y / 0.12) - 0.5));
			color = mix(color, metal * mix(0.42, mix(0.25, 0.75, slat), near), hole);
		}
		color = mix(color, color * 0.62, panel.x);
		color *= 1.0 + 0.14 * panel.y;
		float from_top = size.y - p.y;
		if (size.y > 3.0) {
			float foot = 1.0 - smoothstep(0.38, 0.385, p.y);
			color = mix(color, metal * 0.55 * (1.0 + 0.05 * paint), foot);
			color *= 1.0 + 0.35 * ring(p.y, 0.39, 0.012);
			float rail = 1.0 - smoothstep(0.17, 0.175, abs(from_top - 0.42));
			color = mix(color, metal * 0.42, rail);
			float strip = ring(from_top, 0.42, 0.030);
			color = mix(color, light, strip);
			glow = light * (strip * 1.25 + 0.17 * exp(-max(from_top - 0.42, 0.0) * 1.5) * step(0.42, from_top));
			shine = mix(shine, 0.5, rail);
		}
		// Shade gathers at the ground.
		color *= mix(0.72, 1.0, smoothstep(0.0, 0.9, p.y));
	}
	// Worn corners catch the light.
	color *= 1.0 + 0.16 * smoothstep(0.04, 0.01, edge);

	ALBEDO = color;
	ROUGHNESS = rough;
	SPECULAR = shine;
	EMISSION = glow;
}

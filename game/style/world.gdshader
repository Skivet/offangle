shader_type spatial;

// Concrete, wet asphalt, metal and containers. The mesh says how large each face is and
// what it belongs to, see arena_mesh.rs. Portals cut holes in it.

#include "res://style/art.gdshaderinc"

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
uniform vec3 wood : source_color = vec3(0.60, 0.40, 0.22);
uniform vec3 hazard : source_color = vec3(0.92, 0.70, 0.12);
// The light strips tell you where you are, see scenery.gd: east, west, middle,
// attackers and defenders. Without sites only the first two count.
uniform vec3 neon[5] : source_color;
uniform bool has_sites = false;

// What is painted or built into each stretch of wall, see scenery.gd: a row for
// each side of each box, with what it is and a random number.
uniform sampler2D fronts : filter_nearest, repeat_disable;
const float BAY = 3.4;
// The walls of each part of the map have their own color, in the order of the neon.
const vec3 PLASTER[5] = vec3[](vec3(0.33, 0.215, 0.235), vec3(0.17, 0.27, 0.275), vec3(0.36, 0.29, 0.20), vec3(0.26, 0.22, 0.34), vec3(0.19, 0.24, 0.36));

uniform sampler2D dust : filter_linear, repeat_enable;

uniform int hole_count = 0;
uniform vec3 hole_center[MAX_HOLES];
// Divided by the squared half size, so a point is inside below length 1.
uniform vec3 hole_right[MAX_HOLES];
uniform vec3 hole_up[MAX_HOLES];
uniform vec3 hole_normal[MAX_HOLES];
// What lies behind a portal's exit must not block the view out of it.
uniform vec4 exit_plane[PORTAL_CAMERAS];

// How much is drawn, see settings.gd: 0 is flat, 1 gives surfaces relief.
uniform int detail = 1;
// 0 paints puddles, 1 mirrors the map in them, 2 also in damp ground.
uniform int reflections = 1;
// The map again, as boxes that reflections are traced against. x to z are a
// corner; w is what the box is made of in the first, and its luck in the second.
const int MAX_BOXES = 96;
uniform int box_count = 0;
uniform vec4 box_low[MAX_BOXES];
uniform vec4 box_high[MAX_BOXES];
// Boxes that stand together form a group. A ray that misses the space around
// one skips its boxes. w is the first box, and the one after the last.
const int MAX_GROUPS = 32;
uniform int group_count = 0;
uniform vec4 group_low[MAX_GROUPS];
uniform vec4 group_high[MAX_GROUPS];
// Ramps are the boxes after the others, each cut by a plane.
const int MAX_RAMPS = 12;
uniform int ramp_count = 0;
uniform vec4 ramp_slope[MAX_RAMPS];

varying vec3 world;
varying vec3 world_normal;
varying flat float kind;
varying flat float luck;
varying flat float number;

void vertex() {
	world = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz;
	world_normal = normalize(MODEL_NORMAL_MATRIX * NORMAL);
	kind = COLOR.r * 4.0;
	luck = COLOR.g;
	number = round(COLOR.b * 255.0);
}

float hash(vec2 p) {
	vec3 q = fract(vec3(p.xyx) * 0.1031);
	q += dot(q, q.yzx + 33.33);
	return fract((q.x + q.y) * q.z);
}

// Smooth noise from a table of random numbers, see scenery.gd.
float noise(vec2 p) {
	vec2 i = floor(p);
	vec2 f = p - i;
	return textureLod(dust, (i + f * f * (3.0 - 2.0 * f) + 0.5) / 256.0, 0.0).r;
}

// Broad dabs of a brush, from -1 to 1.
float dabs(vec2 p) {
	vec2 bent = p + 0.35 * vec2(noise(p * 1.7), noise(p * 1.7 + 9.0));
	float n = noise(bent * vec2(1.1, 2.3)) * 0.65 + noise(bent * vec2(3.1, 6.0) + 4.0) * 0.35;
	return smoothstep(0.35, 0.65, n) * 2.0 - 1.0;
}

float paint_wear(vec2 p) {
	return noise(p * 6.0) * 2.0 - 1.0;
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

int area(vec3 at) {
	vec2 p = at.xz / METERS_PER_UNIT;
	if (!has_sites) {
		return p.x > 0.0 ? 0 : 1;
	}
	if (p.y > 960.0) {
		return 3;
	}
	if (p.y < -968.0) {
		return 4;
	}
	return p.x > 319.0 ? 0 : p.x < -319.0 ? 1 : 2;
}

vec3 area_neon(vec3 at) {
	return neon[area(at)];
}

float ring(float d, float radius, float width) {
	float blur = fwidth(d);
	return 1.0 - smoothstep(width, width + blur * 1.5, abs(d - radius));
}

// The sky without its clouds, see sky.gdshader.
vec3 night(vec3 dir) {
	float h = clamp(dir.y, 0.0, 1.0);
	vec3 c = mix(vec3(0.62, 0.24, 0.50), vec3(0.24, 0.17, 0.44), smoothstep(0.0, 0.22, h));
	return mix(c, vec3(0.045, 0.06, 0.17), smoothstep(0.12, 0.75, h));
}

// What a ray from the ground runs into. People are left out on purpose: nobody
// sees more of them with better graphics.
// `blur` is how much rough ground smears it, in meters per meter.
vec3 mirror(vec3 from, vec3 dir, float blur) {
	vec3 inverse = 1.0 / (dir + vec3(0.00001));
	float nearest = 1000.0;
	int found = -1;
	vec3 entry = vec3(0.0);
	for (int g = 0; g < group_count; g++) {
		vec3 near_side = (group_low[g].xyz - from) * inverse;
		vec3 far_side = (group_high[g].xyz - from) * inverse;
		vec3 first = min(near_side, far_side);
		vec3 last = max(near_side, far_side);
		float arrive = max(max(first.x, 0.0), max(first.y, first.z));
		if (arrive > min(nearest, min(last.x, min(last.y, last.z)))) {
			continue;
		}
		int end = int(group_high[g].w);
		for (int i = int(group_low[g].w); i < end; i++) {
			vec3 a = (box_low[i].xyz - from) * inverse;
			vec3 b = (box_high[i].xyz - from) * inverse;
			vec3 low = min(a, b);
			vec3 high = max(a, b);
			float enter = max(low.x, max(low.y, low.z));
			if (enter > 0.0 && enter < nearest && enter < min(high.x, min(high.y, high.z))) {
				nearest = enter;
				found = i;
				entry = low;
			}
		}
	}
	for (int i = 0; i < ramp_count; i++) {
		vec3 a = (box_low[box_count + i].xyz - from) * inverse;
		vec3 b = (box_high[box_count + i].xyz - from) * inverse;
		vec3 low = min(a, b);
		vec3 high = max(a, b);
		float enter = max(low.x, max(low.y, low.z));
		float leave = min(high.x, min(high.y, high.z));
		float facing = dot(dir, ramp_slope[i].xyz);
		float cut = (ramp_slope[i].w - dot(from, ramp_slope[i].xyz)) / facing;
		if (facing < 0.0) {
			enter = max(enter, cut);
		} else {
			leave = min(leave, cut);
		}
		if (enter > 0.0 && enter < nearest && enter < leave) {
			nearest = enter;
			found = box_count + i;
			entry = low;
		}
	}
	if (found < 0) {
		return night(dir);
	}
	vec3 at = from + dir * nearest;
	vec3 base = box_low[found].xyz;
	float top = box_high[found].y;
	vec3 light = area_neon(at);
	bool along_x = entry.z > entry.x;
	vec3 out_dir = along_x ? vec3(0.0, 0.0, -sign(dir.z)) : vec3(-sign(dir.x), 0.0, 0.0);
	// Roughly how bright the moon and the sky make this side.
	vec3 lit = vec3(0.90, 0.88, 1.12) * (0.62 + 0.42 * max(dot(out_dir, vec3(-0.62, 0.62, 0.49)), 0.0));
	vec3 c;
	if (box_low[found].w > 3.5) {
		c = wood * lit * 0.85;
	} else if (box_low[found].w > 2.5) {
		c = (box_high[found].w > 0.5 ? container_a : container_b) * lit;
		c = mix(hazard * lit * 0.7, c, smoothstep(0.2, 0.28, at.y - base.y));
	} else {
		float high = clamp(0.25 + 0.13 * at.y, 0.0, 1.0);
		c = mix(concrete_cool, concrete, high);
		if (top - base.y > 3.0) {
			c = mix(c, PLASTER[area(at)] * (0.70 + 0.65 * high), 0.65);
		}
		c *= lit;
		c *= mix(0.55, 1.0, smoothstep(0.36, 0.42, at.y - base.y));
		float from_top = top - at.y;
		if (top - base.y > 3.0) {
			float soft = 0.03 + (0.006 + blur) * nearest;
			float strip = 1.0 - smoothstep(soft * 0.4, soft * 2.2, abs(from_top - 0.42));
			c = mix(c, mix(light, vec3(1.0), 0.08) * 2.0, strip * mix(1.0, 0.45, clamp(blur * 20.0, 0.0, 1.0)));
			c += light * 0.20 * exp(-max(from_top - 0.42, 0.0) * 1.2);
		} else {
			c += (light + 0.06) * 0.8 * smoothstep(0.12, 0.02, from_top);
		}
	}
	// Rough ground smears the upper edge into the sky.
	c = mix(night(dir), c, smoothstep(0.0, 0.01 + blur * nearest, top - at.y));
	// The same haze as everywhere.
	return mix(c, vec3(0.34, 0.22, 0.46), 1.0 - exp(-0.0022 * nearest));
}

// Shutters, shops, doors, posters and murals, up to 2.5 m high. q is measured
// from the middle of the bay at the ground, and ray is the view in the same
// directions, with z into the wall.
void draw_front(int what, float chance, vec2 q, vec3 ray, vec3 light, inout vec3 color, inout vec3 glow, inout vec2 slope, inout float rough) {
	float blur = fwidth(q.x) + fwidth(q.y);
	float near = clamp(1.3 - blur * 14.0, 0.0, 1.0);
	vec3 steel = metal * 0.45;
	if (what == 1) {
		// A roller shutter in the color of the street.
		vec2 d = vec2(abs(q.x) - 1.28, q.y - 2.30);
		float inside = step(d.x, 0.0) * step(d.y, 0.0);
		float frame = step(d.x, 0.09) * step(d.y, 0.09);
		vec3 base = chance < 0.4 ? metal * 0.95 : chance < 0.7 ? mix(light * 0.55, vec3(0.20), 0.45) : vec3(0.42, 0.33, 0.24);
		vec3 c = base * (1.0 + 0.16 * sin(q.y * 6.28318 / 0.115) * near);
		// Someone was here with a spray can.
		if (chance > 0.35) {
			vec2 g = (q - vec2(-0.95, 0.75)) / vec2(0.62, 0.72);
			float mark = glyph(vec2(fract(g.x) * 1.25, g.y - 0.12 * sin(q.x * 2.0)), floor(g.x) + chance * 50.0) * step(0.0, g.x) * step(g.x, 3.0);
			c = mix(c, mix(light, vec3(0.9), 0.35) * 0.85, mark * 0.8);
		}
		c = mix(c, steel, step(q.y, 0.10));
		color = mix(color, mix(steel * 0.8, c, inside), frame);
		slope = mix(slope, vec2(0.0, -cos(q.y * 6.28318 / 0.115) * 0.4 * near * inside), frame);
		rough = mix(rough, 0.5, inside);
	} else if (what == 2) {
		// A shop, still open. Its shelves lie behind the glass.
		float open = step(abs(q.x), 1.35) * step(0.50, q.y) * step(q.y, 2.28);
		float frame = step(abs(q.x), 1.45) * step(q.y, 2.38);
		vec3 lamp = chance < 0.55 ? vec3(1.0, 0.66, 0.34) : chance < 0.8 ? vec3(0.55, 0.82, 1.0) : mix(light, vec3(1.0), 0.4);
		vec2 back = q + ray.xy / max(ray.z, 0.12) * 0.7;
		vec3 room = lamp * (0.24 + 0.30 * smoothstep(0.4, 2.2, back.y)) * step(abs(back.x), 1.6);
		float shelf = back.y / 0.52;
		vec2 item = vec2(floor(back.x / 0.17), floor(shelf));
		vec2 on_item = vec2(fract(back.x / 0.17), fract(shelf));
		float kind_of = art_hash(item + chance * 40.0);
		float stands = step(0.12, on_item.x) * step(on_item.x, 0.88) * step(0.10, on_item.y) * step(on_item.y, 0.35 + 0.5 * art_hash(item + 7.0)) * step(0.2, kind_of);
		vec3 goods = kind_of < 0.45 ? vec3(0.75, 0.20, 0.18) : kind_of < 0.65 ? vec3(0.16, 0.45, 0.60) : kind_of < 0.85 ? vec3(0.80, 0.62, 0.20) : vec3(0.30, 0.55, 0.26);
		room = mix(room, goods * lamp * 0.42, stands * step(back.y, 1.95));
		room = mix(room, lamp * 0.10, step(on_item.y, 0.08));
		float bars = step(abs(abs(q.x) - 0.45), 0.025) + step(abs(q.y - 1.90), 0.02);
		vec3 tiles = PLASTER[area(world)] * 0.55 * (0.85 + 0.3 * art_hash(floor(q / vec2(0.16, 0.10))));
		vec3 c = q.y < 0.46 ? tiles : steel * 0.7;
		color = mix(color, c, frame);
		color = mix(color, vec3(0.01), open * (1.0 - min(bars, 1.0)));
		glow = mix(glow, room, open * (1.0 - min(bars, 1.0)));
		// Light falls out onto the frame.
		glow += lamp * 0.05 * frame * (1.0 - open) * step(0.46, q.y);
		slope *= 1.0 - frame;
		rough = mix(rough, 0.25, open);
	} else if (what == 3) {
		// A steel door with a lamp over it, and a notice beside it.
		float door = step(abs(q.x), 0.52) * step(q.y, 2.10);
		float frame = step(abs(q.x), 0.62) * step(q.y, 2.20);
		vec2 panel = abs(q - vec2(0.0, 0.70)) - vec2(0.36, 0.45);
		float line = max(panel.x, panel.y);
		vec3 paint_color = chance < 0.5 ? mix(light * 0.40, vec3(0.16), 0.4) : vec3(0.34, 0.17, 0.12);
		vec3 c = paint_color * (1.0 - 0.35 * step(abs(line), 0.012));
		float pane = step(abs(q.x), 0.20) * step(abs(q.y - 1.62), 0.22);
		c = mix(c, vec3(0.02), pane);
		c = mix(c, metal * 1.6, step(abs(q.x - 0.40), 0.025) * step(abs(q.y - 1.05), 0.10));
		color = mix(color, mix(steel * 0.7, c, door), frame);
		glow += vec3(1.0, 0.72, 0.40) * 0.42 * pane;
		slope *= 1.0 - frame;
		float bar = step(abs(q.x), 0.34) * step(abs(q.y - 2.36), 0.03);
		glow += (light * 0.6 + 0.4) * (bar * 1.1 + 0.16 * exp(-length(vec2(q.x * 0.7, (q.y - 2.36) * 1.3)) * 3.5));
		float pad = step(abs(q.x - 0.82), 0.06) * step(abs(q.y - 1.25), 0.10);
		color = mix(color, vec3(0.03), pad);
		glow += vec3(0.2, 1.0, 0.5) * 0.9 * step(length(q - vec2(0.82, 1.30)), 0.018);
		vec2 note = (q - vec2(-1.45, 1.00)) / vec2(0.58, 0.80);
		if (min(note.x, note.y) > 0.0 && max(note.x, note.y) < 1.0) {
			color = art(note, 0.72, fract(chance * 5.3), light) * 0.62;
		}
	} else if (what == 4) {
		// Posters, one over the other, some of them torn.
		vec2 cell = vec2((q.x + 1.44) / 0.72, (q.y - 0.55) / 0.98);
		vec2 which = floor(cell);
		if (which.x >= 0.0 && which.x < 4.0 && which.y >= 0.0 && which.y < 2.0) {
			float pick = art_hash(which + chance * 60.0);
			vec2 on = (fract(cell) - 0.5) * 1.06 + 0.5 + (vec2(pick, fract(pick * 7.0)) - 0.5) * 0.04;
			float torn = noise(on * 5.0 + pick * 50.0) * 0.5 + max(abs(on.x - 0.5), abs(on.y - 0.5));
			if (pick > 0.14 && max(abs(on.x - 0.5), abs(on.y - 0.5)) < 0.5 && torn < 0.93) {
				// The same one is often pasted several times.
				float same = pick < 0.55 ? chance : pick;
				color = mix(color * 0.8, art(on, 0.72, fract(same * 3.7), light) * (0.46 + 0.08 * paint_wear(q)), 0.75);
				slope *= 0.0;
			}
		}
	} else if (what == 5) {
		// A mural across the whole bay.
		vec2 on = vec2((q.x + 1.6) / 3.2, (q.y - 0.42) / 2.05);
		if (min(on.x, on.y) > 0.0 && max(on.x, on.y) < 1.0) {
			float worn = smoothstep(0.70, 0.78, noise(q * vec2(5.0, 7.0) + chance * 30.0) * 0.6 + noise(q * 19.0) * 0.4);
			vec3 c = art(on, 1.56, chance < 0.5 ? 0.05 + chance * 0.2 : 0.45 + chance * 0.1, light) * 0.48;
			color = mix(color, c, 0.72 - worn * 0.6);
		}
	}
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
	bool ceiling = world_normal.y < -0.5;
	float paint = dabs(up ? world.xz * 0.9 : vec2(world.x + world.z, world.y) * 0.9);
	vec3 color;
	float rough = 0.85;
	float shine = 0.2;
	vec3 glow = vec3(0.0);
	vec3 light = area_neon(world);
	// The slope of the surface along p, for relief.
	vec2 slope = vec2(0.0);
	float seen_from = distance(world, CAMERA_POSITION_WORLD);
	float relief = detail > 0 ? clamp(1.25 - seen_from / 28.0, 0.0, 1.0) : 0.0;

	if (kind > 3.5) {
		// Wooden crates, the only thing bullets go through: planks behind a frame
		// with a brace across.
		float blur = fwidth(p.x) + fwidth(p.y);
		float near = clamp(1.3 - blur * 7.0, 0.0, 1.0);
		float row = p.y / 0.163;
		float plank = floor(row) + luck * 40.0;
		float gap = smoothstep(0.075, 0.045, min(fract(row), 1.0 - fract(row))) * near;
		float grain = noise(vec2(p.x * 2.5 + plank * 7.0, p.y * 38.0)) - 0.5;
		color = wood * (0.86 + 0.28 * hash(vec2(plank, 5.0))) * (1.0 + 0.38 * grain * near + 0.05 * paint);
		color = mix(color, wood * 0.16, gap);
		slope.y = (step(0.5, fract(row)) * 2.0 - 1.0) * gap * 0.6 * relief;
		float across = abs(p.x * size.y - (luck > 0.5 ? p.y : size.y - p.y) * size.x) / length(size);
		float beam = min(edge - 0.17, across - 0.085);
		if (up) {
			beam = edge - 0.17;
		}
		// The shadow next to a beam makes it stand out.
		color *= 1.0 - 0.45 * smoothstep(0.05, 0.0, beam) * step(0.0, beam);
		float on_beam = 1.0 - smoothstep(0.0, 0.004 + blur * 0.5, beam);
		vec2 along = edge < 0.17 && to_edge.x < to_edge.y ? p : p.yx;
		float fiber = noise(vec2(along.x * 34.0, along.y * 2.2) + luck * 9.0) - 0.5;
		color = mix(color, wood * 1.28 * (1.0 + 0.24 * fiber * near + 0.05 * paint), on_beam);
		// A nail in each corner.
		float nail = length(to_edge - vec2(0.085));
		color = mix(color, metal * 0.5, (1.0 - smoothstep(0.014, 0.018 + blur * 0.5, nail)) * near);
		shine = 0.08;
		rough = 0.88;
	} else if (kind > 2.5) {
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
		if (!up) {
			slope.x = -cos(p.x * 6.28318 / 0.26) * 0.55 * near * (1.0 - frame) * float(detail > 0);
		}
		// Scratched and faded where people brush past.
		if (relief > 0.0) {
			float worn = smoothstep(0.62, 0.80, noise(p * vec2(2.6, 9.0) + luck * 30.0) * 0.6 + noise(p * vec2(14.0, 41.0)) * 0.4);
			color = mix(color, metal * 0.8, worn * 0.35 * relief);
		}
		shine = 0.5;
		rough = 0.42;
	} else if (up && kind < 0.5) {
		vec3 tile = panels(world.xz, vec2(3.2512, 3.2512), 0.006);
		color = mix(asphalt, asphalt_cool, clamp(0.4 + 0.3 * (tile.z - 0.5) + 0.4 * noise(world.xz * 0.22), 0.0, 1.0));
		color *= 1.0 + 0.06 * (tile.z - 0.5) + 0.05 * paint;
		color = mix(color, color * 0.6, tile.x);
		// Manholes, and what is left of the paint on the road.
		vec2 on_tile = fract(world.xz / 3.2512) * 3.2512 - 1.6256;
		float pick = art_hash(floor(world.xz / 3.2512) + 31.0);
		if (pick > 0.90) {
			float d = length(on_tile - vec2(0.4, -0.3));
			float close = clamp(1.3 - fwidth(d) * 20.0, 0.0, 1.0);
			vec2 studs = abs(fract((on_tile + on_tile.yx * vec2(1.0, -1.0)) * 7.0) - 0.5);
			color = mix(color, metal * (0.50 + 0.22 * step(0.28, max(studs.x, studs.y)) * close), below(d - 0.40));
			color = mix(color, metal * 0.30, below(abs(d - 0.42) - 0.018));
		} else if (pick < 0.09) {
			bool across = pick < 0.045;
			vec2 q = across ? on_tile : on_tile.yx;
			float bars = below(abs(fract(q.x / 0.65) - 0.5) * 0.65 - 0.16) * below(abs(q.y) - 1.25);
			float worn = smoothstep(0.35, 0.62, noise(world.xz * 4.0) * 0.55 + noise(world.xz * 17.0) * 0.45);
			color = mix(color, vec3(0.50, 0.50, 0.54), bars * (0.75 - 0.6 * worn));
		}
		float spread = noise(world.xz * 0.36) * 0.75 + noise(world.xz * 1.1 + 7.0) * 0.25;
		float wet = smoothstep(0.60, 0.66, spread);
		float low = pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 3.0);
		if (relief > 0.0) {
			// Gravel in the asphalt, which water covers.
			float grain = noise(world.xz * 38.0) * 0.6 + noise(world.xz * 91.0) * 0.4;
			float close = clamp(1.2 - seen_from / 9.0, 0.0, 1.0);
			color *= 1.0 + (grain - 0.5) * 0.35 * close * (1.0 - wet);
		}
		color *= 1.0 - 0.45 * wet;
		if (reflections > 0) {
			// Damp ground around the puddles mirrors a little, in streaks.
			float damp = reflections > 1 ? 0.30 * smoothstep(0.34, 0.62, spread) + 0.10 : 0.0;
			float mirrored = max(wet, damp);
			vec3 dir = normalize(world - CAMERA_POSITION_WORLD);
			float strength = mirrored * mix(0.05, 0.75, pow(1.0 + dir.y, 4.0));
			if (strength > 0.015) {
				vec2 bend = vec2(noise(world.xz * 9.0), noise(world.xz * 9.0 + 40.0)) - 0.5;
				bend *= mix(0.03, 0.005, wet);
				vec3 off = normalize(vec3(dir.x + bend.x, abs(dir.y) + 0.002, dir.z + bend.y));
				float fade = smoothstep(0.015, 0.03, strength) * strength;
				glow = mirror(world + vec3(0.0, 0.002, 0.0), off, mix(0.07, 0.0, wet)) * fade;
				color *= 1.0 - fade;
			}
			rough = mix(0.62, 0.16, wet);
			shine = mix(0.3, 0.5, wet);
		} else {
			// They catch some of the strip light, too.
			glow = mix(vec3(0.08, 0.10, 0.20), mix(vec3(0.20, 0.17, 0.32), light, 0.09), low) * wet * (0.15 + 0.45 * low);
		}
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
		// Plaster in the color of the area, with the bare concrete showing here
		// and there.
		float bare = smoothstep(0.60, 0.66, noise(vec2(world.x + world.z, world.y) * 0.55 + 17.0) * 0.7 + noise(vec2(world.x + world.z, world.y) * 3.3) * 0.3);
		if (size.y > 3.0) {
			color = mix(color, PLASTER[area(world)] * (0.70 + 0.65 * high), 0.72 * (1.0 - 0.75 * bare));
		}
		color *= 1.0 + 0.13 * (panel.z - 0.5) + 0.035 * paint;
		// Rain has run down here for years.
		color *= 1.0 - 0.10 * smoothstep(0.55, 0.8, noise(vec2((world.x + world.z) * 3.1, world.y * 0.25)));
		if (relief > 0.0) {
			// Panels meet in a groove, and concrete has pores.
			vec2 in_panel = fract(on_wall / vec2(2.4384, 1.6256)) * vec2(2.4384, 1.6256);
			vec2 other = vec2(2.4384, 1.6256) - in_panel;
			slope = (smoothstep(0.035, 0.008, in_panel) - smoothstep(0.035, 0.008, other)) * 0.8 * relief;
			float close = clamp(1.2 - seen_from / 9.0, 0.0, 1.0);
			vec2 q = vec2(world.x + world.z, world.y);
			float pores = smoothstep(0.70, 0.82, noise(q * 26.0)) * 0.6 + (noise(q * 60.0) - 0.5) * 0.35;
			color *= 1.0 - 0.16 * pores * close;
			// Bolts in the corners of the panels.
			vec2 corner = min(in_panel, other) - 0.11;
			color *= 1.0 - 0.45 * smoothstep(0.020, 0.014, length(corner)) * relief;
			// Each panel tilts a little and catches the light on its own.
			slope += (vec2(hash(vec2(panel.z, 3.0)), hash(vec2(panel.z, 8.0))) - 0.5) * 0.05;
		}
		// Every few panels, a vent.
		vec2 cell = fract(on_wall / vec2(2.4384, 1.6256)) * vec2(2.4384, 1.6256) - vec2(1.2192, 0.8128);
		int side = abs(world_normal.z) > 0.5 ? (world_normal.z > 0.0 ? 0 : 2) : (world_normal.x > 0.0 ? 1 : 3);
		float bays = floor((size.x - 0.6) / BAY);
		float bay = (p.x - size.x * 0.5) / BAY + bays * 0.5;
		vec2 built = vec2(0.0);
		if (size.y > 3.0 && bay > 0.0 && bay < bays && world.y < 2.6) {
			built = texelFetch(fronts, ivec2(int(bay), int(number) * 4 + side), 0).rg;
		}
		int what = int(round(built.r * 255.0));
		if (panel.z > 0.86 && size.y > 3.0 && (what == 0 || world.y > 3.25)) {
			float near = clamp(1.3 - fwidth(p.y) * 14.0, 0.0, 1.0);
			float hole = step(abs(cell.x), 0.62) * step(abs(cell.y), 0.36);
			float slat = smoothstep(0.25, 0.45, abs(fract(cell.y / 0.12) - 0.5));
			color = mix(color, metal * mix(0.42, mix(0.25, 0.75, slat), near), hole);
			slope *= 1.0 - hole;
			slope.y += hole * near * relief * 0.7 * sign(fract(cell.y / 0.12) - 0.5);
		}
		color = mix(color, color * 0.62, panel.x);
		color *= 1.0 + 0.14 * panel.y;
		float from_top = size.y - p.y;
		if (size.y > 3.0 && !ceiling) {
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
		if (what > 0) {
			vec3 view = normalize(world - CAMERA_POSITION_WORLD);
			vec3 right = normalize(cross(vec3(0.0, 1.0, 0.0), world_normal));
			vec3 ray = vec3(dot(view, right), view.y, dot(view, -world_normal));
			draw_front(what, built.g, vec2((fract(bay) - 0.5) * BAY, world.y), ray, light, color, glow, slope, rough);
		}
		// Shade gathers at the ground.
		color *= ceiling ? 0.8 : mix(0.72, 1.0, smoothstep(0.0, 0.9, p.y));
	}
	// Worn corners catch the light.
	color *= 1.0 + 0.16 * smoothstep(0.04, 0.01, edge);

	if (slope != vec2(0.0)) {
		vec3 right = up || ceiling ? vec3(1.0, 0.0, 0.0) : normalize(cross(vec3(0.0, 1.0, 0.0), world_normal));
		vec3 above = up ? vec3(0.0, 0.0, -1.0) : cross(world_normal, right);
		vec3 bent = normalize(world_normal - right * slope.x - above * slope.y);
		NORMAL = normalize((VIEW_MATRIX * vec4(bent, 0.0)).xyz);
	}
	ALBEDO = color;
	ROUGHNESS = rough;
	SPECULAR = shine;
	EMISSION = glow;
}

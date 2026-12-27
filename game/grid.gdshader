shader_type spatial;

// A world-space grid with a line every 64 units and a stronger one every 256,
// so speed and distance are easy to judge.

const float METERS_PER_UNIT = 0.0254;

uniform vec3 floor_color : source_color = vec3(0.30, 0.31, 0.33);
uniform vec3 wall_color : source_color = vec3(0.46, 0.47, 0.50);
uniform vec3 slope_color : source_color = vec3(0.30, 0.42, 0.52);

varying vec3 world_units;
varying vec3 world_normal;

void vertex() {
	world_units = (MODEL_MATRIX * vec4(VERTEX, 1.0)).xyz / METERS_PER_UNIT;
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
	vec2 p = n.y > max(n.x, n.z) ? world_units.xz : (n.x > n.z ? world_units.zy : world_units.xy);
	vec3 color = n.y > 0.99 ? floor_color : (n.y > 0.01 ? slope_color : wall_color);
	color *= 1.0 - 0.18 * grid(p, 64.0, 0.5);
	color *= 1.0 - 0.35 * grid(p, 256.0, 1.0);
	ALBEDO = color;
	ROUGHNESS = 0.95;
	SPECULAR = 0.2;
}

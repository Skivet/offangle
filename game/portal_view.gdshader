shader_type spatial;
render_mode unshaded, cull_front, shadows_disabled;

// The inside of a shallow tube set into the wall. Every point of it shows the
// picture of the exit camera at the same place on the screen, so its shape is
// invisible, and stepping through never clips.

// Not limited to 1, and without the curve of ordinary pictures.
uniform sampler2D view : filter_linear, repeat_disable;
// The part of the screen that the picture covers: its corner and size.
uniform vec4 window = vec4(0.0, 0.0, 1.0, 1.0);

void fragment() {
	ALBEDO = texture(view, (SCREEN_UV - window.xy) / window.zw).rgb;
}

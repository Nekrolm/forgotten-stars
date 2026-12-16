// Кольца мира: плоский диск, видна только полоса между внутренним и внешним радиусом.
shader_type spatial;
render_mode blend_mix, cull_disabled, depth_draw_never, unshaded;

uniform vec4 ring_color : source_color = vec4(0.8, 0.75, 0.65, 1.0);
uniform float inner = 0.62;
uniform float seed = 0.0;

void fragment() {
	float r = length(UV - vec2(0.5)) * 2.0;
	if (r > 1.0 || r < inner) {
		discard;
	}
	float t = (r - inner) / (1.0 - inner);
	float bands = 0.55 + 0.45 * sin(t * 38.0 + seed) * sin(t * 11.0 + seed * 2.0);
	float edge = smoothstep(0.0, 0.08, t) * smoothstep(1.0, 0.85, t);
	ALBEDO = ring_color.rgb * (0.7 + 0.3 * bands);
	ALPHA = edge * bands * 0.55;
}

// Шторм Разлома на границе систем: стена из клубящегося света с редкими вспышками.
// Шум берётся из текстуры, которая сдвигается по времени: дёшево и в Compatibility.
shader_type spatial;
render_mode blend_add, cull_disabled, depth_draw_never, unshaded;

uniform sampler2D noise_tex : repeat_enable, filter_linear;
uniform vec4 storm_color : source_color = vec4(0.65, 0.35, 1.0, 1.0);
uniform vec4 flash_color : source_color = vec4(0.9, 0.8, 1.0, 1.0);
uniform float intensity = 0.55;
uniform float speed = 0.06;
uniform float seed = 0.0;

void fragment() {
	vec2 uv = UV;
	float a = texture(noise_tex, uv * vec2(2.0, 1.0) + vec2(TIME * speed + seed, -TIME * speed * 0.7)).r;
	float b = texture(noise_tex, uv * vec2(3.5, 1.6) - vec2(TIME * speed * 1.3, TIME * speed * 0.4 - seed)).r;
	float swirl = a * 0.6 + b * 0.6;
	// Края стены мягкие: сверху и снизу и по концам.
	float edge = smoothstep(0.0, 0.25, uv.y) * smoothstep(1.0, 0.7, uv.y);
	float ends = smoothstep(0.0, 0.08, uv.x) * smoothstep(1.0, 0.92, uv.x);
	float flicker = step(0.985, fract(sin(floor(TIME * 9.0 + seed * 13.0) * 12.9898) * 43758.5453));
	float bolt = smoothstep(0.86, 0.93, b) * flicker;
	vec3 col = storm_color.rgb * smoothstep(0.35, 1.0, swirl) + flash_color.rgb * bolt * 2.0;
	ALBEDO = col * intensity * edge * ends;
}

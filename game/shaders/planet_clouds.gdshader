// Облака мира: полупрозрачная оболочка чуть больше самой сферы, медленно плывёт.
shader_type spatial;
render_mode blend_mix, cull_back, depth_draw_never, unshaded;

uniform vec4 cloud_color : source_color = vec4(1.0, 1.0, 1.0, 1.0);
uniform float coverage = 0.5;
uniform float seed = 0.0;
uniform float speed = 0.02;

varying vec3 local_dir;

float hash3(vec3 p) {
	p = fract(p * 0.3183099 + vec3(0.1, 0.17, 0.13));
	p *= 17.0;
	return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

float value_noise(vec3 x) {
	vec3 i = floor(x);
	vec3 f = fract(x);
	f = f * f * (3.0 - 2.0 * f);
	return mix(mix(mix(hash3(i + vec3(0, 0, 0)), hash3(i + vec3(1, 0, 0)), f.x),
			mix(hash3(i + vec3(0, 1, 0)), hash3(i + vec3(1, 1, 0)), f.x), f.y),
		mix(mix(hash3(i + vec3(0, 0, 1)), hash3(i + vec3(1, 0, 1)), f.x),
			mix(hash3(i + vec3(0, 1, 1)), hash3(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

void vertex() {
	local_dir = normalize(VERTEX);
}

void fragment() {
	vec3 p = local_dir * 3.2 + vec3(seed + TIME * speed, seed * 0.5, TIME * speed * 0.6);
	float n = value_noise(p) * 0.6 + value_noise(p * 2.3) * 0.3 + value_noise(p * 5.1) * 0.1;
	float a = smoothstep(1.0 - coverage, 1.0 - coverage + 0.25, n);
	// Сторона, обращённая от солнца, темнее: облака освещены «сами».
	float light = clamp(dot(local_dir, normalize(vec3(0.5, 0.6, 0.4))) * 0.5 + 0.6, 0.25, 1.0);
	ALBEDO = cloud_color.rgb * light;
	ALPHA = a * 0.75;
}

// Поверхность мира на карте сектора: облик задаётся палитрой и зерном мира (PlanetLook).
// Шум считается в шейдере по нормали сферы, текстур нет: работает и в Forward+,
// и в Compatibility (OpenGL 3).
shader_type spatial;
render_mode blend_mix, cull_back, diffuse_burley, specular_schlick_ggx;

uniform vec4 color_deep : source_color = vec4(0.05, 0.12, 0.3, 1.0);
uniform vec4 color_shallow : source_color = vec4(0.1, 0.3, 0.5, 1.0);
uniform vec4 color_low : source_color = vec4(0.25, 0.4, 0.2, 1.0);
uniform vec4 color_high : source_color = vec4(0.45, 0.38, 0.28, 1.0);
uniform vec4 color_peak : source_color = vec4(0.9, 0.92, 0.95, 1.0);
uniform vec4 color_atmo : source_color = vec4(0.4, 0.6, 1.0, 1.0);
uniform vec4 color_glow : source_color = vec4(1.0, 0.35, 0.05, 1.0);
// Уровень моря в долях шума (0 — моря нет), полярные шапки, масштаб шума.
uniform float sea_level = 0.45;
uniform float ice_cap = 0.82;
uniform float noise_scale = 2.4;
uniform float seed = 0.0;
// Светящиеся трещины (вулканический мир) и полосы (газовые или ржавые пустоши).
uniform float glow_amount = 0.0;
uniform float banding = 0.0;
uniform float atmo_strength = 0.8;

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

float fbm(vec3 p) {
	float sum = 0.0;
	float amp = 0.5;
	for (int i = 0; i < 4; i++) {
		sum += value_noise(p) * amp;
		p = p * 2.03 + vec3(1.7, 9.2, 3.1);
		amp *= 0.5;
	}
	return sum;
}

void vertex() {
	local_dir = normalize(VERTEX);
}

void fragment() {
	vec3 p = local_dir * noise_scale + vec3(seed, seed * 0.37, seed * 0.71);
	float h = fbm(p);
	float detail = value_noise(p * 6.0);
	h = clamp(h + (detail - 0.5) * 0.08, 0.0, 1.0);
	float lat = abs(local_dir.y);
	vec3 col;
	float rough = 0.85;
	if (banding > 0.0) {
		float band = sin((local_dir.y + (h - 0.5) * 0.35) * 18.0) * 0.5 + 0.5;
		h = mix(h, band, banding);
	}
	if (h < sea_level) {
		float t = h / max(sea_level, 0.001);
		col = mix(color_deep.rgb, color_shallow.rgb, smoothstep(0.4, 1.0, t));
		rough = 0.35;
	} else {
		float t = (h - sea_level) / max(1.0 - sea_level, 0.001);
		col = mix(color_low.rgb, color_high.rgb, smoothstep(0.0, 0.7, t));
		col = mix(col, color_peak.rgb, smoothstep(0.62, 0.9, t) * 0.8);
	}
	float ice = smoothstep(ice_cap - 0.05, ice_cap + 0.03, lat + (h - 0.5) * 0.25);
	col = mix(col, color_peak.rgb, ice);
	ALBEDO = col;
	ROUGHNESS = rough;
	float fresnel = pow(1.0 - clamp(dot(NORMAL, VIEW), 0.0, 1.0), 3.0);
	vec3 emission = color_atmo.rgb * fresnel * atmo_strength;
	if (glow_amount > 0.0) {
		float crack = 1.0 - smoothstep(0.0, 0.035, abs(value_noise(p * 2.2 + 4.0) - 0.5));
		emission += color_glow.rgb * crack * glow_amount * (1.0 - ice);
	}
	EMISSION = emission;
}

// Небо карты и боя в пустоте: тёмный фон, туманности из текстуры шума и звёзды,
// которые считаются по направлению взгляда. Дёшево: две выборки и хэш на пиксель.
shader_type sky;

uniform sampler2D nebula_noise : repeat_enable, filter_linear;
uniform vec4 base_color : source_color = vec4(0.008, 0.01, 0.025, 1.0);
uniform vec4 nebula_a : source_color = vec4(0.32, 0.1, 0.42, 1.0);
uniform vec4 nebula_b : source_color = vec4(0.05, 0.22, 0.38, 1.0);
uniform float nebula_strength = 0.3;
uniform float star_density = 220.0;
uniform float star_amount = 0.012;

float hash3(vec3 p) {
	p = fract(p * 0.3183099 + vec3(0.1, 0.17, 0.13));
	p *= 17.0;
	return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

void sky() {
	vec3 d = normalize(EYEDIR);
	vec2 uv = vec2(atan(d.x, d.z) / 6.2831853 + 0.5, acos(clamp(d.y, -1.0, 1.0)) / 3.1415927);
	float n = texture(nebula_noise, uv * vec2(2.0, 1.0)).r;
	float m = texture(nebula_noise, uv * vec2(3.0, 1.5) + vec2(0.37, 0.11)).r;
	// Туманность гуще в полосе «галактики».
	float band = exp(-pow((d.y - 0.15 + d.x * 0.35) * 2.4, 2.0));
	vec3 col = base_color.rgb;
	col += nebula_a.rgb * smoothstep(0.45, 0.9, n) * nebula_strength * (0.35 + band);
	col += nebula_b.rgb * smoothstep(0.5, 0.95, m) * nebula_strength * (0.25 + band * 0.8);
	vec3 p = d * star_density;
	vec3 cell = floor(p);
	float h = hash3(cell);
	if (h < star_amount * (1.0 + band * 2.0)) {
		vec3 offset = vec3(hash3(cell + 3.1), hash3(cell + 7.7), hash3(cell + 1.3)) * 0.5 + 0.25;
		float dist = length(fract(p) - offset);
		float bright = smoothstep(0.32, 0.0, dist) * (0.4 + hash3(cell + 9.4) * 0.9);
		vec3 tint = mix(vec3(0.75, 0.82, 1.0), vec3(1.0, 0.85, 0.7), hash3(cell + 5.5));
		col += tint * bright;
	}
	COLOR = col;
}

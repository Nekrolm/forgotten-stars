// Небо над ареной наземного боя: переход от зенита к дымке горизонта в цветах мира,
// солнце и большая соседняя планета или луна на небе.
shader_type sky;

uniform vec4 zenith_color : source_color = vec4(0.12, 0.2, 0.4, 1.0);
uniform vec4 horizon_color : source_color = vec4(0.6, 0.65, 0.75, 1.0);
uniform vec4 ground_color : source_color = vec4(0.2, 0.18, 0.15, 1.0);
uniform vec4 sun_color : source_color = vec4(1.0, 0.92, 0.8, 1.0);
uniform vec3 sun_dir = vec3(0.4, 0.45, -0.8);
uniform vec4 moon_color : source_color = vec4(0.7, 0.65, 0.6, 1.0);
uniform vec3 moon_dir = vec3(-0.5, 0.35, -0.8);
uniform float moon_size = 0.09;

float hash3(vec3 p) {
	p = fract(p * 0.3183099 + vec3(0.1, 0.17, 0.13));
	p *= 17.0;
	return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

void sky() {
	vec3 d = normalize(EYEDIR);
	float up = clamp(d.y, 0.0, 1.0);
	vec3 col = mix(horizon_color.rgb, zenith_color.rgb, pow(up, 0.55));
	if (d.y < 0.0) {
		col = mix(horizon_color.rgb, ground_color.rgb, clamp(-d.y * 4.0, 0.0, 1.0));
	}
	// Звёзды проступают в тёмном зените.
	vec3 p = d * 260.0;
	float h = hash3(floor(p));
	float dark = clamp(1.0 - dot(zenith_color.rgb, vec3(0.33)) * 3.0, 0.0, 1.0);
	if (h < 0.01 && d.y > 0.15) {
		col += vec3(0.9) * smoothstep(0.35, 0.0, length(fract(p) - 0.5)) * dark * up;
	}
	vec3 s = normalize(sun_dir);
	float sd = max(dot(d, s), 0.0);
	col += sun_color.rgb * (pow(sd, 900.0) * 6.0 + pow(sd, 18.0) * 0.35);
	vec3 m = normalize(moon_dir);
	float md = acos(clamp(dot(d, m), -1.0, 1.0));
	if (md < moon_size) {
		// Освещённая солнцем половина диска.
		vec3 tangent = normalize(d - m * dot(d, m));
		float lit = clamp(dot(tangent, normalize(s - m * dot(s, m))) * 0.5 + 0.6, 0.15, 1.0);
		float rim = smoothstep(moon_size, moon_size * 0.92, md);
		float spots = hash3(floor(d * 90.0)) * 0.15;
		col = mix(col, moon_color.rgb * (lit - spots), rim * 0.92);
	}
	COLOR = col;
}

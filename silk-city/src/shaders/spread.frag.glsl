in vec2 uv;
out vec4 color;
void main() {
  vec3 c = texture(imageA, uv).rgb * 4.;
  for (int i = 0; i < 4; i++) {
    vec2 s = vec2(i & 1, i >> 1) * 2. - 1.;
    c += texture(imageA, uv + d.xy * s).rgb;
    c += texture(imageA, uv + d.xy * (i < 2 ? vec2(s.x, 0.) : vec2(0., s.x)) * 1.4).rgb * 2.;
  }
  color = vec4(c / 16., 1.);
}

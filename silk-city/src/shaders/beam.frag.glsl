in vec2 at;
out vec4 color;
void main() {
  float x = abs(at.x);
  float a = (exp(-x * x * 60.) * .5 + exp(-x * x * 9.) * .14) * pow(max(1. - at.y, 0.), 2.6) * .42;
  a *= smoothstep(0., .02, at.y) * smoothstep(1., .7, x) * smoothstep(.9, 1., RISE) * f.beam.w;
  color = vec4(vec3(.42, .62, 1.) * f.tone.rgb * a / glowing(), 0.);
}

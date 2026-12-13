in vec2 uv;
out vec4 color;
float grain(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(.06711056, .00583715)))); }
void main() {
  vec3 c = texture(imageA, uv).rgb;
  if (d.w > .5) c = unpack(c);
  if (f.extras.w > .5) c += texture(imageB, uv).rgb * glowing();
  vec2 q = uv - .5;
  c *= 1. - .55 * dot(q, q) * smoothstep(0., 1., TILT);
  c = pow(max(c, 0.), vec3(mix(.66, .88, TILT))) * mix(1.02, 1.36, TILT);
  // Faint grain, so dark gradients do not band
  c += (grain(gl_FragCoord.xy) + grain(gl_FragCoord.yx + 31.) - 1.) / 255.;
  color = vec4(c, 1.);
}

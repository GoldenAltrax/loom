in vec2 uv;
out vec4 color;
// d.xy: sample offset, d.z: 1 on the first pass, which keeps only the bright parts, d.w: 1 if packed
void main() {
  vec3 c = vec3(0.);
  for (int i = 0; i < 4; i++) {
    vec3 k = texture(imageA, uv + d.xy * (vec2(i & 1, i >> 1) * 2. - 1.)).rgb;
    // One invalid pixel would otherwise spread across the whole blur.
    if (!(any(isnan(k)) || any(isinf(k)))) c += k;
  }
  c *= .25;
  if (d.w > .5) c = unpack(c);
  if (d.z > .5) c *= smoothstep(.55, 1.05, max(c.r, max(c.g, c.b)));
  color = vec4(c, 1.);
}

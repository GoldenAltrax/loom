in vec3 world, facade;
flat in vec3 side;
flat in vec4 info;
in float grown;
out vec4 color;

float noise(vec2 q) { return fract(sin(dot(q, vec2(41.3, 289.1))) * 4375.5); }

void main() {
  float level = info.x, height = info.y, width = info.z;
  vec3 v = normalize(f.eye.xyz - world), n = side;
  vec3 tint = mix(vec3(.08, .17, .48), vec3(.42, .62, 1.), level / 4.);
  float edge = pow(1. - clamp(dot(n, v), 0., 1.), 4.);
  vec3 c = vec3(.0035, .0055, .014) + sky(reflect(-v, n)) * (.5 + 3. * edge) + vec3(.012, .022, .065) * (.08 + edge);
  vec3 near = f.cursor.xyz - world;
  c += vec3(.1, .18, .45) * max(dot(n, normalize(near)), 0.) * 3. / (dot(near, near) + 7.);
  c += vec3(.02, .035, .1) * max(dot(n, normalize(GLOW_FROM + vec3(0., .3, 0.))), 0.);

  if (width < .1) { // antenna
    c = tint * .5 * smoothstep(height * 1.05, height * 1.2, facade.y) + .004;
  } else if (n.y > .5) { // roof: a fine lit outline
    vec2 e = abs(facade.xz) * 2. / width;
    float m = max(e.x, e.y), fw = fwidth(m), line = smoothstep(.9 - fw, .94, m);
    c += tint * (.012 * step(.5, level) + .3 * line * (level < .5 ? .05 : .15 + .16 * level));
  } else if (level > .5) { // windows
    float s = (abs(n.x) > .5 ? facade.z : facade.x) / width;
    vec2 q = vec2(s * (width > .5 ? 7. : 5.) + .5, facade.y * 8.), id = floor(q), o = abs(fract(q) - .5), fw = fwidth(q);
    vec2 plot = floor(world.xz + .5);
    float r = noise(id + plot * 3.1 + n.xz * 7.);
    float glow = pow(r, 11.) * 1.5 + pow(r, 3.) * .075 + .008;
    glow *= step(noise(id.yx + plot), grown * 1.4 - .35); // lights come on as it rises
    float pane = smoothstep(.34 + fw.x * .5, .34 - fw.x * .5, o.x) * smoothstep(.27 + fw.y * .5, .27 - fw.y * .5, o.y);
    pane = mix(pane, .3, smoothstep(.5, 1.2, max(fw.x, fw.y)));
    c += mix(tint, vec3(.62, .76, 1.), pow(r, 14.) * .6) * glow * pane * (.5 + .2 * level) * smoothstep(.5, .46, abs(s));
    float corner = smoothstep(.465 - fwidth(s), .5, abs(s));
    c += tint * corner * (.05 + .1 * edge + .12 * smoothstep(height * .5, height, facade.y));
    c += vec3(.04, .09, .3) * exp(-facade.y * 2.4) * .3;
  }
  c += tint * info.w * .22;
  color = vec4(d.x < 0. ? max(c, 0.) * exp(-facade.y * .42) : finish(haze(c, world)), 1.);
}

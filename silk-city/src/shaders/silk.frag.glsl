in vec3 world, at;
in mat3x2 turn;
in vec2 swollen;
out vec4 color;

float noise(float n) { return fract(sin(n * 91.7 + 3.1) * 4758.5); }
float pulse(float along, float seed, float len) {
  return pow(fract(along / len - TIME * (.05 + .05 * seed) + seed * 7.), 14.);
}

vec3 threads(vec2 p) {
  vec2 fw = fwidth(p);
  vec3 sum = vec3(0.);
  { // streets along the year
    float seed = noise(floor(p.y)), off = abs(fract(p.y) - .5), w = max(fw.y, .012);
    float line = smoothstep(w * 1.5, 0., off) * min(1., .02 / w) * step(abs(p.y), 4.6);
    sum += line * (.03 + 1.3 * pulse(seed > .5 ? p.x : -p.x, seed, 30.)) * exp(-max(abs(p.x) - 27., 0.) * .16);
  }
  { // a few that cross it and run over the hills
    float seed = noise(floor(p.x) + 40.), off = abs(fract(p.x) - .5), w = max(fw.x, .012);
    float line = smoothstep(w * 1.5, 0., off) * min(1., .02 / w) * step(.62, seed) * step(abs(p.x), 27.);
    sum += line * (.02 + 1.1 * pulse(abs(p.y), seed, 22.)) * exp(-abs(p.y) * .085);
  }
  return sum * vec3(.42, .62, 1.) * RISE * smoothstep(.75, 1., TILT);
}

void main() {
  vec2 p = world.xz, uv = gl_FragCoord.xy / f.screen.xy;
  float ground = bed(p), size = amplitude() * mix(.3, 1., OPENING), level = .95 * ground * flattening();

  // Height and slope of the folds together, instead of measuring the height three times
  vec3 s = sin(at), k = cos(at);
  vec2 r = sqrt(s.yz * s.yz + softness());
  float woven = .62 * s.x + dot(vec2(.34, .12), 1. - r), y = woven * size * (1. - level);
  vec2 slope = turn * vec3(.62 * k.x, -vec2(.34, .12) * s.yz * k.yz / r) * (1. - level)
             + woven * level * sign(p) * max(abs(p) - vec2(26., 3.), 0.) / 11.;
  slope = slope * size + swollen;
  vec3 n = normalize(vec3(-slope.x, 1., -slope.y)), v = normalize(f.eye.xyz - world);
  // Clamped at both ends: rounding can push it past 1, and pow() of a negative is not a number.
  float facing = clamp(dot(n, v), 0., 1.);

  // Satin: one stretched highlight along the weave, one soft round one
  vec3 grain = normalize(cross(n, vec3(.58, .12, -.81)));
  vec3 key = normalize(vec3(.55 + f.screen.z * .2, .62, -.75 - f.screen.w * .15)), fill = normalize(vec3(-.8, .45, .25));
  float lit = max(dot(n, key), 0.), filled = max(dot(n, fill), 0.);
  vec3 h = normalize(key + v);
  float th = dot(grain, h), streak = pow(max(1. - th * th, 0.), 30.) * lit;
  float sheen = pow(max(dot(n, h), 0.), 24.), rim = pow(1. - facing, 2.6);
  vec3 c = vec3(.004, .007, .018) + vec3(.018, .04, .135) * lit * lit * mix(1.35, 1., TILT) + vec3(.012, .018, .06) * filled;
  c += vec3(.2, .34, .8) * streak * mix(.5, .4, TILT) + vec3(.5, .65, 1.) * sheen * mix(.21, .15, TILT) + vec3(.04, .085, .26) * rim * lit;
  c *= .45 + .55 * smoothstep(-.8, .85, y / amplitude());
  c *= mix(1., .36, smoothstep(0., .7, TILT));

  if (f.extras.z > .5 && TILT > 0.) { // light from behind the hills catches the crests
    vec3 low = normalize(GLOW_FROM + vec3(0., .22, 0.));
    float glint = pow(max(dot(normalize(low + v), n), 0.), 9.);
    c += TILT * (vec3(.13, .23, .6) * pow(1. - facing, 3.5) * max(dot(n, low) + .25, 0.) + vec3(.05, .085, .2) * glint) * (1. - .8 * ground);
  }
  if (RISE > 0.) {
    c += vec3(.08, .17, .56) * min(texture(lightMap, p / vec2(64., 24.) + .5).r, .8) * RISE * (.06 + .4 * streak + .2 * rim);
    if (f.extras.x > .5 && flattening() > 0.) { // the city in satin: blurred, stretched, bent by the folds
      vec2 bent = uv + vec2(slope.x * .8 + slope.y * .5, -.35 * (slope.x - slope.y)) * .045;
      vec3 r = vec3(0.);
      for (int i = 0; i < 7; i++) {
        float k = float(i) - 3.;
        r += textureLod(imageA, bent + vec2(0., k * .009), 1.6 + abs(k) * .5).rgb * exp(-k * k * .13);
      }
      c += r / 4.4 * (.5 + 2.6 * pow(1. - facing, 2.2)) * (.35 + .65 * ground) * RISE * flattening();
      c *= 1. - .25 * ground * RISE;
    }
    if (f.extras.y > .5) c += threads(p);
  }
  if (TILT > 0.) c = haze(c, world);

  // Shade behind the headline and the menu
  float tall = step(f.screen.x, f.screen.y);
  float text = mix(smoothstep(-.05, .8, uv.x * .75 + uv.y * .55), smoothstep(.1, .72, uv.y), tall);
  c *= mix(1., mix(.16, 1., text) * mix(.34, 1., smoothstep(1.02, .8, uv.y)), f.grid.w);

  if (OPENING < 1.) { // light sweeps in from the top right
    float at = (1. - uv.x) * .62 + (1. - uv.y) * .38 + .05 * sin(uv.y * 5. + uv.x * 3.);
    float front = OPENING * 1.75 - .3, open = smoothstep(front, front - .42, at);
    float crest = exp(-pow((at - front + .2) * 6., 2.)) * (1. - OPENING);
    c = c * open * (1. + crest * 1.3) + vec3(.12, .2, .5) * (streak + sheen) * crest * open * .35;
  }
  color = vec4(finish(c), 1.);
}

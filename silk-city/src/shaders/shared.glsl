#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;

// Matches FrameValues in scene.rs
layout(std140) uniform Frame {
  mat4 view;
  vec4 eye;     // xyz, w: time
  vec4 right;   // xyz, w: tilt, 0 overhead to 1 city view
  vec4 up;      // xyz, w: rise, 0 no city to 1 full height
  vec4 back;    // xyz, w: opening, 0 dark to 1 lit
  vec4 lens;    // focal, aspect, shift x, shift y
  vec4 grid;    // bottom, top, crowding, text shade
  vec4 screen;  // width, height, cursor x, cursor y
  vec4 cursor;  // xyz in the world, w: highlighted day
  vec4 tone;    // rgb tint, w: overall light
  vec4 extras;  // reflections, threads, horizon, glow
  vec4 beam;    // xyz, w: strength
  vec4 gather;  // centre x, y, half width, amount
} f;
layout(std140) uniform Draw { vec4 d; };

uniform sampler2D swellMap, lightMap, imageA, imageB;

#define TIME f.eye.w
#define TILT f.right.w
#define RISE f.up.w
#define OPENING f.back.w

// ---- the cloth ----
// Where p sits within each of the three sets of folds, and how fast that changes across the cloth.
// Both vary so slowly that a vertex can work them out and the pixels between can share the answer.
void phases(vec2 p, out vec3 at, out mat3x2 turn) {
  const float c = .81388, s = -.58104;
  p = mat2(c, s, -s, c) * vec2(p.x, -p.y) / 6.;
  float a = p.y * 1.25 + TIME * .13, b = p.x * 1.1 - TIME * .09;
  vec2 q = p + vec2(.42 * sin(a), .3 * cos(b));
  vec3 k = q.y * vec3(.8, 1.1, 1.5) + TIME * vec3(.1, -.1, .12);
  at = q.x * vec3(1.7, 1.9, 4.1) + vec3(1.3, .9, 1.5) * sin(k) + vec3(0., .6, -.7 * q.y);
  vec3 tx = vec3(1.7, 1.9, 4.1), ty = vec3(1.04, .99, 2.25) * cos(k) - vec3(0., 0., .7);
  vec3 gx = tx - ty * .33 * sin(b), gy = tx * .525 * cos(a) + ty;
  turn = transpose(mat2x3(c * gx + s * gy, s * gx - c * gy)) / 6.;
}
vec2 softness() { return mix(.03, .09, TILT) * vec2(1., 1.6); }

float weave(vec3 at) {
  vec3 s = sin(at);
  return .62 * s.x + dot(vec2(.34, .12), 1. - sqrt(s.yz * s.yz + softness()));
}

// Flat ground under the city, blending into the hills around it
float bed(vec2 p) { vec2 e = max(abs(p) - vec2(26., 3.), 0.); return exp(-dot(e, e) / 22.); }

float amplitude() { return mix(4.4, 1.9, TILT); }
float flattening() { return smoothstep(.15, .7, TILT); } // 1 once the ground under the city is level

float cloth(vec2 p) {
  vec3 at; mat3x2 turn;
  phases(p, at, turn);
  return weave(at) * amplitude() * mix(.3, 1., OPENING) * (1. - .95 * bed(p) * flattening());
}

// Height and slope of the cursor swell. B-spline lookup, so the coarse grid never shows.
vec3 swell(vec2 p) {
  const vec2 n = vec2(120., 72.);
  vec2 u = (p / vec2(60., 36.) + .5) * n - .5, t = fract(u);
  u -= t;
  vec2 a = t * t, b = a * t;
  vec2 w0 = (1. - 3. * t + 3. * a - b) / 6., w1 = (4. - 6. * a + 3. * b) / 6., w3 = b / 6., w2 = 1. - w0 - w1 - w3;
  vec2 g0 = w0 + w1, g1 = w2 + w3, h0 = (u - .5 + w1 / g0) / n, h1 = (u + 1.5 + w3 / g1) / n;
  return g0.y * (g0.x * texture(swellMap, h0).rgb + g1.x * texture(swellMap, vec2(h1.x, h0.y)).rgb)
       + g1.y * (g0.x * texture(swellMap, vec2(h0.x, h1.y)).rgb + g1.x * texture(swellMap, h1).rgb);
}

// ---- the air ----
const vec3 GLOW_FROM = vec3(.93, 0., -.37);

vec3 sky(vec3 dir) {
  vec3 c = vec3(.0016, .0027, .0068);
  if (f.extras.z < .5) return c;
  float az = max(dot(normalize(dir.xz + 1e-5), normalize(GLOW_FROM.xz)), 0.);
  float el = sqrt((dir.y + .07) * (dir.y + .07) + .0006) - .02;
  c += vec3(.0035, .0075, .026) * exp(-el * 11.) * (.1 + .9 * pow(az, 3.));
  c += vec3(.04, .078, .21) * exp(-el * 34.) * pow(az, 10.);
  return c;
}

vec3 haze(vec3 c, vec3 world) {
  vec3 ray = world - f.eye.xyz;
  float z = length(ray), k = 1. - exp(-pow(z * .0145, 2.4));
  k = max(k, smoothstep(58., 86., z));
  if (f.extras.z > .5) k = max(k, .1 * exp(-max(world.y + 1., 0.) * 1.1) * smoothstep(18., 46., z));
  return mix(c, sky(normalize(vec3(ray.x, -.07 * z, ray.z))), k * TILT);
}

// Final colour before glow: tinted, dimmed, and never negative
// d.y: 1 when drawing into packed storage, which holds square roots from 0 to 1
vec3 finish(vec3 c) {
  c = max(c, 0.) * f.tone.rgb * f.tone.w;
  c /= c + .62;
  return d.y > .5 ? sqrt(c) : c * 1.35;
}
vec3 unpack(vec3 c) { return c * c * 1.35; }

// How strongly the glow is added back. The beam travels with it, so it divides by the same amount.
float glowing() { return mix(.17, .34, TILT); }

vec3 screenRay(vec2 n) {
  return f.right.xyz * (n.x - f.lens.z) * f.lens.y / f.lens.x + f.up.xyz * (n.y - f.lens.w) / f.lens.x - f.back.xyz;
}

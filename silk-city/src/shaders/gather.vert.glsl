layout(location = 0) in vec2 at; // along 0..1, side -1..1
out float side, shine;

const float COUNT = 26.;
float seed, lane;

float apart(float x) { return smoothstep(0., 1.05, max(abs(x - f.gather.x) - f.gather.z, 0.)); }
vec2 path(float x) {
  float fan = (lane - .5) * 1.5 + .07 * sin(x * 3.1 + TIME * .22 + seed * 6.3) + .03 * sin(x * 7. - TIME * .17 + seed * 20.);
  return vec2(x, f.gather.y + fan * mix(.7, apart(x), f.gather.w));
}

void main() {
  lane = float(gl_InstanceID) / (COUNT - 1.);
  seed = fract(sin(lane * 91.7 + 1.3) * 4758.5);
  float x = at.x * 2.5 - 1.25;
  vec2 p = path(x), ahead = path(x + .01), px = f.screen.xy * .5;
  vec2 dir = normalize((ahead - p) * px), across = vec2(-dir.y, dir.x) / px;
  side = at.y;
  float loose = apart(x), run = fract(abs(x - f.gather.x) * .55 + TIME * .07 + seed);
  shine = f.gather.w * smoothstep(1.25, .8, abs(x)) * mix(.05, .1 + .9 * pow(run, 18.), loose);
  gl_Position = vec4(p + across * at.y * max(1.6, f.screen.y / 620.), -.5, 1.);
}

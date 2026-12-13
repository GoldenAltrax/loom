in vec2 uv;
out vec4 color;
void main() {
  vec3 dir = normalize(screenRay(uv * 2. - 1.)), c = sky(dir);
  if (f.extras.z > .5 && dir.y > 0.) {
    vec2 q = vec2(atan(dir.x, -dir.z), dir.y) * 70.;
    float r = fract(sin(dot(floor(q), vec2(12.98, 78.23))) * 43758.5);
    if (r > .93) {
      vec2 m = fract(q) - vec2(.3 + .4 * fract(r * 57.), .3 + .4 * fract(r * 91.));
      c += vec3(.5, .65, 1.) * exp(-dot(m, m) * 700.) * (r - .93) * 7. * (.65 + .35 * sin(TIME * .7 + r * 400.)) * smoothstep(.03, .2, dir.y);
    }
  }
  color = vec4(finish(c), 1.);
}

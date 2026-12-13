layout(location = 0) in vec2 cell;
out vec3 world, at;
out mat3x2 turn;
out vec2 swollen;

// The grid is laid out on the screen, then dropped onto the cloth, so detail is even at every distance.
void main() {
  float v = 1. - pow(1. - cell.y, f.grid.z);
  vec3 ray = screenRay(vec2(cell.x * 1.3, mix(f.grid.x, f.grid.y, v)));
  float t = ray.y < -1e-4 ? min(f.eye.y / -ray.y, 130.) : 130.;
  vec2 p = (f.eye.xyz + ray * t).xz;
  phases(p, at, turn);
  vec3 s = swell(p);
  swollen = s.yz;
  world = vec3(p.x, weave(at) * amplitude() * mix(.3, 1., OPENING) * (1. - .95 * bed(p) * flattening()) + s.x, p.y);
  gl_Position = f.view * vec4(world, 1.);
}

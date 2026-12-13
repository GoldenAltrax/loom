layout(location = 0) in vec2 corner;
out vec2 at;
void main() {
  at = vec2(corner.x, corner.y * .5 + .5);
  vec3 p = f.beam.xyz + f.right.xyz * corner.x * .55 + vec3(0., at.y * 11., 0.);
  gl_Position = f.view * vec4(p, 1.);
}

layout(location = 0) in vec3 corner;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec4 day;   // x, z, level, height
layout(location = 3) in vec4 tier;  // width, bottom, top, day number
out vec3 world, facade;
flat out vec3 side;
flat out vec4 info;                 // level, height, width, highlighted
out float grown;

// d.x: 1 for the city, -1 for its mirror image
void main() {
  float r = fract(sin(day.x * 12.9 + day.y * 78.2) * 437.5);
  float g = clamp(RISE * 2.1 - length(day.xy * vec2(1., .6) + vec2(4., 0.)) / 30. - r * .12, 0., 1.);
  g = 1. - pow(1. - g, 3.);
  // While the ground is still folded a flat foundation would cut through it, so the city waits below.
  float base = cloth(day.xy) + swell(day.xy).x - .1, sink = 5.5 * (1. - flattening()), y = mix(tier.y, tier.z, corner.y + .5) * g;
  world = vec3(corner.x * tier.x + day.x, base + y - sink, corner.z * tier.x + day.y);
  facade = vec3(corner.x * tier.x, y, corner.z * tier.x);
  side = normal;
  grown = g;
  info = vec4(day.z, day.w, tier.x, abs(tier.w - f.cursor.w) < .5 ? 1. : 0.);
  vec3 at = world;
  if (d.x < 0.) at.y = g < .03 ? -99. : 2. * base + .1 - max(at.y, base);
  gl_Position = f.view * vec4(at, 1.);
}

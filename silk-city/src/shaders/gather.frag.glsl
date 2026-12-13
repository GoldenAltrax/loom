in float side, shine;
out vec4 color;
void main() { color = vec4(vec3(.42, .62, 1.) * f.tone.rgb * shine * smoothstep(1., .1, abs(side)), 0.); }

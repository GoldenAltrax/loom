// The browser side of Loom: hands WebGL2 to the Rust code and nothing more.
// Source for the engine itself is in ../loom, and for the effects in ../silk-city.

const SETTINGS = ['reflections', 'threads', 'horizon', 'glow', 'swell', 'speed', 'brightness'];
const BASE_ACCENT = [0x8f, 0xb0, 0xf8]; // the blue the shaders were mixed in

async function compile(url, imports) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: ${response.status}`);
  const type = response.headers.get('content-type') || '';
  if (WebAssembly.instantiateStreaming && type.startsWith('application/wasm')) {
    return (await WebAssembly.instantiateStreaming(response, imports)).instance;
  }
  // Some shared hosts send .wasm with the wrong type. The slower route does not mind.
  return (await WebAssembly.instantiate(await response.arrayBuffer(), imports)).instance;
}

function drawingLayer(gl, memory) {
  const floats = (at, n) => new Float32Array(memory().buffer, at, n);
  const words = (at, n) => new Uint32Array(memory().buffer, at, n);
  const decoder = new TextDecoder();
  const text = (at, n) => decoder.decode(new Uint8Array(memory().buffer, at, n));

  const hdr = !!gl.getExtension('EXT_color_buffer_float');
  const parallel = gl.getExtension('KHR_parallel_shader_compile');
  const maxSamples = gl.getParameter(gl.MAX_SAMPLES);
  const colour = hdr ? [gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT] : [gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE];
  const FORMATS = [[gl.R16F, gl.RED, gl.FLOAT], [gl.RGBA16F, gl.RGBA, gl.FLOAT]];

  const things = [null]; // 0 is the screen
  const keep = (thing) => things.push(thing) - 1;
  const programs = [];
  let checked = false;

  const block = (slot, bytes) => {
    const buffer = gl.createBuffer();
    gl.bindBufferBase(gl.UNIFORM_BUFFER, slot, buffer);
    gl.bufferData(gl.UNIFORM_BUFFER, bytes, gl.DYNAMIC_DRAW);
    return buffer;
  };
  const frameBlock = block(0, 256);
  const drawBlock = block(1, 16);

  const fill = (kind, data) => {
    const buffer = gl.createBuffer();
    gl.bindBuffer(kind, buffer);
    gl.bufferData(kind, data, gl.STATIC_DRAW);
    return buffer;
  };
  const makeTexture = (w, h, [inner, format, type], mips) => {
    const id = gl.createTexture();
    gl.activeTexture(gl.TEXTURE7);
    gl.bindTexture(gl.TEXTURE_2D, id);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mips ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    if (mips) gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAX_LEVEL, 4); // nothing reads smaller copies
    gl.texImage2D(gl.TEXTURE_2D, 0, inner, w, h, 0, format, type, null);
    return id;
  };
  const renderbuffer = (point, format, w, h, samples) => {
    const id = gl.createRenderbuffer();
    gl.bindRenderbuffer(gl.RENDERBUFFER, id);
    gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, format, w, h);
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, point, gl.RENDERBUFFER, id);
    return id;
  };

  return {
    program(s, sl, v, vl, f, fl) {
      const program = gl.createProgram();
      const shared = text(s, sl);
      const shaders = [[gl.VERTEX_SHADER, text(v, vl)], [gl.FRAGMENT_SHADER, text(f, fl)]].map(([kind, source]) => {
        const shader = gl.createShader(kind);
        gl.shaderSource(shader, shared + source);
        gl.compileShader(shader);
        gl.attachShader(program, shader);
        return shader;
      });
      gl.linkProgram(program);
      programs.push({ program, shaders });
      return keep(program);
    },
    ready() {
      if (checked) return 1;
      if (parallel && programs.some((p) => !gl.getProgramParameter(p.program, parallel.COMPLETION_STATUS_KHR))) return 0;
      for (const { program, shaders } of programs) {
        if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
          throw new Error(shaders.map((s) => gl.getShaderInfoLog(s)).join('') || gl.getProgramInfoLog(program) || 'shader');
        }
        gl.useProgram(program);
        ['Frame', 'Draw'].forEach((name, slot) => {
          const index = gl.getUniformBlockIndex(program, name);
          if (index !== gl.INVALID_INDEX) gl.uniformBlockBinding(program, index, slot);
        });
        ['swellMap', 'lightMap', 'imageA', 'imageB'].forEach((name, slot) => {
          gl.uniform1i(gl.getUniformLocation(program, name), slot);
        });
      }
      checked = true;
      return 1;
    },
    mesh(attrs, na, verts, nv, inst, ni, idx, nx, strip) {
      const vao = gl.createVertexArray();
      gl.bindVertexArray(vao);
      const list = words(attrs, na * 3).slice();
      const stride = [0, 0];
      for (let i = 0; i < na; i++) stride[list[i * 3 + 2]] += list[i * 3 + 1];
      const buffers = [fill(gl.ARRAY_BUFFER, floats(verts, nv)), ni ? fill(gl.ARRAY_BUFFER, floats(inst, ni)) : null];
      const offset = [0, 0];
      for (let i = 0; i < na; i++) {
        const [slot, size, each] = list.subarray(i * 3, i * 3 + 3);
        gl.bindBuffer(gl.ARRAY_BUFFER, buffers[each]);
        gl.enableVertexAttribArray(slot);
        gl.vertexAttribPointer(slot, size, gl.FLOAT, false, stride[each] * 4, offset[each] * 4);
        gl.vertexAttribDivisor(slot, each);
        offset[each] += size;
      }
      if (nx) fill(gl.ELEMENT_ARRAY_BUFFER, words(idx, nx));
      gl.bindVertexArray(null);
      return keep({ vao, instances: buffers[1], indices: nx, vertices: nv / stride[0], strip });
    },
    set_instances(mesh, at, n) {
      gl.bindBuffer(gl.ARRAY_BUFFER, things[mesh].instances);
      gl.bufferData(gl.ARRAY_BUFFER, floats(at, n), gl.STATIC_DRAW);
    },
    texture(w, h, format) {
      return keep({ texture: makeTexture(w, h, FORMATS[format]), w, h, format: FORMATS[format] });
    },
    upload(id, at, n) {
      const { texture, w, h, format } = things[id];
      gl.activeTexture(gl.TEXTURE7);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, format[1], format[2], floats(at, n));
    },
    target(w, h, samples, depth, mips, packed) {
      const target = { framebuffer: gl.createFramebuffer(), renderbuffers: [], w, h };
      const s = Math.min(samples, maxSamples);
      const paint = packed ? [gl.RGB10_A2, gl.RGBA, gl.UNSIGNED_INT_2_10_10_10_REV] : colour;
      if (!samples) target.texture = makeTexture(w, h, paint, mips);
      gl.bindFramebuffer(gl.FRAMEBUFFER, target.framebuffer);
      if (samples) target.renderbuffers.push(renderbuffer(gl.COLOR_ATTACHMENT0, paint[0], w, h, s));
      else gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, target.texture, 0);
      if (depth) target.renderbuffers.push(renderbuffer(gl.DEPTH_ATTACHMENT, gl.DEPTH_COMPONENT24, w, h, s));
      if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE && !gl.isContextLost()) throw new Error('framebuffer');
      return keep(target);
    },
    free_target(id) {
      const t = things[id];
      gl.deleteFramebuffer(t.framebuffer);
      t.renderbuffers.forEach((r) => gl.deleteRenderbuffer(r));
      if (t.texture) gl.deleteTexture(t.texture);
      things[id] = null;
    },
    frame_values(at, n) {
      gl.bindBuffer(gl.UNIFORM_BUFFER, frameBlock);
      gl.bufferSubData(gl.UNIFORM_BUFFER, 0, floats(at, n));
    },
    draw_values(a, b, c, d) {
      gl.bindBuffer(gl.UNIFORM_BUFFER, drawBlock);
      gl.bufferSubData(gl.UNIFORM_BUFFER, 0, new Float32Array([a, b, c, d]));
    },
    bind(slot, id) {
      gl.activeTexture(gl.TEXTURE0 + slot);
      gl.bindTexture(gl.TEXTURE_2D, things[id].texture);
    },
    begin(id, w, h, clear) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, id ? things[id].framebuffer : null);
      gl.viewport(0, 0, w, h);
      if (clear) {
        gl.depthMask(true);
        gl.clearColor(0, 0, 0, 1);
        gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      }
    },
    draw(program, mesh, instances, mode) {
      const SOLID = 0, BACKDROP = 1, LIGHT = 2, COVER_ADD = 4;
      const flip = (cap, on) => (on ? gl.enable(cap) : gl.disable(cap));
      flip(gl.DEPTH_TEST, mode <= LIGHT);
      gl.depthFunc(mode === BACKDROP ? gl.LEQUAL : gl.LESS);
      gl.depthMask(mode === SOLID);
      flip(gl.BLEND, mode === LIGHT || mode === COVER_ADD);
      gl.blendFunc(gl.ONE, gl.ONE);
      const m = things[mesh];
      gl.useProgram(things[program]);
      gl.bindVertexArray(m.vao);
      if (m.indices) gl.drawElements(gl.TRIANGLES, m.indices, gl.UNSIGNED_INT, 0);
      else gl.drawArraysInstanced(m.strip ? gl.TRIANGLE_STRIP : gl.TRIANGLES, 0, m.vertices, instances);
    },
    resolve(from, to, w, h) {
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, things[from].framebuffer);
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, things[to].framebuffer);
      gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
    },
    blur_chain(id) {
      gl.activeTexture(gl.TEXTURE7);
      gl.bindTexture(gl.TEXTURE_2D, things[id].texture);
      gl.generateMipmap(gl.TEXTURE_2D);
    },
  };
}

const linear = (v) => (v / 255) ** 2.2;

/**
 * Starts the engine on a canvas.
 * Options: wasm (url), lite (phones), still (no motion), accent ('#rrggbb'),
 * plus any of: reflections, threads, horizon, glow, swell, speed, brightness.
 */
export async function start(canvas, options = {}) {
  const gl = canvas.getContext('webgl2', { antialias: false, depth: false, alpha: false, powerPreference: 'high-performance' });
  if (!gl) throw new Error('WebGL2 is not available');
  let instance;
  instance = await compile(options.wasm || 'loom.wasm', { loom: drawingLayer(gl, () => instance.exports.memory) });
  const rust = instance.exports;
  rust.boot(options.lite ? 1 : 0);

  const loom = {
    gl,
    pose: rust.pose,
    point: rust.point,
    travel: rust.travel,
    gather: rust.gather,
    pick: rust.pick,
    highlight: rust.highlight,
    bestDay: rust.best_day,
    dayX: rust.day_x,
    fps: rust.fps,
    scale: rust.scale,
    /** Say so when skipping frames on purpose, or the engine will think the device is slow. */
    rest: (on) => rust.rest(on ? 1 : 0),
    still: (on) => rust.still(on ? 1 : 0),
    set(name, value) {
      const which = SETTINGS.indexOf(name);
      if (which >= 0 && Number.isFinite(+value)) rust.setting(which, +value);
    },
    accent(hex) {
      const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex.trim());
      if (m) rust.tone(...BASE_ACCENT.map((base, i) => linear(parseInt(m[i + 1], 16)) / linear(base)));
    },
    /** days: [{ date, count, level }], oldest first */
    days(days) {
      const list = days.slice(-rust.days_limit());
      const into = new Float32Array(rust.memory.buffer, rust.days_buffer(), list.length * 2);
      list.forEach((d, i) => into.set([d.level, d.count], i * 2));
      rust.set_days(list.length, list.length ? new Date(`${list[0].date}T00:00:00Z`).getUTCDay() : 0);
    },
    /** Draws a frame. False until the shaders are ready. */
    frame(dt) {
      const density = Math.min(devicePixelRatio || 1, options.lite ? 1.75 : 2) * rust.scale();
      const w = Math.max(1, Math.round(canvas.clientWidth * density));
      const h = Math.max(1, Math.round(canvas.clientHeight * density));
      if (canvas.width !== w || canvas.height !== h) {
        canvas.width = w;
        canvas.height = h;
        rust.size(w, h);
      }
      return rust.frame(dt) === 1;
    },
  };
  rust.size(canvas.width, canvas.height);
  SETTINGS.forEach((name) => name in options && loom.set(name, options[name]));
  if (options.accent) loom.accent(options.accent);
  loom.still(options.still);
  return loom;
}

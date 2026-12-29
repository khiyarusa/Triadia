export const profiler = $state({
  overlayOn: false,
  runtime: {
    fps: 0,
    frameMs: 0,
    drawCalls: 0,
    triangles: 0,
    textureMb: 0,
    entities: 0,
    instances: 0
  },
  textureMb: 0
});

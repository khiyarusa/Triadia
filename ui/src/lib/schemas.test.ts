import { describe, expect, it } from 'vitest';
import { componentSchemas, componentOrder, defaultComponent, meshShapeDefault } from './schemas';

describe('IR component schemas (stage 03 inspector)', () => {
  it('covers every IR component in the closed order', () => {
    expect([...componentOrder].sort()).toEqual(Object.keys(componentSchemas).sort());
    for (const type of componentOrder) {
      const schema = componentSchemas[type];
      expect(schema.type, type).toBe(type);
      expect(schema.label, type).toBeTruthy();
      expect(schema.fields.length, type).toBeGreaterThan(0);
      const keys = schema.fields.map((f) => f.key);
      expect(new Set(keys).size, type).toBe(keys.length);
    }
  });

  it('generates typed defaults for every component', () => {
    for (const type of componentOrder) {
      const component = defaultComponent(type, 'behavior-1');
      expect(component.type, type).toBe(type);
      expect(JSON.parse(JSON.stringify(component))).toEqual(component);
      const fields = componentSchemas[type].fields.map((f) => f.key);
      const expectedKeys = fields.filter((key) => key in component);
      for (const key of expectedKeys) {
        expect(component[key], `${type}.${key}`).not.toBeUndefined();
      }
    }
  });

  it('covers every v1 mesh shape kind', () => {
    const kinds = ['box', 'sphere', 'cylinder', 'capsule', 'plane', 'ramp', 'cone'];
    for (const kind of kinds) {
      const shape = meshShapeDefault(kind);
      expect(shape.kind, kind).toBe(kind);
      expect(JSON.parse(JSON.stringify(shape))).toEqual(shape);
    }
  });
});

import { describe, expect, it } from 'vitest';
import { en, fa, missingKeys } from './i18n.svelte';

describe('stage 57 UI polish contracts', () => {
  it('has fa/en parity and no filler copy', () => {
    expect(missingKeys()).toEqual([]);
    const banned = /lorem ipsum|placeholder text|coming soon|AI-generated|TODO:/i;
    for (const [k, v] of Object.entries(en)) {
      expect(banned.test(v), `en:${k}`).toBe(false);
      expect(v.length, `en:${k} too long`).toBeLessThanOrEqual(520);
    }
    for (const [k, v] of Object.entries(fa)) {
      expect(banned.test(v), `fa:${k}`).toBe(false);
      expect(v.length, `fa:${k} too long`).toBeLessThanOrEqual(560);
    }
  });
});

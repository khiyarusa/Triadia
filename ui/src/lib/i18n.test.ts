import { describe, expect, it } from 'vitest';
import { missingKeys, en, fa } from './i18n.svelte';

describe('locale parity', () => {
  it('has the same keys in fa and en', () => {
    expect(missingKeys()).toEqual([]);
  });

  it('has no empty strings', () => {
    for (const [key, value] of [...Object.entries(en), ...Object.entries(fa)]) {
      expect(value.trim(), key).not.toBe('');
    }
  });
});

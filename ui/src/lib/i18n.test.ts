import { describe, expect, it } from 'vitest';
import { missingKeys, en, fa, faDigits, i18n, localizedNumber } from './i18n.svelte';

describe('locale parity', () => {
  it('has the same keys in fa and en', () => {
    expect(missingKeys()).toEqual([]);
  });

  it('has no empty strings', () => {
    for (const [key, value] of [...Object.entries(en), ...Object.entries(fa)]) {
      expect(value.trim(), key).not.toBe('');
    }
  });

  it('formats numbers with Persian digits in fa and Latin in en', () => {
    i18n.locale = 'fa';
    expect(faDigits(1234)).toBe('۱۲۳۴');
    expect(localizedNumber(12.5)).toBe('۱۲.۵');
    expect(i18n.dir()).toBe('rtl');
    i18n.locale = 'en';
    expect(localizedNumber(12.5)).toBe('12.5');
    expect(i18n.dir()).toBe('ltr');
  });
});

import { describe, expect, it } from 'vitest';
import { versionName } from './versionName';

describe('versionName', () => {
  it('adds a leading v to a bare version number', () => {
    expect(versionName('3.2.0')).toBe('v3.2.0');
    expect(versionName('3.2')).toBe('v3.2');
    expect(versionName('3')).toBe('v3');
    expect(versionName('3.2.0-rc.1')).toBe('v3.2.0-rc.1');
  });

  it('keeps a name that already starts with v', () => {
    expect(versionName('v3.2.0')).toBe('v3.2.0');
    expect(versionName('3.2.0')).toBe(versionName('v3.2.0'));
  });

  it('keeps any other name as typed', () => {
    expect(versionName('spring-release')).toBe('spring-release');
    expect(versionName('V3.2.0')).toBe('V3.2.0');
    expect(versionName('2026.12 beta')).toBe('2026.12 beta');
  });

  it('removes surrounding spaces', () => {
    expect(versionName('  3.2.0 ')).toBe('v3.2.0');
    expect(versionName('  ')).toBe('');
  });
});

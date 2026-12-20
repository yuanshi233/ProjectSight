import tseslint from 'typescript-eslint';

export default [
  { ignores: ['dist/**', '.tmp/**'] },
  ...tseslint.configs.recommended,
  {
    files: ['**/*.mjs'],
    rules: { 'no-undef': 'error', 'no-unused-vars': 'error' },
  },
];

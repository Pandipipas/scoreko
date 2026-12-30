// @ts-check
import eslint from '@eslint/js';
import { defineConfigWithVueTs, vueTsConfigs } from '@vue/eslint-config-typescript';
import eslintConfigPrettier from 'eslint-config-prettier';
import pluginVue from 'eslint-plugin-vue';
import tseslint from 'typescript-eslint';

export default tseslint.config([
  {
    ignores: [
      'dist/**/*',
      'dashboard/**/*',
      'graphics/**/*',
      'src-tauri/**/*',
      'static/lib/purify.min.js',
    ],
  },
  {
    extends: defineConfigWithVueTs(pluginVue.configs['flat/recommended'], vueTsConfigs.recommended),
    rules: {
      'vue/multi-word-component-names': ['error', { ignores: ['main'] }],
      'vue/block-order': ['error', { order: ['script', 'template', 'style'] }],
      'vue/define-emits-declaration': ['error', 'type-literal'],
      'vue/define-props-declaration': ['error', 'type-based'],
      '@typescript-eslint/consistent-type-imports': ['error', { prefer: 'type-imports' }],
      '@typescript-eslint/consistent-type-definitions': ['error', 'interface'],
    },
    files: [
      'src/bridge/**/*.ts',
      'src/bridge/**/*.vue',
      'src/shared/**/*.ts',
      'src/dashboard/**/*.ts',
      'src/dashboard/**/*.vue',
      'src/graphics/**/*.ts',
      'src/graphics/**/*.vue',
      'vite.config.ts',
    ],
  },
  {
    files: ['scripts/**/*.mjs', 'eslint.config.js'],
    extends: [eslint.configs.recommended],
    languageOptions: {
      ecmaVersion: 'latest',
      sourceType: 'module',
      globals: {
        console: 'readonly',
        process: 'readonly',
        Buffer: 'readonly',
        URL: 'readonly',
        setTimeout: 'readonly',
        clearTimeout: 'readonly',
        fetch: 'readonly',
      },
    },
  },
  {
    files: ['static/lib/*.js'],
    extends: [eslint.configs.recommended],
    languageOptions: {
      ecmaVersion: 'latest',
      sourceType: 'script',
      globals: {
        window: 'readonly',
        document: 'readonly',
        fetch: 'readonly',
        setInterval: 'readonly',
        clearInterval: 'readonly',
      },
    },
  },
  {
    files: ['src/types/**/*.d.ts'],
    extends: [eslint.configs.recommended, tseslint.configs.recommended],
    ignores: ['src/types/schemas/**/*.d.ts'],
  },
  eslintConfigPrettier,
]);

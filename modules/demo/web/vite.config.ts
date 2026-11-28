// The shared module preset: dist/entry.js, hashed chunks and one assets/style.css.
// `cargo xtask pack` copies dist/ into the pack's web/ directory.
import { moduleConfig } from '@platform/web-sdk/vite';
import { defineConfig } from 'vite';

export default defineConfig(moduleConfig());

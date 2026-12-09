import { defineConfig } from 'vitest/config'
import { svelte } from '@sveltejs/vite-plugin-svelte'

// Relative adresser (base './'), så flaten virker både på roten og under /web/.
// publicDir peker på web/, så kode15.css og logoen kommer med i dist/ uendret.
export default defineConfig({
  base: './',
  publicDir: '../web',
  plugins: [svelte()],
  build: {
    outDir: 'dist',
    emptyOutDir: true,
  },
  test: {
    environment: 'node',
    include: ['src/**/*.test.ts'],
  },
})

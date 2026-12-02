import { defineConfig } from 'vite';
import vue from '@vitejs/plugin-vue';
import { otoolsTauriShimPlugin } from 'otools-plugin-sdk/vite';

export default defineConfig({
  base: './',
  plugins: [otoolsTauriShimPlugin(), vue()],
  build: { target: 'es2022', outDir: 'dist', emptyOutDir: true },
});
